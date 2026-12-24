use super::{binary_filename, resolve_binary};
use anyhow::{Context, Result, ensure};
use flate2::read::GzDecoder;
use reqwest::blocking::Client;
use rust_i18n::t;
use std::{
    fs,
    io::{self, Read, Seek},
    path::{Path, PathBuf},
    time::Duration,
};
use tempfile::{NamedTempFile, TempPath};

#[cfg(test)]
mod tests;

pub const DOWNLOADS_PAGE_URL: &str =
    "https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates";

const MAX_ARCHIVE_BYTES: u64 = 128 * 1024 * 1024;
const MAX_BINARY_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ArchiveFormat {
    TarGz,
    Zip,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReleaseAsset {
    url: &'static str,
    format: ArchiveFormat,
    binary_name: &'static str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SoloistStatus {
    Installed,
    External,
    NotInstalled,
}

fn release_asset(os: &str, arch: &str) -> Option<ReleaseAsset> {
    match (os, arch) {
        ("macos", "aarch64") => Some(ReleaseAsset {
            url: "https://soloist-builds.spotifycdn.com/soloist_release_osx_arm64.tar.gz",
            format: ArchiveFormat::TarGz,
            binary_name: "soloist",
        }),
        ("windows", "x86_64") => Some(ReleaseAsset {
            url: "https://soloist-builds.spotifycdn.com/soloist_release_windows_x86_64.zip",
            format: ArchiveFormat::Zip,
            binary_name: "soloist.exe",
        }),
        ("linux", "x86_64") => Some(ReleaseAsset {
            url: "https://soloist-builds.spotifycdn.com/soloist_release_x86_64.tar.gz",
            format: ArchiveFormat::TarGz,
            binary_name: "soloist",
        }),
        ("linux", "aarch64") => Some(ReleaseAsset {
            url: "https://soloist-builds.spotifycdn.com/soloist_release_arm64.tar.gz",
            format: ArchiveFormat::TarGz,
            binary_name: "soloist",
        }),
        ("linux", "armv7") => Some(ReleaseAsset {
            url: "https://soloist-builds.spotifycdn.com/soloist_release_arm32.tar.gz",
            format: ArchiveFormat::TarGz,
            binary_name: "soloist",
        }),
        _ => None,
    }
}

pub fn install_directory() -> Result<PathBuf> {
    Ok(dirs::data_local_dir()
        .with_context(|| t!("integration.soloist.data_dir_missing"))?
        .join("rorotify")
        .join("soloist"))
}

pub fn detect_status() -> Result<SoloistStatus> {
    let root = install_directory()?;
    let candidate = resolve_binary(&root, override_path());
    Ok(classify_binary(&root, &candidate))
}

fn classify_binary(root: &Path, candidate: &Path) -> SoloistStatus {
    let exists = if candidate.components().count() == 1 {
        std::env::var_os("PATH").is_some_and(|paths| {
            std::env::split_paths(&paths).any(|dir| dir.join(candidate).is_file())
        })
    } else {
        candidate.is_file()
    };
    if !exists {
        SoloistStatus::NotInstalled
    } else if candidate == root.join(binary_filename()) {
        SoloistStatus::Installed
    } else {
        SoloistStatus::External
    }
}

fn override_path() -> Option<PathBuf> {
    std::env::var_os("ROROTIFY_SOLOIST_BIN")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

pub fn check_support() -> Result<ReleaseAsset> {
    let asset = release_asset(std::env::consts::OS, env!("ROROTIFY_TARGET_ARCH"))
        .with_context(|| t!("integration.soloist.unsupported_platform"))?;
    ensure!(
        override_path().is_none(),
        "{}",
        t!("integration.soloist.custom_path")
    );
    Ok(asset)
}

#[derive(Debug)]
pub struct PreparedInstall {
    file: TempPath,
    target: PathBuf,
}

impl PreparedInstall {
    pub fn persist(self) -> Result<()> {
        self.replace()
            .map_err(|error| install_error(error, t!("integration.soloist.replace_failed")))
    }

    #[cfg(not(windows))]
    fn replace(self) -> io::Result<()> {
        self.file
            .persist(self.target)
            .map_err(|failure| failure.error)
    }

    #[cfg(windows)]
    fn replace(self) -> io::Result<()> {
        const ACCESS_DENIED: i32 = 5;
        const SHARING_VIOLATION: i32 = 32;

        let Self { mut file, target } = self;
        let backup = target.with_file_name(".rorotify-soloist.exe.old");
        let mut delays = [25, 50, 100, 200, 400, 800].into_iter();
        while let Err(failure) = file.persist(&target) {
            let code = failure.error.raw_os_error();
            if !matches!(code, Some(ACCESS_DENIED | SHARING_VIOLATION)) {
                return Err(failure.error);
            }
            file = failure.path;
            if let Some(delay) = delays.next() {
                std::thread::sleep(Duration::from_millis(delay));
            } else if code == Some(ACCESS_DENIED) && target.is_file() {
                replace_running_binary(file, &target, &backup)?;
                break;
            } else {
                return Err(failure.error);
            }
        }
        let _ = fs::remove_file(backup);
        Ok(())
    }
}

#[cfg(windows)]
fn replace_running_binary(file: TempPath, target: &Path, backup: &Path) -> io::Result<()> {
    fs::rename(target, backup)?;
    if let Err(failure) = file.persist_noclobber(target) {
        fs::rename(backup, target)?;
        return Err(failure.error);
    }
    Ok(())
}

fn install_error(error: io::Error, message: std::borrow::Cow<'static, str>) -> anyhow::Error {
    let message = match error.raw_os_error() {
        Some(code) => t!(
            "integration.soloist.os_error",
            message = message,
            code = code
        ),
        None => message,
    };
    anyhow::Error::new(error).context(message)
}

pub fn prepare() -> Result<PreparedInstall> {
    let asset = check_support()?;
    let dir = install_directory()?;
    let archive =
        download_archive(asset).with_context(|| t!("integration.soloist.download_failed"))?;
    stage(archive, asset, &dir)
}

fn download_archive(asset: ReleaseAsset) -> Result<fs::File> {
    let response = Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(120))
        .connect_timeout(Duration::from_secs(10))
        .user_agent("rorotify")
        .build()?
        .get(asset.url)
        .send()?;
    ensure!(
        response.status() == reqwest::StatusCode::OK,
        "{}",
        t!("integration.soloist.download_failed")
    );
    ensure!(
        response
            .content_length()
            .is_none_or(|len| len <= MAX_ARCHIVE_BYTES),
        "{}",
        t!("integration.soloist.archive_invalid")
    );
    let mut archive = tempfile::tempfile()?;
    let size = io::copy(&mut response.take(MAX_ARCHIVE_BYTES + 1), &mut archive)?;
    ensure!(
        size <= MAX_ARCHIVE_BYTES,
        "{}",
        t!("integration.soloist.archive_invalid")
    );
    archive.rewind()?;
    Ok(archive)
}

fn stage(archive: impl Read + Seek, asset: ReleaseAsset, dir: &Path) -> Result<PreparedInstall> {
    let prepare_error = |error| install_error(error, t!("integration.soloist.prepare_failed"));
    fs::create_dir_all(dir).map_err(prepare_error)?;
    let mut output = NamedTempFile::new_in(dir).map_err(prepare_error)?;
    extract_executable(archive, asset, &mut output)
        .with_context(|| t!("integration.soloist.archive_invalid"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        output
            .as_file()
            .set_permissions(fs::Permissions::from_mode(0o700))
            .map_err(prepare_error)?;
    }
    output.as_file().sync_all().map_err(prepare_error)?;
    Ok(PreparedInstall {
        file: output.into_temp_path(),
        target: dir.join(asset.binary_name),
    })
}

fn extract_executable(
    archive: impl Read + Seek,
    asset: ReleaseAsset,
    output: &mut NamedTempFile,
) -> Result<()> {
    let name = asset.binary_name;
    match asset.format {
        ArchiveFormat::TarGz => {
            let mut decoder = GzDecoder::new(archive).take(MAX_BINARY_BYTES * 2);
            let mut tar = tar::Archive::new(&mut decoder);
            for entry in tar.entries()? {
                let mut entry = entry?;
                if matches_binary(&entry.path()?, name) {
                    ensure!(
                        entry.header().entry_type().is_file(),
                        "{}",
                        t!("integration.soloist.archive_invalid")
                    );
                    copy_binary(entry.size(), &mut entry, output)?;
                }
            }
            io::copy(&mut decoder, &mut io::sink())?;
            ensure!(
                decoder.limit() > 0,
                "{}",
                t!("integration.soloist.archive_invalid")
            );
        }
        ArchiveFormat::Zip => {
            let mut zip = zip::ZipArchive::new(archive)?;
            for index in 0..zip.len() {
                let mut entry = zip.by_index(index)?;
                if entry
                    .enclosed_name()
                    .is_some_and(|path| matches_binary(&path, name))
                {
                    ensure!(
                        entry.is_file(),
                        "{}",
                        t!("integration.soloist.archive_invalid")
                    );
                    copy_binary(entry.size(), &mut entry, output)?;
                }
            }
        }
    }
    ensure!(
        output.as_file().metadata()?.len() > 0,
        "{}",
        t!("integration.soloist.archive_invalid")
    );
    Ok(())
}

fn matches_binary(path: &Path, name: &str) -> bool {
    use std::path::Component;
    path.file_name().is_some_and(|file| file == name)
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
}

fn copy_binary(size: u64, reader: impl Read, output: &mut NamedTempFile) -> Result<()> {
    ensure!(
        (1..=MAX_BINARY_BYTES).contains(&size) && output.as_file().metadata()?.len() == 0,
        "{}",
        t!("integration.soloist.archive_invalid")
    );
    ensure!(
        io::copy(&mut reader.take(size + 1), output)? == size,
        "{}",
        t!("integration.soloist.archive_invalid")
    );
    Ok(())
}
