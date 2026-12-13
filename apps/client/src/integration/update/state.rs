use super::ReleaseInfo;
use anyhow::{Context, Result};
use rust_i18n::t;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct UpdateCache {
    pub last_checked_at: Option<i64>,
    pub etag: Option<String>,
    pub skipped_version: Option<String>,
    pub cached_release: Option<CachedRelease>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(super) struct CachedRelease {
    pub version: String,
    pub tag: String,
    pub html_url: String,
    pub notes: String,
    pub asset_name: String,
    pub asset_url: String,
    pub checksums_url: String,
    pub signature_url: Option<String>,
}

impl From<&ReleaseInfo> for CachedRelease {
    fn from(info: &ReleaseInfo) -> Self {
        Self {
            version: info.version.to_string(),
            tag: info.tag.clone(),
            html_url: info.html_url.clone(),
            notes: info.notes.clone(),
            asset_name: info.asset_name.clone(),
            asset_url: info.asset_url.clone(),
            checksums_url: info.checksums_url.clone(),
            signature_url: info.signature_url.clone(),
        }
    }
}

impl CachedRelease {
    pub(super) fn to_release_info(&self) -> Result<ReleaseInfo> {
        Ok(ReleaseInfo {
            version: Version::parse(&self.version)?,
            tag: self.tag.clone(),
            html_url: self.html_url.clone(),
            notes: self.notes.clone(),
            asset_name: self.asset_name.clone(),
            asset_url: self.asset_url.clone(),
            checksums_url: self.checksums_url.clone(),
            signature_url: self.signature_url.clone(),
        })
    }
}

pub(super) fn default_path() -> Result<PathBuf> {
    Ok(dirs::home_dir()
        .with_context(|| t!("playback.queue.home_dir_missing"))?
        .join(".local")
        .join("state")
        .join("rorotify")
        .join("update.toml"))
}

pub(super) fn load_from(path: &Path) -> UpdateCache {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default()
}

pub(super) fn save_to(path: &Path, cache: &UpdateCache) -> Result<()> {
    let parent = path
        .parent()
        .with_context(|| t!("config.error.invalid_path"))?;
    fs::create_dir_all(parent)?;
    let encoded = toml::to_string_pretty(cache)?;
    let mut temp = NamedTempFile::new_in(parent)?;
    temp.write_all(encoded.as_bytes())?;
    temp.as_file().sync_all()?;
    temp.persist(path)?;
    Ok(())
}

pub(super) fn is_within_cooldown(
    last_checked_at: Option<i64>,
    now_unix: i64,
    cooldown_secs: i64,
) -> bool {
    last_checked_at.is_some_and(|checked| {
        let elapsed = now_unix.saturating_sub(checked);
        elapsed >= 0 && elapsed < cooldown_secs
    })
}
