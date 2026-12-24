use super::*;
use std::io::{Cursor, Write};

#[test]
fn maps_official_soloist_release_assets_and_rejects_unsupported_targets() {
    assert_eq!(
        release_asset("macos", "aarch64").unwrap().url,
        "https://soloist-builds.spotifycdn.com/soloist_release_osx_arm64.tar.gz"
    );
    assert_eq!(
        release_asset("windows", "x86_64").unwrap().url,
        "https://soloist-builds.spotifycdn.com/soloist_release_windows_x86_64.zip"
    );
    assert_eq!(
        release_asset("linux", "x86_64").unwrap().url,
        "https://soloist-builds.spotifycdn.com/soloist_release_x86_64.tar.gz"
    );
    assert_eq!(
        release_asset("linux", "aarch64").unwrap().url,
        "https://soloist-builds.spotifycdn.com/soloist_release_arm64.tar.gz"
    );
    assert_eq!(
        release_asset("linux", "armv7").unwrap().url,
        "https://soloist-builds.spotifycdn.com/soloist_release_arm32.tar.gz"
    );
    assert!(release_asset("linux", "arm").is_none());
    assert!(release_asset("macos", "x86_64").is_none());
    assert!(release_asset("windows", "aarch64").is_none());
}

fn tar_gz(paths: &[&str], kind: tar::EntryType) -> Cursor<Vec<u8>> {
    let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut tar = tar::Builder::new(encoder);
    for path in paths {
        let mut header = tar::Header::new_gnu();
        header.as_mut_bytes()[..path.len()].copy_from_slice(path.as_bytes());
        header.set_entry_type(kind);
        let bytes = if kind.is_file() {
            &b"new binary"[..]
        } else {
            &[]
        };
        header.set_size(bytes.len() as u64);
        header.set_cksum();
        tar.append(&header, bytes).unwrap();
    }
    Cursor::new(tar.into_inner().unwrap().finish().unwrap())
}

#[test]
fn tar_install_replaces_only_the_executable_after_commit() {
    let dir = tempfile::tempdir().unwrap();
    let asset = release_asset("macos", "aarch64").unwrap();
    let target = dir.path().join(asset.binary_name);
    fs::write(&target, b"previous").unwrap();
    let archive = tar_gz(
        &["release/README", "release/soloist"],
        tar::EntryType::Regular,
    );
    let staged = stage(archive, asset, dir.path()).unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"previous");
    staged.persist().unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"new binary");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
}

#[test]
fn invalid_tar_files_preserve_the_previous_installation() {
    let dir = tempfile::tempdir().unwrap();
    let asset = release_asset("linux", "x86_64").unwrap();
    let target = dir.path().join(asset.binary_name);
    fs::write(&target, b"previous").unwrap();
    let mut truncated = tar_gz(&["soloist"], tar::EntryType::Regular);
    truncated.get_mut().pop();
    for archive in [
        truncated,
        tar_gz(&["../soloist"], tar::EntryType::Regular),
        tar_gz(&["/soloist"], tar::EntryType::Regular),
        tar_gz(&["soloist", "bin/soloist"], tar::EntryType::Regular),
        tar_gz(&["soloist"], tar::EntryType::Symlink),
        tar_gz(&["soloist"], tar::EntryType::Link),
    ] {
        assert!(stage(archive, asset, dir.path()).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"previous");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}

fn zip_file(name: &str, symlink: bool) -> Cursor<Vec<u8>> {
    use zip::write::SimpleFileOptions;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    if symlink {
        zip.add_symlink(name, "outside", options).unwrap();
    } else {
        zip.start_file(name, options).unwrap();
        zip.write_all(b"MZ-binary").unwrap();
    }
    zip.finish().unwrap()
}

#[test]
fn zip_install_requires_a_regular_executable_inside_the_archive() {
    let dir = tempfile::tempdir().unwrap();
    let asset = release_asset("windows", "x86_64").unwrap();
    for archive in [
        zip_file("README", false),
        zip_file("../soloist.exe", false),
        zip_file("soloist.exe", true),
    ] {
        assert!(stage(archive, asset, dir.path()).is_err());
    }
    stage(zip_file("release/soloist.exe", false), asset, dir.path())
        .unwrap()
        .persist()
        .unwrap();
    assert_eq!(
        fs::read(dir.path().join("soloist.exe")).unwrap(),
        b"MZ-binary"
    );
}

#[cfg(windows)]
#[test]
fn retries_until_windows_releases_the_executable() {
    use std::os::windows::fs::OpenOptionsExt;

    let dir = tempfile::tempdir().unwrap();
    let asset = release_asset("windows", "x86_64").unwrap();
    let staged = stage(zip_file(asset.binary_name, false), asset, dir.path()).unwrap();
    let target = staged.target.clone();
    fs::write(&target, b"previous").unwrap();
    let lock = fs::File::options()
        .read(true)
        .share_mode(0)
        .open(&target)
        .unwrap();
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        drop(lock);
    });
    let result = staged.persist();
    release.join().unwrap();
    result.unwrap();
    assert_eq!(fs::read(target).unwrap(), b"MZ-binary");
}

#[cfg(windows)]
#[test]
fn updates_a_running_windows_executable() {
    use std::process::{Command, Stdio};

    let dir = tempfile::tempdir().unwrap();
    let asset = release_asset("windows", "x86_64").unwrap();
    let staged = stage(zip_file(asset.binary_name, false), asset, dir.path()).unwrap();
    let target = staged.target.clone();
    fs::copy(std::env::var_os("ComSpec").unwrap(), &target).unwrap();
    let mut child = Command::new(&target)
        .args(["/D", "/Q"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let result = staged.persist();
    child.wait().unwrap();
    result.unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"MZ-binary");

    stage(zip_file(asset.binary_name, false), asset, dir.path())
        .unwrap()
        .persist()
        .unwrap();
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[cfg(windows)]
#[test]
fn restores_windows_binary_when_backup_replacement_fails() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("soloist.exe");
    fs::write(&target, b"previous").unwrap();
    let file = NamedTempFile::new_in(dir.path()).unwrap().into_temp_path();
    fs::remove_file(&file).unwrap();
    let backup = dir.path().join("backup");
    assert!(replace_running_binary(file, &target, &backup).is_err());
    assert_eq!(fs::read(target).unwrap(), b"previous");
    assert!(!backup.exists());
}

#[test]
fn failed_replacement_reports_the_os_code_and_preserves_the_installed_binary() {
    let dir = tempfile::tempdir().unwrap();
    let asset = release_asset("windows", "x86_64").unwrap();
    let staged = stage(zip_file(asset.binary_name, false), asset, dir.path()).unwrap();
    let target = staged.target.clone();
    fs::write(&target, b"previous").unwrap();
    fs::remove_file(&staged.file).unwrap();

    let error = staged.persist().unwrap_err();
    let code = error
        .downcast_ref::<io::Error>()
        .unwrap()
        .raw_os_error()
        .unwrap();
    assert!(error.to_string().contains(&code.to_string()));
    assert_eq!(fs::read(target).unwrap(), b"previous");
}

#[test]
fn install_errors_without_an_os_code_keep_the_localized_message() {
    let message = t!("integration.soloist.prepare_failed");
    let error = install_error(io::Error::other("internal detail"), message.clone());
    assert_eq!(error.to_string(), message);
}

#[test]
fn oversized_and_empty_entries_are_rejected_before_copying() {
    let mut file = NamedTempFile::new().unwrap();
    for size in [0, MAX_BINARY_BYTES + 1] {
        assert!(copy_binary(size, &b"test"[..], &mut file).is_err());
        assert_eq!(file.as_file().metadata().unwrap().len(), 0);
    }
}

#[test]
fn installation_status_distinguishes_missing_managed_and_external_files() {
    let root = tempfile::tempdir().unwrap();
    let managed = root.path().join(binary_filename());
    let external = root.path().join("custom");
    assert_eq!(
        classify_binary(root.path(), &managed),
        SoloistStatus::NotInstalled
    );
    fs::write(&external, b"external").unwrap();
    fs::write(&managed, b"managed").unwrap();
    assert_eq!(
        classify_binary(root.path(), &managed),
        SoloistStatus::Installed
    );
    assert_eq!(
        classify_binary(root.path(), &external),
        SoloistStatus::External
    );
}
