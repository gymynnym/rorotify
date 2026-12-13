mod github;
mod platform;
mod state;
mod verify;

#[cfg(test)]
mod tests;

pub(crate) use github::RELEASES_PAGE_URL;
pub(crate) use platform::{
    InstallSupport, InstallTarget, ManualReason, PackageManager, apply_archive_to_target,
    cleanup_previous_backups, detect_install_support, spawn_relaunch,
};
pub(crate) use verify::configured_public_key;

use anyhow::{Context, Result, ensure};
use chrono::Utc;
use rust_i18n::t;
use semver::Version;
use std::fs;

const CHECK_COOLDOWN_SECS: i64 = 6 * 60 * 60;
const MAX_CHECKSUMS_BYTES: u64 = 64 * 1024;
const MAX_SIGNATURE_BYTES: u64 = 4 * 1024;
const MAX_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ReleaseInfo {
    pub version: Version,
    pub tag: String,
    pub html_url: String,
    pub notes: String,
    pub asset_name: String,
    pub asset_url: String,
    pub checksums_url: String,
    pub signature_url: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CheckOutcome {
    UpToDate,
    Available(Box<ReleaseInfo>),
}

pub(crate) struct VerifiedArchive {
    file: fs::File,
}

impl VerifiedArchive {
    pub(crate) fn file(self) -> fs::File {
        self.file
    }
}

pub(crate) fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo package version must be valid SemVer")
}

pub(crate) fn check_latest(force: bool) -> Result<CheckOutcome> {
    let label = github::platform_label(std::env::consts::OS, env!("ROROTIFY_TARGET_ARCH"))
        .with_context(|| t!("integration.update.unsupported_platform"))?;
    let current = current_version();
    let now = Utc::now().timestamp();
    let state_path = state::default_path().ok();
    let mut cache = state_path
        .as_deref()
        .map(state::load_from)
        .unwrap_or_default();

    if !force && state::is_within_cooldown(cache.last_checked_at, now, CHECK_COOLDOWN_SECS) {
        return Ok(evaluate_cached_release(
            cache.cached_release.as_ref(),
            &current,
            cache.skipped_version.as_deref(),
            false,
        ));
    }

    let outcome = match github::fetch_latest(cache.etag.as_deref(), label)? {
        github::FetchLatest::NotModified => {
            cache.last_checked_at = Some(now);
            evaluate_cached_release(
                cache.cached_release.as_ref(),
                &current,
                cache.skipped_version.as_deref(),
                force,
            )
        }
        github::FetchLatest::Release { release, etag } => {
            cache.last_checked_at = Some(now);
            cache.etag = etag;
            cache.cached_release = Some(state::CachedRelease::from(release.as_ref()));
            if release.version <= current {
                cache.skipped_version = None;
                CheckOutcome::UpToDate
            } else if !force
                && cache.skipped_version.as_deref() == Some(&release.version.to_string())
            {
                CheckOutcome::UpToDate
            } else {
                CheckOutcome::Available(release)
            }
        }
    };

    if let Some(path) = state_path.as_deref() {
        let _ = state::save_to(path, &cache);
    }
    Ok(outcome)
}

pub(crate) fn skip_version(version: &Version) -> Result<()> {
    let path = state::default_path()?;
    let mut cache = state::load_from(&path);
    cache.skipped_version = Some(version.to_string());
    state::save_to(&path, &cache)
}

pub(crate) fn download_and_verify(release: &ReleaseInfo) -> Result<VerifiedArchive> {
    let public_key =
        configured_public_key().with_context(|| t!("integration.update.signing_key_missing"))?;
    let signature_url = release
        .signature_url
        .as_deref()
        .with_context(|| t!("integration.update.signature_missing"))?;

    let checksums_bytes =
        github::download_bounded_bytes(&release.checksums_url, MAX_CHECKSUMS_BYTES)
            .with_context(|| t!("integration.update.download_failed"))?;
    let signature_bytes = github::download_bounded_bytes(signature_url, MAX_SIGNATURE_BYTES)
        .with_context(|| t!("integration.update.signature_missing"))?;
    let signature_text = std::str::from_utf8(&signature_bytes)
        .with_context(|| t!("integration.update.signature_invalid"))?;

    verify::verify_checksums_signature(&checksums_bytes, signature_text, public_key)?;

    let checksums_text = std::str::from_utf8(&checksums_bytes)
        .with_context(|| t!("integration.update.checksum_invalid"))?;
    let expected_hash = verify::extract_expected_sha256(checksums_text, &release.asset_name)?;

    let mut archive_file = github::download_bounded_file(&release.asset_url, MAX_ARCHIVE_BYTES)
        .with_context(|| t!("integration.update.download_failed"))?;
    verify::verify_stream_sha256(&mut archive_file, expected_hash)?;
    std::io::Seek::rewind(&mut archive_file)?;

    ensure!(
        archive_file.metadata()?.len() > 0,
        "{}",
        t!("integration.update.archive_invalid")
    );
    Ok(VerifiedArchive { file: archive_file })
}

pub(crate) fn apply_update(archive: VerifiedArchive, target: &InstallTarget) -> Result<()> {
    apply_archive_to_target(archive.file(), target)
}

fn evaluate_cached_release(
    cached: Option<&state::CachedRelease>,
    current: &Version,
    skipped: Option<&str>,
    include_skipped: bool,
) -> CheckOutcome {
    let Some(release) = cached.and_then(|entry| entry.to_release_info().ok()) else {
        return CheckOutcome::UpToDate;
    };
    if release.version <= *current {
        return CheckOutcome::UpToDate;
    }
    if !include_skipped && skipped == Some(release.version.to_string().as_str()) {
        return CheckOutcome::UpToDate;
    }
    CheckOutcome::Available(Box::new(release))
}
