use super::{github, verify};
use anyhow::{Context, Result, ensure};
use rust_i18n::t;
use std::{
    fs,
    io::{self, Read, Seek},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
};
use tempfile::NamedTempFile;

const MAX_EXTRACTED_BYTES: u64 = 512 * 1024 * 1024;
const LICENSE_FILE: &str = "IBM-Plex-LICENSE.txt";
const MAC_APP_NAME: &str = "rorotify.app";
const MAC_APP_BACKUP: &str = ".rorotify.app.old";
const UNIX_FILE_TYPE_MASK: u32 = 0o170000;
const UNIX_SYMLINK_MODE: u32 = 0o120000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PackageManager {
    Homebrew,
    Scoop,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ManualReason {
    DevBuild,
    UnsupportedPlatform,
    AppTranslocated,
    NotAppBundle,
    ReadOnlyInstallDir,
    MissingSigningKey,
    PackageManaged(PackageManager),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum InstallTarget {
    SingleBinary { exe_path: PathBuf },
    MacAppBundle { bundle_dir: PathBuf },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum InstallSupport {
    Supported(InstallTarget),
    ManualOnly(ManualReason),
}

pub(crate) fn detect_install_support() -> InstallSupport {
    let current_exe = std::env::current_exe()
        .ok()
        .map(|path| fs::canonicalize(&path).unwrap_or(path));
    detect_install_support_for(
        cfg!(debug_assertions),
        verify::configured_public_key().is_some(),
        std::env::consts::OS,
        env!("ROROTIFY_TARGET_ARCH"),
        current_exe.as_deref(),
        homebrew_caskroom_exists(),
    )
}

pub(super) fn detect_install_support_for(
    debug_build: bool,
    has_signing_key: bool,
    os: &str,
    arch: &str,
    exe_path: Option<&Path>,
    homebrew_caskroom_present: bool,
) -> InstallSupport {
    if debug_build {
        return InstallSupport::ManualOnly(ManualReason::DevBuild);
    }
    if github::platform_label(os, arch).is_none() {
        return InstallSupport::ManualOnly(ManualReason::UnsupportedPlatform);
    }
    if !has_signing_key {
        return InstallSupport::ManualOnly(ManualReason::MissingSigningKey);
    }
    let Some(exe_path) = exe_path else {
        return InstallSupport::ManualOnly(ManualReason::ReadOnlyInstallDir);
    };

    if os == "windows" {
        if is_scoop_managed(exe_path) {
            return InstallSupport::ManualOnly(ManualReason::PackageManaged(PackageManager::Scoop));
        }
        return match exe_path.parent().filter(|parent| is_writable_dir(parent)) {
            Some(_) => InstallSupport::Supported(InstallTarget::SingleBinary {
                exe_path: exe_path.to_path_buf(),
            }),
            None => InstallSupport::ManualOnly(ManualReason::ReadOnlyInstallDir),
        };
    }

    if os == "macos" {
        if is_app_translocated(exe_path) {
            return InstallSupport::ManualOnly(ManualReason::AppTranslocated);
        }
        let bundle_dir = macos_app_bundle_root(exe_path);
        if is_homebrew_managed(exe_path, bundle_dir.as_deref(), homebrew_caskroom_present) {
            return InstallSupport::ManualOnly(ManualReason::PackageManaged(
                PackageManager::Homebrew,
            ));
        }
        let Some(bundle_dir) = bundle_dir else {
            return InstallSupport::ManualOnly(ManualReason::NotAppBundle);
        };
        return match bundle_dir.parent().filter(|parent| is_writable_dir(parent)) {
            Some(_) => InstallSupport::Supported(InstallTarget::MacAppBundle { bundle_dir }),
            None => InstallSupport::ManualOnly(ManualReason::ReadOnlyInstallDir),
        };
    }

    match exe_path.parent().filter(|parent| is_writable_dir(parent)) {
        Some(_) => InstallSupport::Supported(InstallTarget::SingleBinary {
            exe_path: exe_path.to_path_buf(),
        }),
        None => InstallSupport::ManualOnly(ManualReason::ReadOnlyInstallDir),
    }
}

pub(crate) fn apply_archive_to_target(
    archive: impl Read + Seek,
    target: &InstallTarget,
) -> Result<()> {
    match target {
        InstallTarget::SingleBinary { exe_path } => apply_single_binary(archive, exe_path),
        InstallTarget::MacAppBundle { bundle_dir } => apply_macos_bundle(archive, bundle_dir),
    }
}

pub(crate) fn spawn_relaunch(target: &InstallTarget) -> Result<()> {
    match target {
        InstallTarget::MacAppBundle { bundle_dir } => {
            Command::new("/usr/bin/open")
                .arg("-n")
                .arg(bundle_dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .with_context(|| t!("integration.update.relaunch_failed"))?;
        }
        InstallTarget::SingleBinary { exe_path } => {
            Command::new(exe_path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .with_context(|| t!("integration.update.relaunch_failed"))?;
        }
    }
    Ok(())
}

pub(crate) fn cleanup_previous_backups() {
    let Ok(exe_path) = std::env::current_exe() else {
        return;
    };
    let canonical = fs::canonicalize(&exe_path).unwrap_or(exe_path);
    cleanup_previous_backups_for(&canonical);
}

pub(super) fn cleanup_previous_backups_for(exe_path: &Path) {
    let backup_file = backup_file_path(exe_path);
    if backup_file.is_file() {
        let _ = fs::remove_file(&backup_file);
    }
    if let Some(bundle_dir) = macos_app_bundle_root(exe_path)
        && let Some(parent) = bundle_dir.parent()
    {
        let backup_bundle = parent.join(MAC_APP_BACKUP);
        if backup_bundle.is_dir() {
            let _ = fs::remove_dir_all(&backup_bundle);
        }
    }
}

fn apply_single_binary(archive: impl Read + Seek, exe_path: &Path) -> Result<()> {
    let install_error = || t!("integration.update.install_failed");
    let parent = exe_path.parent().with_context(install_error)?;
    let expected_name = exe_path
        .file_name()
        .and_then(|name| name.to_str())
        .with_context(install_error)?;

    let mut zip =
        zip::ZipArchive::new(archive).with_context(|| t!("integration.update.archive_invalid"))?;
    let mut staged_binary = NamedTempFile::new_in(parent).with_context(install_error)?;
    let mut staged_license: Option<NamedTempFile> = None;
    let mut extracted_binary = false;
    let mut total_bytes: u64 = 0;

    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .with_context(|| t!("integration.update.archive_invalid"))?;
        validate_zip_entry(&entry)?;
        let Some(relative) = entry.enclosed_name() else {
            anyhow::bail!("{}", t!("integration.update.archive_invalid"));
        };
        if !entry.is_file() {
            continue;
        }
        let file_name = relative.file_name().and_then(|name| name.to_str());
        let is_root = relative.components().count() == 1;
        if is_root && file_name == Some(expected_name) {
            ensure!(
                !extracted_binary,
                "{}",
                t!("integration.update.archive_invalid")
            );
            total_bytes = copy_bounded(&mut entry, &mut staged_binary, total_bytes)?;
            extracted_binary = true;
        } else if is_root && file_name == Some(LICENSE_FILE) {
            let mut license = NamedTempFile::new_in(parent).with_context(install_error)?;
            total_bytes = copy_bounded(&mut entry, &mut license, total_bytes)?;
            license.as_file().sync_all().with_context(install_error)?;
            staged_license = Some(license);
        }
    }

    ensure!(
        extracted_binary && staged_binary.as_file().metadata()?.len() > 0,
        "{}",
        t!("integration.update.archive_invalid")
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        staged_binary
            .as_file()
            .set_permissions(fs::Permissions::from_mode(0o755))
            .with_context(install_error)?;
    }
    staged_binary
        .as_file()
        .sync_all()
        .with_context(install_error)?;

    #[cfg(windows)]
    {
        let staged_path = staged_binary.into_temp_path();
        let temp_file = parent.join(format!(".{expected_name}.new"));
        if temp_file.exists() {
            let _ = fs::remove_file(&temp_file);
        }
        staged_path
            .persist(&temp_file)
            .with_context(install_error)?;
        swap_with_backup(&temp_file, exe_path, &backup_file_path(exe_path))
            .with_context(install_error)?;
    }

    #[cfg(not(windows))]
    {
        staged_binary
            .persist(exe_path)
            .with_context(install_error)?;
    }

    if let Some(license) = staged_license {
        let _ = license.persist(parent.join(LICENSE_FILE));
    }
    Ok(())
}

fn apply_macos_bundle(archive: impl Read + Seek, bundle_dir: &Path) -> Result<()> {
    let install_error = || t!("integration.update.install_failed");
    let parent = bundle_dir.parent().with_context(install_error)?;
    let mut zip =
        zip::ZipArchive::new(archive).with_context(|| t!("integration.update.archive_invalid"))?;
    let staging = tempfile::Builder::new()
        .prefix(".rorotify-update-")
        .tempdir_in(parent)
        .with_context(install_error)?;
    let staged_app = staging.path().join(MAC_APP_NAME);
    let mut total_bytes: u64 = 0;

    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .with_context(|| t!("integration.update.archive_invalid"))?;
        validate_zip_entry(&entry)?;
        let Some(relative) = entry.enclosed_name() else {
            anyhow::bail!("{}", t!("integration.update.archive_invalid"));
        };
        let mut components = relative.components();
        let Some(Component::Normal(root)) = components.next() else {
            continue;
        };
        if root != MAC_APP_NAME {
            continue;
        }
        let sub_path: PathBuf = components.collect();
        let destination = staged_app.join(&sub_path);
        if entry.is_dir() {
            fs::create_dir_all(&destination).with_context(install_error)?;
            continue;
        }
        if let Some(dir) = destination.parent() {
            fs::create_dir_all(dir).with_context(install_error)?;
        }
        let mut file = fs::File::create(&destination).with_context(install_error)?;
        total_bytes = copy_bounded(&mut entry, &mut file, total_bytes)?;
        file.sync_all().with_context(install_error)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = entry
                .unix_mode()
                .map(|raw| raw & 0o777)
                .filter(|mode| *mode != 0)
                .unwrap_or_else(|| {
                    if sub_path == Path::new("Contents/MacOS/rorotify") {
                        0o755
                    } else {
                        0o644
                    }
                });
            file.set_permissions(fs::Permissions::from_mode(mode))
                .with_context(install_error)?;
        }
    }

    let staged_binary = staged_app.join("Contents").join("MacOS").join("rorotify");
    let staged_plist = staged_app.join("Contents").join("Info.plist");
    ensure!(
        staged_binary.is_file() && staged_plist.is_file(),
        "{}",
        t!("integration.update.archive_invalid")
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&staged_binary, fs::Permissions::from_mode(0o755))
            .with_context(install_error)?;
    }

    let backup_dir = parent.join(MAC_APP_BACKUP);
    swap_with_backup(&staged_app, bundle_dir, &backup_dir).with_context(install_error)?;
    Ok(())
}

pub(super) fn swap_with_backup(staged: &Path, target: &Path, backup: &Path) -> io::Result<()> {
    if backup.is_dir() {
        fs::remove_dir_all(backup)?;
    } else if backup.exists() {
        fs::remove_file(backup)?;
    }
    fs::rename(target, backup)?;
    if let Err(error) = fs::rename(staged, target) {
        let _ = fs::rename(backup, target);
        return Err(error);
    }
    Ok(())
}

fn validate_zip_entry(entry: &zip::read::ZipFile<'_, impl Read>) -> Result<()> {
    ensure!(
        entry.enclosed_name().is_some(),
        "{}",
        t!("integration.update.archive_invalid")
    );
    if let Some(mode) = entry.unix_mode() {
        ensure!(
            (mode & UNIX_FILE_TYPE_MASK) != UNIX_SYMLINK_MODE,
            "{}",
            t!("integration.update.archive_invalid")
        );
    }
    Ok(())
}

fn copy_bounded(reader: impl Read, writer: &mut impl io::Write, total: u64) -> Result<u64> {
    let remaining = MAX_EXTRACTED_BYTES.saturating_sub(total);
    let copied = io::copy(&mut reader.take(remaining + 1), writer)?;
    ensure!(
        copied <= remaining,
        "{}",
        t!("integration.update.archive_invalid")
    );
    Ok(total + copied)
}

fn backup_file_path(exe_path: &Path) -> PathBuf {
    let mut name = exe_path
        .file_name()
        .map(|value| value.to_os_string())
        .unwrap_or_default();
    name.push(".old");
    exe_path.with_file_name(name)
}

fn is_writable_dir(dir: &Path) -> bool {
    NamedTempFile::new_in(dir).is_ok()
}

fn is_app_translocated(path: &Path) -> bool {
    path.components().any(|component| {
        component
            .as_os_str()
            .to_str()
            .is_some_and(|part| part.eq_ignore_ascii_case("AppTranslocation"))
    })
}

pub(super) fn macos_app_bundle_root(exe_path: &Path) -> Option<PathBuf> {
    let macos_dir = exe_path.parent()?;
    if macos_dir.file_name()?.to_str()? != "MacOS" {
        return None;
    }
    let contents_dir = macos_dir.parent()?;
    if contents_dir.file_name()?.to_str()? != "Contents" {
        return None;
    }
    let app_dir = contents_dir.parent()?;
    let extension = app_dir.extension()?.to_str()?;
    extension
        .eq_ignore_ascii_case("app")
        .then(|| app_dir.to_path_buf())
}

pub(super) fn is_scoop_managed(exe_path: &Path) -> bool {
    let parts: Vec<String> = exe_path
        .components()
        .filter_map(|component| component.as_os_str().to_str().map(str::to_ascii_lowercase))
        .collect();
    parts
        .windows(2)
        .any(|pair| pair[0] == "scoop" && pair[1] == "apps")
}

pub(super) fn is_homebrew_managed(
    exe_path: &Path,
    bundle_dir: Option<&Path>,
    caskroom_present: bool,
) -> bool {
    let in_brew_tree = exe_path.components().any(|component| {
        component.as_os_str().to_str().is_some_and(|part| {
            part.eq_ignore_ascii_case("Caskroom") || part.eq_ignore_ascii_case("Cellar")
        })
    });
    if in_brew_tree {
        return true;
    }
    if caskroom_present
        && let Some(bundle) = bundle_dir
        && bundle.parent() == Some(Path::new("/Applications"))
    {
        return true;
    }
    false
}

fn homebrew_caskroom_exists() -> bool {
    #[cfg(target_os = "macos")]
    {
        Path::new("/opt/homebrew/Caskroom/rorotify").exists()
            || Path::new("/usr/local/Caskroom/rorotify").exists()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}
