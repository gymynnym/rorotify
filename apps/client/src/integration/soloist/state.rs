use crate::integration::playback::parse_repeat_mode;
use rorotify_core::{Device, PlaybackState};
use rust_i18n::t;
use serde_json::Value;
use std::time::Instant;

pub(in crate::integration) fn update_local_state(state: &mut PlaybackState, value: &Value) -> bool {
    match value["type"].as_str().unwrap_or("") {
        "playback_state" => {
            state.volume = value["volume"].as_u64().map(|volume| volume.min(100) as u8);
            state.track = super::track::parse_track(&value["item"]);
            state.playing = value["status"] == "playing";
            state.position_ms = value["position"]["position_ms"].as_u64().unwrap_or(0);
            state.observed_at = Instant::now();
            state.shuffle = value["options"]["shuffle"].as_bool().unwrap_or(false);
            state.repeat = parse_repeat_mode(value["options"]["repeat"].as_str().unwrap_or("off"));
            state.device = Some(Device {
                id: "@soloist".into(),
                name: t!("integration.local_device_name").into_owned(),
                active: true,
                restricted: false,
            });
        }
        "volume_changed" => {
            if let Some(volume) = value["volume"].as_u64() {
                state.volume = Some(volume.min(100) as u8);
            }
        }
        "track_changed" => {
            state.track = super::track::parse_track(&value["item"]);
            state.position_ms = 0;
            state.observed_at = Instant::now();
        }
        "playback_changed" => {
            state.position_ms = state.position();
            state.observed_at = Instant::now();
            state.playing = value["status"] == "playing";
        }
        "position_sync" => {
            state.position_ms = value["position"]["position_ms"].as_u64().unwrap_or(0);
            state.observed_at = Instant::now();
        }
        "options_changed" => {
            state.shuffle = value["options"]["shuffle"].as_bool().unwrap_or(false);
            state.repeat = parse_repeat_mode(value["options"]["repeat"].as_str().unwrap_or("off"));
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use rorotify_core::Track;
    use serde_json::json;
    use std::time::Duration;

    #[test]
    fn volume_updates_preserve_track_and_playback_position() {
        let mut state = PlaybackState {
            track: Some(Track {
                uri: "spotify:track:example".into(),
                ..Default::default()
            }),
            position_ms: 1200,
            volume: Some(70),
            ..Default::default()
        };
        assert!(update_local_state(
            &mut state,
            &json!({"type":"volume_changed","volume":0})
        ));
        assert_eq!(state.volume, Some(0));
        assert_eq!(state.position_ms, 1200);
        assert_eq!(state.track.as_ref().unwrap().uri, "spotify:track:example");
        update_local_state(&mut state, &json!({"type":"volume_changed","volume":null}));
        assert_eq!(state.volume, Some(0));
        update_local_state(&mut state, &json!({"type":"playback_state","volume":42}));
        assert_eq!(state.volume, Some(42));
    }

    #[test]
    fn pause_preserves_interpolated_position() {
        let mut state = PlaybackState {
            playing: true,
            position_ms: 1000,
            observed_at: Instant::now() - Duration::from_secs(2),
            track: Some(Track {
                duration_ms: 10000,
                ..Default::default()
            }),
            ..Default::default()
        };
        update_local_state(
            &mut state,
            &json!({"type":"playback_changed", "status":"paused"}),
        );
        assert!(!state.playing);
        assert!(state.position_ms >= 3000 && state.position_ms < 3100);
    }

    #[test]
    fn new_track_does_not_inherit_previous_position() {
        let mut state = PlaybackState {
            position_ms: 9000,
            ..Default::default()
        };
        update_local_state(
            &mut state,
            &json!({"type":"track_changed", "item":{"uri":"spotify:track:test", "decorations":{"identity":{"name":"Test"}}}}),
        );
        assert_eq!(state.position_ms, 0);
        assert_eq!(state.track.unwrap().title, "Test");
    }
}
