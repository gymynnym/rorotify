use std::{
    ffi::c_void,
    time::{Duration, Instant},
};

use async_channel::Receiver;
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};

const DEFAULT_SEEK_STEP_MS: i64 = 5_000;
const POSITION_DRIFT_TOLERANCE_MS: u64 = 1_500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OsMediaCommand {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Stop,
    SeekRelative(i64),
    SeekTo(u64),
    SetVolume(u8),
    SetShuffle(bool),
    Raise,
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MediaMetadataSnapshot {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover_url: Option<String>,
    pub duration_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MediaStatus {
    Stopped,
    Paused { position_ms: u64 },
    Playing { position_ms: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MediaSnapshot {
    pub metadata: Option<MediaMetadataSnapshot>,
    pub status: MediaStatus,
    pub shuffle: Option<bool>,
    pub volume: Option<u8>,
}

impl Default for MediaSnapshot {
    fn default() -> Self {
        Self {
            metadata: None,
            status: MediaStatus::Stopped,
            shuffle: None,
            volume: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct SyncPlan {
    metadata: bool,
    playback: bool,
    shuffle: bool,
    volume: bool,
}

#[derive(Default)]
struct MediaTracker {
    last: Option<MediaSnapshot>,
    synced_at: Option<Instant>,
}

impl MediaTracker {
    fn plan(&mut self, next: &MediaSnapshot, now: Instant) -> SyncPlan {
        let Some(previous) = &self.last else {
            self.last = Some(next.clone());
            self.synced_at = Some(now);
            return SyncPlan {
                metadata: true,
                playback: true,
                shuffle: true,
                volume: next.volume.is_some(),
            };
        };
        let metadata = previous.metadata != next.metadata;
        let playback =
            metadata || playback_changed(previous.status, next.status, self.synced_at, now);
        let shuffle = previous.shuffle != next.shuffle;
        let volume = previous.volume != next.volume && next.volume.is_some();

        if metadata || playback || shuffle || volume {
            if playback {
                self.synced_at = Some(now);
            }
            self.last = Some(next.clone());
        }
        SyncPlan {
            metadata,
            playback,
            shuffle,
            volume,
        }
    }
}

fn playback_changed(
    previous: MediaStatus,
    next: MediaStatus,
    synced_at: Option<Instant>,
    now: Instant,
) -> bool {
    match (previous, next) {
        (MediaStatus::Stopped, MediaStatus::Stopped) => false,
        (MediaStatus::Paused { position_ms: a }, MediaStatus::Paused { position_ms: b }) => a != b,
        (MediaStatus::Playing { position_ms: a }, MediaStatus::Playing { position_ms: b }) => {
            let elapsed_ms = synced_at
                .map(|since| now.saturating_duration_since(since).as_millis() as u64)
                .unwrap_or(0);
            let expected = a.saturating_add(elapsed_ms);
            expected.abs_diff(b) >= POSITION_DRIFT_TOLERANCE_MS
        }
        _ => true,
    }
}

fn translate_event(event: MediaControlEvent) -> Option<OsMediaCommand> {
    match event {
        MediaControlEvent::Play => Some(OsMediaCommand::Play),
        MediaControlEvent::Pause => Some(OsMediaCommand::Pause),
        MediaControlEvent::Toggle => Some(OsMediaCommand::Toggle),
        MediaControlEvent::Next => Some(OsMediaCommand::Next),
        MediaControlEvent::Previous => Some(OsMediaCommand::Previous),
        MediaControlEvent::Stop => Some(OsMediaCommand::Stop),
        MediaControlEvent::Seek(SeekDirection::Forward) => {
            Some(OsMediaCommand::SeekRelative(DEFAULT_SEEK_STEP_MS))
        }
        MediaControlEvent::Seek(SeekDirection::Backward) => {
            Some(OsMediaCommand::SeekRelative(-DEFAULT_SEEK_STEP_MS))
        }
        MediaControlEvent::SeekBy(direction, offset) => {
            let delta = i64::try_from(offset.as_millis()).unwrap_or(i64::MAX);
            let signed = match direction {
                SeekDirection::Forward => delta,
                SeekDirection::Backward => -delta,
            };
            Some(OsMediaCommand::SeekRelative(signed))
        }
        MediaControlEvent::SetPosition(MediaPosition(position)) => {
            Some(OsMediaCommand::SeekTo(position.as_millis() as u64))
        }
        MediaControlEvent::SetVolume(volume) if volume.is_finite() => {
            let percent = (volume.clamp(0.0, 1.0) * 100.0).round() as u8;
            Some(OsMediaCommand::SetVolume(percent))
        }
        MediaControlEvent::SetShuffle(enabled) => Some(OsMediaCommand::SetShuffle(enabled)),
        MediaControlEvent::Raise => Some(OsMediaCommand::Raise),
        MediaControlEvent::Quit => Some(OsMediaCommand::Quit),
        _ => None,
    }
}

fn to_media_playback(status: MediaStatus) -> MediaPlayback {
    match status {
        MediaStatus::Stopped => MediaPlayback::Stopped,
        MediaStatus::Paused { position_ms } => MediaPlayback::Paused {
            progress: Some(MediaPosition(Duration::from_millis(position_ms))),
        },
        MediaStatus::Playing { position_ms } => MediaPlayback::Playing {
            progress: Some(MediaPosition(Duration::from_millis(position_ms))),
        },
    }
}

pub(crate) fn sanitize_cover_url(url: Option<&str>) -> Option<String> {
    url.filter(|value| value.starts_with("https://"))
        .map(str::to_owned)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn session_bus_available() -> bool {
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some() {
        return true;
    }
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(|dir| std::path::PathBuf::from(dir).join("bus"))
        .is_some_and(|path| path.exists())
}

pub(crate) struct OsMediaControls {
    controls: MediaControls,
    tracker: MediaTracker,
}

impl OsMediaControls {
    pub(crate) fn start(hwnd: Option<*mut c_void>) -> Option<(Self, Receiver<OsMediaCommand>)> {
        #[cfg(target_os = "windows")]
        hwnd?;

        #[cfg(all(unix, not(target_os = "macos")))]
        if !session_bus_available() {
            return None;
        }

        let config = PlatformConfig {
            dbus_name: "rorotify",
            display_name: "Rorotify",
            hwnd,
        };
        let mut controls = MediaControls::new(config).ok()?;
        let (tx, rx) = async_channel::bounded(32);
        controls
            .attach(move |event| {
                if let Some(command) = translate_event(event) {
                    let _ = tx.try_send(command);
                }
            })
            .ok()?;
        Some((
            Self {
                controls,
                tracker: MediaTracker::default(),
            },
            rx,
        ))
    }

    pub(crate) fn sync(&mut self, snapshot: &MediaSnapshot) {
        let plan = self.tracker.plan(snapshot, Instant::now());
        if plan.metadata {
            let metadata = match &snapshot.metadata {
                Some(info) => MediaMetadata {
                    title: (!info.title.is_empty()).then_some(info.title.as_str()),
                    artist: (!info.artist.is_empty()).then_some(info.artist.as_str()),
                    album: (!info.album.is_empty()).then_some(info.album.as_str()),
                    cover_url: info.cover_url.as_deref(),
                    duration: (info.duration_ms > 0)
                        .then(|| Duration::from_millis(info.duration_ms)),
                },
                None => MediaMetadata::default(),
            };
            let _ = self.controls.set_metadata(metadata);
        }
        if plan.playback {
            let _ = self
                .controls
                .set_playback(to_media_playback(snapshot.status));
        }
        #[cfg(target_os = "macos")]
        if plan.shuffle {
            let _ = self.controls.set_shuffle(snapshot.shuffle);
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        if plan.volume
            && let Some(volume) = snapshot.volume
        {
            let _ = self.controls.set_volume(f64::from(volume) / 100.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metadata(title: &str) -> MediaMetadataSnapshot {
        MediaMetadataSnapshot {
            title: title.into(),
            artist: "Artist".into(),
            album: "Album".into(),
            cover_url: Some("https://i.scdn.co/image/cover".into()),
            duration_ms: 180_000,
        }
    }

    #[test]
    fn tracker_syncs_initial_state_and_suppresses_steady_playing_ticks() {
        let start = Instant::now();
        let mut tracker = MediaTracker::default();
        let playing = MediaSnapshot {
            metadata: Some(metadata("Track A")),
            status: MediaStatus::Playing {
                position_ms: 10_000,
            },
            shuffle: Some(false),
            volume: Some(60),
        };
        let initial = tracker.plan(&playing, start);
        assert_eq!(
            initial,
            SyncPlan {
                metadata: true,
                playback: true,
                shuffle: true,
                volume: true,
            }
        );

        let tick = MediaSnapshot {
            status: MediaStatus::Playing {
                position_ms: 10_500,
            },
            ..playing.clone()
        };
        assert_eq!(
            tracker.plan(&tick, start + Duration::from_millis(500)),
            SyncPlan::default()
        );

        let jumped = MediaSnapshot {
            status: MediaStatus::Playing {
                position_ms: 45_000,
            },
            ..playing.clone()
        };
        assert_eq!(
            tracker.plan(&jumped, start + Duration::from_secs(1)),
            SyncPlan {
                metadata: false,
                playback: true,
                shuffle: false,
                volume: false,
            }
        );

        let paused = MediaSnapshot {
            status: MediaStatus::Paused {
                position_ms: 45_500,
            },
            ..playing.clone()
        };
        assert_eq!(
            tracker.plan(&paused, start + Duration::from_millis(1500)),
            SyncPlan {
                metadata: false,
                playback: true,
                shuffle: false,
                volume: false,
            }
        );

        let paused_seek = MediaSnapshot {
            status: MediaStatus::Paused {
                position_ms: 20_000,
            },
            ..paused
        };
        assert_eq!(
            tracker.plan(&paused_seek, start + Duration::from_secs(2)),
            SyncPlan {
                metadata: false,
                playback: true,
                shuffle: false,
                volume: false,
            }
        );
    }

    #[test]
    fn tracker_republishes_playback_whenever_metadata_changes() {
        let start = Instant::now();
        let mut tracker = MediaTracker::default();
        let first = MediaSnapshot {
            metadata: Some(metadata("Track A")),
            status: MediaStatus::Playing { position_ms: 0 },
            shuffle: Some(false),
            volume: None,
        };
        tracker.plan(&first, start);

        let second = MediaSnapshot {
            metadata: Some(metadata("Track B")),
            status: MediaStatus::Playing { position_ms: 0 },
            shuffle: Some(false),
            volume: None,
        };
        assert_eq!(
            tracker.plan(&second, start + Duration::from_millis(200)),
            SyncPlan {
                metadata: true,
                playback: true,
                shuffle: false,
                volume: false,
            }
        );
    }

    #[test]
    fn translates_os_media_events_and_clamps_volume() {
        assert_eq!(
            translate_event(MediaControlEvent::Play),
            Some(OsMediaCommand::Play)
        );
        assert_eq!(
            translate_event(MediaControlEvent::Pause),
            Some(OsMediaCommand::Pause)
        );
        assert_eq!(
            translate_event(MediaControlEvent::Toggle),
            Some(OsMediaCommand::Toggle)
        );
        assert_eq!(
            translate_event(MediaControlEvent::Next),
            Some(OsMediaCommand::Next)
        );
        assert_eq!(
            translate_event(MediaControlEvent::Previous),
            Some(OsMediaCommand::Previous)
        );
        assert_eq!(
            translate_event(MediaControlEvent::Stop),
            Some(OsMediaCommand::Stop)
        );
        assert_eq!(
            translate_event(MediaControlEvent::Seek(SeekDirection::Forward)),
            Some(OsMediaCommand::SeekRelative(DEFAULT_SEEK_STEP_MS))
        );
        assert_eq!(
            translate_event(MediaControlEvent::Seek(SeekDirection::Backward)),
            Some(OsMediaCommand::SeekRelative(-DEFAULT_SEEK_STEP_MS))
        );
        assert_eq!(
            translate_event(MediaControlEvent::SeekBy(
                SeekDirection::Backward,
                Duration::from_secs(10)
            )),
            Some(OsMediaCommand::SeekRelative(-10_000))
        );
        assert_eq!(
            translate_event(MediaControlEvent::SetPosition(MediaPosition(
                Duration::from_millis(42_500)
            ))),
            Some(OsMediaCommand::SeekTo(42_500))
        );
        assert_eq!(
            translate_event(MediaControlEvent::SetVolume(1.5)),
            Some(OsMediaCommand::SetVolume(100))
        );
        assert_eq!(
            translate_event(MediaControlEvent::SetVolume(-0.2)),
            Some(OsMediaCommand::SetVolume(0))
        );
        assert_eq!(
            translate_event(MediaControlEvent::SetVolume(f64::NAN)),
            None
        );
        assert_eq!(
            translate_event(MediaControlEvent::SetShuffle(true)),
            Some(OsMediaCommand::SetShuffle(true))
        );
        assert_eq!(
            translate_event(MediaControlEvent::Raise),
            Some(OsMediaCommand::Raise)
        );
        assert_eq!(
            translate_event(MediaControlEvent::Quit),
            Some(OsMediaCommand::Quit)
        );
    }

    #[test]
    fn cover_url_accepts_only_https_urls() {
        assert_eq!(
            sanitize_cover_url(Some("https://i.scdn.co/image/abc")).as_deref(),
            Some("https://i.scdn.co/image/abc")
        );
        assert_eq!(sanitize_cover_url(Some("http://i.scdn.co/image/abc")), None);
        assert_eq!(sanitize_cover_url(Some("file:///tmp/a.jpg")), None);
        assert_eq!(sanitize_cover_url(None), None);
    }
}
