use rust_i18n::t;
pub mod artwork;
pub mod catalog;
pub(crate) mod credentials;
pub(crate) mod os_media;
pub mod playback;
pub(crate) mod soloist;
mod spotify;
pub(crate) mod update;

pub(crate) use spotify::auth::PkceLogin;

pub fn check() -> anyhow::Result<()> {
    let credentials = credentials::Credentials::load()?;
    let mut api = spotify::Spotify::new(credentials)?;
    let state = api.state()?;
    println!("Spotify playback: connected");
    println!("Active device: {}", state.device.is_some());
    api.devices()?;
    println!("Spotify devices: connected");
    if let Some(key) = &api.credentials.soloist_key {
        let playback = crate::config::ConfigStore::load().value.playback;
        let mut local = soloist::Soloist::start(key, playback.audio_quality, playback.volume)?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::time::Instant::now() < deadline {
            if let Some(value) = local.read()?
                && value["type"] == "auth_state"
                && value["logged_in"] == true
            {
                println!("Soloist connected: true");
                println!("Soloist paired: true");
                return Ok(());
            }
        }
        anyhow::bail!("{}", t!("integration.soloist.session_restore_failed"));
    }
    Ok(())
}
