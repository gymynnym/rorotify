use super::*;

#[test]
fn all_tiers_round_trip_and_default_is_lossless() {
    use crate::config::Config;
    let config: Config = toml::from_str("[playback]\nexternal_device_queue = false").unwrap();
    assert_eq!(config.playback.audio_quality, AudioQuality::Lossless);
    let mut caches = std::collections::HashSet::new();
    for (name, tier) in [
        ("default", None),
        ("normal", Some("2")),
        ("high", Some("3")),
        ("very_high", Some("4")),
        ("lossless", Some("5")),
    ] {
        let config: Config =
            toml::from_str(&format!("[playback]\naudio_quality = '{name}'")).unwrap();
        assert!(caches.insert(cache_directory(
            Path::new("cache"),
            config.playback.audio_quality
        )));
        let [metered, unmetered, migrated] = values(config.playback.audio_quality);
        assert_eq!(metered.as_deref(), tier);
        assert_eq!(unmetered, metered);
        assert_eq!(migrated.as_deref(), tier.map(|_| "true"));
        let saved = toml::to_string(&config).unwrap();
        assert_eq!(toml::from_str::<Config>(&saved).unwrap(), config);
    }
    assert!(toml::from_str::<Config>("[playback]\naudio_quality='unsupported'").is_err());
}

#[test]
fn overrides_and_restores_only_managed_keys_across_sessions() {
    let state = tempfile::tempdir().unwrap();
    let settings = state.path().join("settings");
    let user = settings.join("Users/profile");
    fs::create_dir_all(&user).unwrap();
    let original =
        "audio.normalize_v2=false\r\naudio.play_bitrate_enumeration=3\r\nother=abc=def\r\n";
    fs::write(user.join("prefs"), original).unwrap();
    apply(state.path(), AudioQuality::Lossless).unwrap();
    for dir in [&settings, &user] {
        let prefs = fs::read_to_string(dir.join("prefs")).unwrap();
        for line in [
            "audio.play_bitrate_enumeration=5",
            "audio.play_bitrate_non_metered_enumeration=5",
            "audio.play_bitrate_non_metered_migrated=true",
        ] {
            assert!(prefs.lines().any(|value| value == line));
        }
        assert!(
            !fs::read_to_string(dir.join(BACKUP))
                .unwrap()
                .contains("abc=def")
        );
    }
    apply(state.path(), AudioQuality::Normal).unwrap();
    apply(state.path(), AudioQuality::Normal).unwrap();
    let prefs = user.join("prefs");
    assert_eq!(
        fs::read_to_string(&prefs)
            .unwrap()
            .matches("audio.play_bitrate_enumeration=2")
            .count(),
        1
    );
    fs::OpenOptions::new()
        .append(true)
        .open(&prefs)
        .unwrap()
        .write_all(b"extra=yes\r\n")
        .unwrap();
    apply(state.path(), AudioQuality::SpotifyDefault).unwrap();
    assert_eq!(
        fs::read_to_string(prefs).unwrap(),
        format!("{original}extra=yes\r\n")
    );
    assert!(!user.join(BACKUP).exists());
    assert!(!settings.join(BACKUP).exists());
    assert!(
        fs::read_to_string(settings.join("prefs"))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn respects_later_device_changes_and_does_not_edit_an_unmanaged_profile() {
    let state = tempfile::tempdir().unwrap();
    apply(state.path(), AudioQuality::SpotifyDefault).unwrap();
    assert!(!state.path().join("settings").exists());
    apply(state.path(), AudioQuality::VeryHigh).unwrap();
    let prefs = state.path().join("settings/prefs");
    fs::write(&prefs, "audio.play_bitrate_enumeration=3\n").unwrap();
    apply(state.path(), AudioQuality::SpotifyDefault).unwrap();
    assert_eq!(
        fs::read_to_string(prefs).unwrap(),
        "audio.play_bitrate_enumeration=3\n"
    );
}

#[test]
fn switching_quality_swaps_only_the_track_index_and_restores_existing_cache() {
    let state = tempfile::tempdir().unwrap();
    let storage = state.path().join("cache/Storage");
    fs::create_dir_all(&storage).unwrap();
    let index = storage.join("index.dat");
    let other = storage.join("other");
    fs::write(&index, "spotify").unwrap();
    fs::write(&other, "unrelated").unwrap();
    apply(state.path(), AudioQuality::Lossless).unwrap();
    assert!(!index.exists());
    fs::write(&index, "lossless").unwrap();
    apply(state.path(), AudioQuality::Normal).unwrap();
    assert!(!index.exists());
    fs::write(&index, "normal").unwrap();
    apply(state.path(), AudioQuality::Lossless).unwrap();
    assert_eq!(fs::read_to_string(&index).unwrap(), "lossless");
    apply(state.path(), AudioQuality::SpotifyDefault).unwrap();
    assert_eq!(fs::read_to_string(&index).unwrap(), "spotify");
    assert_eq!(fs::read_to_string(other).unwrap(), "unrelated");
}

#[test]
fn locked_state_is_not_modified() {
    let state = tempfile::tempdir().unwrap();
    let lock = fs::File::create(state.path().join(".lock")).unwrap();
    lock.try_lock().unwrap();
    assert!(apply(state.path(), AudioQuality::High).is_err());
    assert!(!state.path().join("settings/prefs").exists());
}

#[cfg(unix)]
#[test]
fn refuses_linked_settings_files() {
    let state = tempfile::tempdir().unwrap();
    let settings = state.path().join("settings");
    fs::create_dir(&settings).unwrap();
    let other = state.path().join("other");
    fs::write(&other, "original").unwrap();
    std::os::unix::fs::symlink(&other, settings.join("prefs")).unwrap();
    assert!(apply(state.path(), AudioQuality::High).is_err());
    assert_eq!(fs::read_to_string(other).unwrap(), "original");
}

#[test]
#[ignore = "Requires an isolated, paired Soloist test directory and Spotify access"]
fn live_soloist_audio_quality() {
    use crate::integration::{credentials::Credentials, soloist::Soloist, spotify::Spotify};
    use std::time::{Duration, Instant};
    let root = std::path::PathBuf::from(std::env::var_os("ROROTIFY_SOLOIST_TEST_DIR").unwrap());
    assert_ne!(
        root.canonicalize().unwrap(),
        super::super::install::install_directory()
            .unwrap()
            .canonicalize()
            .unwrap()
    );
    let uri = std::env::var("ROROTIFY_SOLOIST_TEST_URI").unwrap();
    let config = crate::config::ConfigStore::from_path(root.join("config.toml"));
    assert!(config.error.is_none());
    let quality = config.value.playback.audio_quality;
    let mut api = Spotify::new(Credentials::load().unwrap()).unwrap();
    assert!(!api.state().unwrap().playing, "Spotify is already playing");
    let key = api.credentials.soloist_key.as_deref().unwrap();
    let mut local =
        Soloist::launch_in(key, Some(&uri), quality, 50, &root, &root.join("cache")).unwrap();
    local.wait_authenticated().unwrap();
    let deadline = Instant::now() + Duration::from_secs(14);
    let mut state = rorotify_core::PlaybackState::default();
    let mut poll_at = Instant::now();
    while Instant::now() < deadline {
        if Instant::now() >= poll_at {
            local.send("get_state", serde_json::json!({})).unwrap();
            poll_at = Instant::now() + Duration::from_millis(300);
        }
        if let Some(event) = local.read().unwrap() {
            crate::integration::soloist::update_local_state(&mut state, &event);
            if state.playing && state.position_ms > 1000 {
                assert_eq!(
                    state.track.as_ref().map(|t| t.uri.as_str()),
                    Some(uri.as_str())
                );
                drop(local);
                if let Some(tier) = &values(quality)[0] {
                    let expected = format!("{}={tier}", KEYS[0]);
                    let users = fs::read_dir(root.join("state/settings/Users")).unwrap();
                    assert!(users.flatten().any(|dir| {
                        fs::read_to_string(dir.path().join("prefs"))
                            .is_ok_and(|prefs| prefs.lines().any(|line| line == expected))
                    }));
                }
                return;
            }
        }
    }
    panic!("Playback did not advance");
}
