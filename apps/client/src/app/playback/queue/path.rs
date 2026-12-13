use anyhow::{Context, Result};
use rust_i18n::t;
use std::path::PathBuf;

pub(super) fn queue_path() -> Result<PathBuf> {
    Ok(dirs::home_dir()
        .with_context(|| t!("playback.queue.home_dir_missing"))?
        .join(".local")
        .join("state")
        .join("rorotify")
        .join("queue.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queue_and_credentials_share_state_directory() {
        let queue = queue_path().unwrap();
        let state_credentials =
            crate::integration::credentials::Credentials::default_state_path().unwrap();
        let config_credentials =
            crate::integration::credentials::Credentials::default_config_path().unwrap();
        assert_eq!(queue.parent(), state_credentials.parent());
        assert_ne!(config_credentials.parent(), state_credentials.parent());
        assert!(config_credentials.ends_with(".config/rorotify/credentials.toml"));
        assert!(state_credentials.ends_with(".local/state/rorotify/credentials.toml"));
        assert!(queue.ends_with(".local/state/rorotify/queue.toml"));
    }
}
