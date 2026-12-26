use std::ffi::c_void;

use gpui::{Context, Window};
use rorotify_gam::state::Action;

use super::Playback;
use crate::{
    app::Client,
    integration::{
        os_media::{
            MediaMetadataSnapshot, MediaSnapshot, MediaStatus, OsMediaCommand, OsMediaControls,
            sanitize_cover_url,
        },
        playback::PlaybackCommand,
    },
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct OsMediaOutcome {
    pub playback_changed: bool,
    pub queue_changed: bool,
    pub raise: bool,
    pub quit: bool,
}

#[cfg(target_os = "windows")]
fn window_hwnd(window: &Window) -> Option<*mut c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as *mut c_void),
        _ => None,
    }
}

#[cfg(not(target_os = "windows"))]
fn window_hwnd(_window: &Window) -> Option<*mut c_void> {
    None
}

impl Playback {
    pub(super) fn os_media_snapshot(&self) -> MediaSnapshot {
        if !self.authenticated() {
            return MediaSnapshot::default();
        }
        let Some(track) = self.state.track.as_ref() else {
            return MediaSnapshot::default();
        };
        let duration_ms = track.duration_ms;
        let position_ms = if duration_ms > 0 {
            self.state.position().min(duration_ms)
        } else {
            self.state.position()
        };
        let status = if self.playing() {
            MediaStatus::Playing { position_ms }
        } else {
            MediaStatus::Paused { position_ms }
        };
        let shuffle = (self.can_control()
            && self.permits(&Action::Shuffle {
                enabled: !self.queue.shuffled(),
            }))
        .then(|| self.queue.shuffled());
        MediaSnapshot {
            metadata: Some(MediaMetadataSnapshot {
                title: track.title.clone(),
                artist: track.artist.clone(),
                album: track.album.clone(),
                cover_url: sanitize_cover_url(track.artwork_url.as_deref()),
                duration_ms,
            }),
            status,
            shuffle,
            volume: self.volume(),
        }
    }

    pub(super) fn apply_os_media_command(&mut self, command: OsMediaCommand) -> OsMediaOutcome {
        let mut outcome = OsMediaOutcome::default();
        match command {
            OsMediaCommand::Raise => {
                outcome.raise = true;
                return outcome;
            }
            OsMediaCommand::Quit => {
                outcome.quit = true;
                return outcome;
            }
            _ => {}
        }
        if !self.authenticated() {
            return outcome;
        }
        match command {
            OsMediaCommand::Play => {
                if self.can_control() && !self.playing() && self.permits(&Action::Play) {
                    self.toggle();
                    outcome.playback_changed = true;
                }
            }
            OsMediaCommand::Pause => {
                if self.can_control() && self.playing() && self.permits(&Action::Pause) {
                    self.toggle();
                    outcome.playback_changed = true;
                }
            }
            OsMediaCommand::Toggle => {
                let action = if self.playing() {
                    Action::Pause
                } else {
                    Action::Play
                };
                if self.can_control() && self.permits(&action) {
                    self.toggle();
                    outcome.playback_changed = true;
                }
            }
            OsMediaCommand::Next => {
                if self.can_control() && self.permits(&Action::Next) {
                    self.send(PlaybackCommand::Next);
                    outcome.playback_changed = true;
                    outcome.queue_changed = true;
                }
            }
            OsMediaCommand::Previous => {
                if self.can_control() && self.permits(&Action::Previous) {
                    self.send(PlaybackCommand::Previous);
                    outcome.playback_changed = true;
                    outcome.queue_changed = true;
                }
            }
            OsMediaCommand::Stop => {
                if self.local_session_active() && !self.gam_active() {
                    self.send(PlaybackCommand::StopTrack);
                    outcome.playback_changed = true;
                } else if self.can_control() && self.playing() && self.permits(&Action::Pause) {
                    self.toggle();
                    outcome.playback_changed = true;
                }
            }
            OsMediaCommand::SeekRelative(delta_ms) => {
                let duration = self.duration();
                if self.can_control() && duration > 0 {
                    let target = (i128::from(self.state.position()) + i128::from(delta_ms))
                        .clamp(0, i128::from(duration.saturating_sub(1)))
                        as u64;
                    if self.permits(&Action::Seek {
                        position_ms: target,
                    }) {
                        self.send(PlaybackCommand::Seek(target));
                        outcome.playback_changed = true;
                    }
                }
            }
            OsMediaCommand::SeekTo(position_ms) => {
                let duration = self.duration();
                if self.can_control() && duration > 0 {
                    let target = position_ms.min(duration.saturating_sub(1));
                    if self.permits(&Action::Seek {
                        position_ms: target,
                    }) {
                        self.send(PlaybackCommand::Seek(target));
                        outcome.playback_changed = true;
                    }
                }
            }
            OsMediaCommand::SetVolume(volume) => {
                if self.volume().is_some() {
                    self.send(PlaybackCommand::Volume(volume.min(100)));
                    outcome.playback_changed = true;
                }
            }
            OsMediaCommand::SetShuffle(enabled) => {
                if self.can_control() && self.permits(&Action::Shuffle { enabled }) {
                    self.send(PlaybackCommand::Shuffle(enabled));
                    outcome.playback_changed = true;
                    outcome.queue_changed = true;
                }
            }
            OsMediaCommand::Raise | OsMediaCommand::Quit => unreachable!(),
        }
        outcome
    }
}

impl Client {
    pub(in crate::app) fn init_os_media(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((controls, events)) = OsMediaControls::start(window_hwnd(window)) else {
            return;
        };
        *self.os_media.borrow_mut() = Some(controls);
        self.sync_os_media();
        self._os_media_events = Some(cx.spawn_in(window, async move |client, cx| {
            while let Ok(command) = events.recv().await {
                if client
                    .update_in(cx, |client, window, cx| {
                        client.handle_os_media_command(command, window, cx);
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    pub(in crate::app) fn sync_os_media(&self) {
        if let Ok(mut slot) = self.os_media.try_borrow_mut()
            && let Some(controls) = slot.as_mut()
        {
            let snapshot = self.playback.os_media_snapshot();
            controls.sync(&snapshot);
        }
    }

    fn handle_os_media_command(
        &mut self,
        command: OsMediaCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let outcome = self.playback.apply_os_media_command(command);
        if outcome.quit {
            cx.quit();
            return;
        }
        if outcome.raise {
            window.activate_window();
            cx.activate(true);
        }
        if outcome.queue_changed {
            self.notify_queue(cx);
        }
        if outcome.playback_changed {
            self.notify_playback(cx);
        } else {
            self.sync_os_media();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rorotify_core::Track;
    use rorotify_gam::state::{Permissions, SharedState};

    fn track(id: u64) -> Track {
        Track {
            uri: format!("spotify:track:{id:022}"),
            title: format!("Song {id}"),
            artist: "Artist".into(),
            album: "Album".into(),
            duration_ms: 180_000,
            artwork_url: Some("https://i.scdn.co/image/cover".into()),
            ..Default::default()
        }
    }

    fn ready_playback() -> (
        Playback,
        async_channel::Receiver<crate::integration::playback::PlaybackRequest>,
    ) {
        let (mut playback, rx) = super::super::shared::tests::playback();
        playback.soloist_paired = true;
        playback.state.volume = Some(50);
        playback.queue.append(vec![track(1), track(2)]).unwrap();
        playback.queue.start();
        playback.active_session_id = Some(1);
        playback.state.track = Some(track(1));
        playback.state.playing = true;
        playback.state.position_ms = 30_000;
        playback.state.observed_at = std::time::Instant::now();
        (playback, rx)
    }

    #[test]
    fn snapshot_reflects_active_track_and_clears_when_unauthenticated() {
        let (mut playback, _rx) = ready_playback();
        let snapshot = playback.os_media_snapshot();
        assert_eq!(
            snapshot.metadata.as_ref().map(|m| m.title.as_str()),
            Some("Song 1")
        );
        assert!(matches!(snapshot.status, MediaStatus::Playing { .. }));
        assert_eq!(snapshot.shuffle, Some(false));
        assert_eq!(snapshot.volume, Some(50));

        playback.user_name = None;
        assert_eq!(playback.os_media_snapshot(), MediaSnapshot::default());
    }

    #[test]
    fn os_media_commands_dispatch_playback_seek_shuffle_volume_and_stop() {
        let (mut playback, rx) = ready_playback();

        assert!(
            playback
                .apply_os_media_command(OsMediaCommand::Pause)
                .playback_changed
        );
        assert!(matches!(
            rx.try_recv().unwrap().command,
            PlaybackCommand::Pause
        ));
        playback.busy = false;
        playback.pending_id = None;
        playback.state.playing = false;

        assert!(
            playback
                .apply_os_media_command(OsMediaCommand::SeekTo(120_000))
                .playback_changed
        );
        assert!(matches!(
            rx.try_recv().unwrap().command,
            PlaybackCommand::Seek(120_000)
        ));
        playback.busy = false;
        playback.pending_id = None;

        assert!(
            playback
                .apply_os_media_command(OsMediaCommand::SeekRelative(500_000))
                .playback_changed
        );
        assert!(matches!(
            rx.try_recv().unwrap().command,
            PlaybackCommand::Seek(179_999)
        ));
        playback.busy = false;
        playback.pending_id = None;

        let shuffle = playback.apply_os_media_command(OsMediaCommand::SetShuffle(true));
        assert!(shuffle.playback_changed && shuffle.queue_changed);
        assert!(playback.queue.shuffled());

        assert!(
            playback
                .apply_os_media_command(OsMediaCommand::SetVolume(80))
                .playback_changed
        );
        assert!(matches!(
            rx.try_recv().unwrap().command,
            PlaybackCommand::Volume(80)
        ));
        playback.busy = false;
        playback.pending_id = None;

        assert!(
            playback
                .apply_os_media_command(OsMediaCommand::Stop)
                .playback_changed
        );
        assert!(matches!(
            rx.try_recv().unwrap().command,
            PlaybackCommand::StopTrack
        ));
    }

    #[test]
    fn os_media_commands_enforce_gam_permissions() {
        let (mut playback, _rx) = super::super::shared::tests::playback();
        let (tx, gam_rx) = async_channel::bounded(8);
        playback.enter_gam(tx).unwrap();
        let mut state = SharedState::default();
        state.queue.play_now(track(1)).unwrap();
        state.playing = true;
        playback.gam_snapshot(&state, Permissions::none(), false, true, false);

        assert_eq!(playback.os_media_snapshot().shuffle, None);
        assert!(
            !playback
                .apply_os_media_command(OsMediaCommand::Pause)
                .playback_changed
        );
        assert!(
            !playback
                .apply_os_media_command(OsMediaCommand::Next)
                .playback_changed
        );
        assert!(
            !playback
                .apply_os_media_command(OsMediaCommand::SeekTo(10_000))
                .playback_changed
        );
        assert!(
            !playback
                .apply_os_media_command(OsMediaCommand::SetShuffle(true))
                .playback_changed
        );
        assert!(gam_rx.try_recv().is_err());
    }
}
