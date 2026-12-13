use super::{
    CheckOutcome, InstallSupport, InstallTarget, ManualReason, PackageManager, ReleaseInfo,
    evaluate_cached_release, github, platform, state, verify,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signer, SigningKey};
use reqwest::Url;
use semver::Version;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Write},
    path::Path,
};
use zip::{ZipWriter, write::SimpleFileOptions};

fn sign_test_checksums(seed: [u8; 32], checksums: &[u8]) -> (String, String) {
    let signing_key = SigningKey::from_bytes(&seed);
    let mut payload = Vec::with_capacity(verify::DOMAIN_PREFIX.len() + checksums.len());
    payload.extend_from_slice(verify::DOMAIN_PREFIX);
    payload.extend_from_slice(checksums);
    let sig = signing_key.sign(&payload);
    (
        STANDARD.encode(signing_key.verifying_key().to_bytes()),
        STANDARD.encode(sig.to_bytes()),
    )
}

#[test]
fn client_tag_parsing_and_platform_labels_match_release_conventions() {
    assert_eq!(
        github::parse_client_tag("client-v0.2.0"),
        Some(Version::new(0, 2, 0))
    );
    assert_eq!(github::parse_client_tag("server-v0.2.0"), None);
    assert_eq!(github::parse_client_tag("v0.2.0"), None);
    assert_eq!(
        github::platform_label("macos", "aarch64"),
        Some("macos-arm64")
    );
    assert_eq!(github::platform_label("linux", "x86_64"), Some("linux-x64"));
    assert_eq!(
        github::platform_label("windows", "x86_64"),
        Some("windows-x64")
    );
    assert_eq!(github::platform_label("linux", "armv7"), None);
}

#[test]
fn download_url_policy_allows_only_https_github_hosts() {
    for valid in [
        "https://github.com/gymynnym/rorotify/releases/download/client-v0.2.0/rorotify.zip",
        "https://objects.githubusercontent.com/github-production-release-asset/123",
        "https://release-assets.githubusercontent.com/github-production-release-asset/123",
    ] {
        assert!(github::allowed_download_url(&Url::parse(valid).unwrap()));
    }
    for invalid in [
        "http://github.com/gymynnym/rorotify/releases/latest",
        "https://evil.example.com/rorotify.zip",
        "https://github.com.evil.example/rorotify.zip",
    ] {
        assert!(!github::allowed_download_url(&Url::parse(invalid).unwrap()));
    }
}

#[test]
fn ed25519_signature_and_sha256_verification_reject_tampering() {
    let archive_bytes = b"fake-release-zip-bytes";
    let digest: [u8; 32] = Sha256::digest(archive_bytes).into();
    let hex_digest: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    let checksums = format!("{hex_digest}  rorotify-client-v0.2.0-macos-arm64.zip\n");

    let (pub_b64, sig_b64) = sign_test_checksums([0x42; 32], checksums.as_bytes());
    verify::verify_checksums_signature(checksums.as_bytes(), &sig_b64, &pub_b64).unwrap();

    let expected =
        verify::extract_expected_sha256(&checksums, "rorotify-client-v0.2.0-macos-arm64.zip")
            .unwrap();
    assert_eq!(expected, digest);
    verify::verify_stream_sha256(Cursor::new(archive_bytes), expected).unwrap();

    assert!(verify::verify_stream_sha256(Cursor::new(b"tampered"), expected).is_err());

    let mut tampered_checksums = checksums.clone();
    tampered_checksums.push_str("extra\n");
    assert!(
        verify::verify_checksums_signature(tampered_checksums.as_bytes(), &sig_b64, &pub_b64)
            .is_err()
    );

    let (other_pub, _) = sign_test_checksums([0x99; 32], checksums.as_bytes());
    assert!(
        verify::verify_checksums_signature(checksums.as_bytes(), &sig_b64, &other_pub).is_err()
    );
    assert!(verify::verify_checksums_signature(checksums.as_bytes(), &sig_b64, "").is_err());

    let duplicate = format!("{checksums}{checksums}");
    assert!(
        verify::extract_expected_sha256(&duplicate, "rorotify-client-v0.2.0-macos-arm64.zip")
            .is_err()
    );
}

#[test]
fn update_cache_round_trips_and_respects_cooldown_and_skipped_version() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("update.toml");
    let release = ReleaseInfo {
        version: Version::new(0, 2, 0),
        tag: "client-v0.2.0".into(),
        html_url: "https://github.com/gymynnym/rorotify/releases/tag/client-v0.2.0".into(),
        notes: "New features".into(),
        asset_name: "rorotify-client-v0.2.0-linux-x64.zip".into(),
        asset_url: "https://github.com/gymynnym/rorotify/releases/download/client-v0.2.0/rorotify-client-v0.2.0-linux-x64.zip".into(),
        checksums_url: "https://github.com/gymynnym/rorotify/releases/download/client-v0.2.0/SHA256SUMS.txt".into(),
        signature_url: Some("https://github.com/gymynnym/rorotify/releases/download/client-v0.2.0/SHA256SUMS.txt.sig".into()),
    };
    let cache = state::UpdateCache {
        last_checked_at: Some(1_000),
        etag: Some("\"etag-1\"".into()),
        skipped_version: Some("0.2.0".into()),
        cached_release: Some(state::CachedRelease::from(&release)),
    };
    state::save_to(&path, &cache).unwrap();
    let loaded = state::load_from(&path);
    assert_eq!(loaded, cache);

    assert!(state::is_within_cooldown(Some(1_000), 1_500, 3_600));
    assert!(!state::is_within_cooldown(Some(1_000), 5_000, 3_600));

    let current = Version::new(0, 1, 0);
    assert_eq!(
        evaluate_cached_release(
            loaded.cached_release.as_ref(),
            &current,
            Some("0.2.0"),
            false
        ),
        CheckOutcome::UpToDate
    );
    assert_eq!(
        evaluate_cached_release(
            loaded.cached_release.as_ref(),
            &current,
            Some("0.2.0"),
            true
        ),
        CheckOutcome::Available(Box::new(release))
    );
}

#[test]
fn detects_dev_builds_package_managers_and_translocation() {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("rorotify");
    fs::write(&exe, b"bin").unwrap();

    assert_eq!(
        platform::detect_install_support_for(true, true, "linux", "x86_64", Some(&exe), false),
        InstallSupport::ManualOnly(ManualReason::DevBuild)
    );
    assert_eq!(
        platform::detect_install_support_for(false, false, "linux", "x86_64", Some(&exe), false),
        InstallSupport::ManualOnly(ManualReason::MissingSigningKey)
    );
    assert_eq!(
        platform::detect_install_support_for(false, true, "linux", "x86_64", Some(&exe), false),
        InstallSupport::Supported(InstallTarget::SingleBinary { exe_path: exe })
    );

    let scoop_exe = Path::new("/Users/test/scoop/apps/rorotify/0.1.0/rorotify.exe");
    assert_eq!(
        platform::detect_install_support_for(
            false,
            true,
            "windows",
            "x86_64",
            Some(scoop_exe),
            false
        ),
        InstallSupport::ManualOnly(ManualReason::PackageManaged(PackageManager::Scoop))
    );

    let cask_exe =
        Path::new("/opt/homebrew/Caskroom/rorotify/0.1.0/rorotify.app/Contents/MacOS/rorotify");
    assert_eq!(
        platform::detect_install_support_for(false, true, "macos", "aarch64", Some(cask_exe), true),
        InstallSupport::ManualOnly(ManualReason::PackageManaged(PackageManager::Homebrew))
    );

    let apps_brew_exe = Path::new("/Applications/rorotify.app/Contents/MacOS/rorotify");
    assert_eq!(
        platform::detect_install_support_for(
            false,
            true,
            "macos",
            "aarch64",
            Some(apps_brew_exe),
            true
        ),
        InstallSupport::ManualOnly(ManualReason::PackageManaged(PackageManager::Homebrew))
    );

    let translocated = Path::new(
        "/private/var/folders/xx/AppTranslocation/UUID/d/rorotify.app/Contents/MacOS/rorotify",
    );
    assert_eq!(
        platform::detect_install_support_for(
            false,
            true,
            "macos",
            "aarch64",
            Some(translocated),
            false
        ),
        InstallSupport::ManualOnly(ManualReason::AppTranslocated)
    );
}

#[test]
fn applies_single_binary_and_macos_bundle_archives_and_rejects_traversal() {
    let dir = tempfile::tempdir().unwrap();
    let exe_path = dir.path().join("rorotify");
    fs::write(&exe_path, b"old-binary").unwrap();

    let mut buffer = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buffer);
        let options = SimpleFileOptions::default().unix_permissions(0o755);
        zip.start_file("rorotify", options).unwrap();
        zip.write_all(b"new-binary").unwrap();
        zip.start_file("IBM-Plex-LICENSE.txt", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"license-v2").unwrap();
        zip.finish().unwrap();
    }
    buffer.set_position(0);
    platform::apply_archive_to_target(
        buffer,
        &InstallTarget::SingleBinary {
            exe_path: exe_path.clone(),
        },
    )
    .unwrap();
    assert_eq!(fs::read(&exe_path).unwrap(), b"new-binary");
    assert_eq!(
        fs::read(dir.path().join("IBM-Plex-LICENSE.txt")).unwrap(),
        b"license-v2"
    );

    let bundle_dir = dir.path().join("rorotify.app");
    let old_bin = bundle_dir.join("Contents").join("MacOS").join("rorotify");
    fs::create_dir_all(old_bin.parent().unwrap()).unwrap();
    fs::write(&old_bin, b"old-mac").unwrap();
    fs::write(bundle_dir.join("Contents").join("Info.plist"), b"old-plist").unwrap();

    let mut mac_zip = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut mac_zip);
        zip.start_file(
            "rorotify.app/Contents/MacOS/rorotify",
            SimpleFileOptions::default().unix_permissions(0o755),
        )
        .unwrap();
        zip.write_all(b"new-mac").unwrap();
        zip.start_file(
            "rorotify.app/Contents/Info.plist",
            SimpleFileOptions::default().unix_permissions(0o644),
        )
        .unwrap();
        zip.write_all(b"new-plist").unwrap();
        zip.finish().unwrap();
    }
    mac_zip.set_position(0);
    platform::apply_archive_to_target(
        mac_zip,
        &InstallTarget::MacAppBundle {
            bundle_dir: bundle_dir.clone(),
        },
    )
    .unwrap();
    assert_eq!(fs::read(&old_bin).unwrap(), b"new-mac");
    assert_eq!(
        fs::read(bundle_dir.join("Contents").join("Info.plist")).unwrap(),
        b"new-plist"
    );
    assert!(dir.path().join(".rorotify.app.old").is_dir());
    platform::cleanup_previous_backups_for(&old_bin);
    assert!(!dir.path().join(".rorotify.app.old").exists());

    let mut malicious = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut malicious);
        zip.start_file("../escape", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"bad").unwrap();
        zip.finish().unwrap();
    }
    malicious.set_position(0);
    assert!(
        platform::apply_archive_to_target(malicious, &InstallTarget::SingleBinary { exe_path })
            .is_err()
    );
}

#[test]
fn swap_with_backup_rolls_back_when_second_rename_fails() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("rorotify.exe");
    let backup = dir.path().join("rorotify.exe.old");
    let missing_staged = dir.path().join("does-not-exist.new");
    fs::write(&target, b"original").unwrap();

    assert!(platform::swap_with_backup(&missing_staged, &target, &backup).is_err());
    assert_eq!(fs::read(&target).unwrap(), b"original");
    assert!(!backup.exists());
}
