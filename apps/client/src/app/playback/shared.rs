use super::{Playback, queue::Queue};
use crate::integration::playback::PlaybackCommand;
use anyhow::{Result, ensure};
use async_channel::Sender;
use rorotify_gam::{
    session::GamCommand,
    state::{Action, Permissions, SharedState},
};
use rust_i18n::t;
use std::time::{Duration, Instant};

pub(super) struct SharedPlayback {
    sender: Sender<GamCommand>,
    local_queue: Queue,
    local_writer: Option<super::queue::QueueWriter>,
    pub permissions: Permissions,
    pub host: bool,
    pub(super) ready: bool,
    loaded: Option<u64>,
    desired: Option<Target>,
    next_sync: Instant,
    suspended: bool,
    ended: bool,
}
#[derive(Clone)]
struct Target {
    item: Option<u64>,
    position: u64,
    playing: bool,
    received: Instant,
}

impl Playback {
    pub(in crate::app) fn authenticated(&self) -> bool {
        self.user_name.is_some()
    }
    pub(in crate::app) fn user_avatar(&self) -> Option<&str> {
        self.user_avatar.as_deref()
    }
    pub(in crate::app) fn enter_gam(&mut self, sender: Sender<GamCommand>) -> Result<()> {
        ensure!(self.authenticated(), "{}", t!("gam.error.auth_required"));
        ensure!(self.gam.is_none() && !self.busy, "{}", t!("gam.error.busy"));
        let local_queue = std::mem::take(&mut self.queue);
        let local_writer = self.queue_store.writer.take();
        if self.active_session_id.take().is_some() {
            self.dispatch(PlaybackCommand::StopTrack);
        }
        self.state.track = None;
        self.state.playing = false;
        self.state.position_ms = 0;
        self.transition_backup = None;
        self.deferred_end = None;
        self.gam = Some(SharedPlayback {
            sender,
            local_queue,
            local_writer,
            permissions: Permissions::default(),
            host: false,
            ready: false,
            loaded: None,
            desired: None,
            next_sync: Instant::now(),
            suspended: false,
            ended: false,
        });
        Ok(())
    }
    pub(in crate::app) fn leave_gam(&mut self) {
        let Some(gam) = self.gam.take() else {
            return;
        };
        self.queue = gam.local_queue;
        self.queue_store.writer = gam.local_writer;
        self.active_session_id = None;
        self.deferred_end = None;
        self.transition_backup = None;
        self.state.track = None;
        self.state.playing = false;
        self.state.position_ms = 0;
        self.dispatch(PlaybackCommand::StopTrack);
    }
    pub(in crate::app) fn gam_snapshot(
        &mut self,
        state: &SharedState,
        permissions: Permissions,
        host: bool,
        ready: bool,
        changed: bool,
    ) {
        if let Some(gam) = &mut self.gam {
            gam.permissions = permissions;
            gam.host = host;
            gam.ready = ready;
            self.queue = state.queue.clone();
            if changed {
                gam.ended = false;
                let item = self.queue.current().map(|entry| entry.id);
                if gam.loaded != item {
                    gam.suspended = false;
                }
                self.gam_position(item, state.position_ms, state.playing);
            }
        }
    }
    pub(in crate::app) fn gam_position(&mut self, item: Option<u64>, position: u64, playing: bool) {
        let duration = self
            .queue
            .current()
            .map(|entry| entry.track.duration_ms)
            .unwrap_or(0);
        if let Some(gam) = &mut self.gam {
            if item != self.queue.current().map(|entry| entry.id) {
                return;
            }
            if gam
                .desired
                .as_ref()
                .is_some_and(|previous| previous.item != item || previous.playing != playing)
            {
                gam.next_sync = Instant::now();
            }
            gam.desired = Some(Target {
                item,
                position: position.min(duration.saturating_sub(1)),
                playing,
                received: Instant::now(),
            });
        }
        self.reconcile_gam();
    }
    pub(in crate::app) fn request_gam(&mut self, action: Action) -> Result<()> {
        let gam = self
            .gam
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("{}", t!("gam.error.not_active")))?;
        ensure!(gam.ready, "{}", t!("gam.error.not_ready"));
        ensure!(
            action.allowed(gam.permissions, gam.host),
            "{}",
            t!("gam.error.no_permission")
        );
        gam.sender
            .try_send(GamCommand::Request(action))
            .map_err(|_| anyhow::anyhow!("{}", t!("gam.error.send_failed")))
    }
    pub(in crate::app) fn permits(&self, action: &Action) -> bool {
        self.gam
            .as_ref()
            .is_none_or(|gam| gam.ready && action.allowed(gam.permissions, gam.host))
    }
    pub(in crate::app) fn gam_active(&self) -> bool {
        self.gam.is_some()
    }

    pub(super) fn route_gam(&mut self, command: &PlaybackCommand) -> bool {
        if self.gam.is_none() {
            return false;
        }
        let action = match command {
            PlaybackCommand::Play => Action::Play,
            PlaybackCommand::Pause => Action::Pause,
            PlaybackCommand::Next => Action::Next,
            PlaybackCommand::Previous => Action::Previous,
            PlaybackCommand::Seek(position_ms) => Action::Seek {
                position_ms: *position_ms,
            },
            PlaybackCommand::Shuffle(enabled) => Action::Shuffle { enabled: *enabled },
            PlaybackCommand::Repeat(mode) => Action::Repeat { mode: *mode },
            PlaybackCommand::Transfer(_)
            | PlaybackCommand::PlayExternal { .. }
            | PlaybackCommand::TransferLocal { .. }
            | PlaybackCommand::StopTrack => {
                self.error = Some(t!("gam.error.device_locked").into_owned());
                return true;
            }
            _ => return false,
        };
        if let Err(error) = self.request_gam(action) {
            self.error = Some(error.to_string());
        }
        true
    }

    pub(super) fn reconcile_gam(&mut self) {
        let Some(gam) = &mut self.gam else {
            return;
        };
        if self.busy || gam.suspended || gam.ended || Instant::now() < gam.next_sync {
            return;
        }
        let Some(target) = gam.desired.clone() else {
            return;
        };
        let Some(entry) = self
            .queue
            .current()
            .cloned()
            .filter(|entry| Some(entry.id) == target.item)
        else {
            return;
        };
        let position = target
            .position
            .saturating_add(if target.playing {
                target.received.elapsed().as_millis() as u64
            } else {
                0
            })
            .min(entry.track.duration_ms.saturating_sub(1));
        if gam.loaded != target.item || self.active_session_id.is_none() {
            if !target.playing {
                if self.active_session_id.take().is_some() {
                    gam.loaded = None;
                    self.dispatch(PlaybackCommand::StopTrack);
                }
                self.state.track = Some(entry.track);
                self.state.position_ms = position;
                self.state.playing = false;
                return;
            }
            gam.loaded = target.item;
            gam.next_sync = Instant::now() + Duration::from_millis(700);
            self.active_session_id = self.dispatch(PlaybackCommand::StartTrack(entry.track));
            return;
        }
        if self.state.playing != target.playing {
            gam.next_sync = Instant::now() + Duration::from_millis(700);
            self.dispatch(if target.playing {
                PlaybackCommand::Play
            } else {
                PlaybackCommand::Pause
            });
        } else if self.state.position().abs_diff(position) > 1200 {
            gam.next_sync = Instant::now() + Duration::from_secs(3);
            self.dispatch(PlaybackCommand::Seek(position));
        }
    }

    pub(super) fn gam_clock(&mut self) {
        self.reconcile_gam();
        if let Some(gam) = &self.gam
            && gam.host
            && !self.busy
            && !gam.suspended
            && let Some(target) = &gam.desired
            && gam.loaded == target.item
            && self.active_session_id.is_some()
            && self.state.playing == target.playing
        {
            let _ = gam.sender.try_send(GamCommand::Observe {
                item: target.item,
                position_ms: self.state.position(),
                playing: self.state.playing,
            });
        }
    }
    pub(in crate::app) fn retry_gam_playback(&mut self) {
        if let Some(gam) = &mut self.gam {
            gam.suspended = false;
            gam.loaded = None;
            gam.next_sync = Instant::now();
        }
        self.error = None;
        self.reconcile_gam();
    }

    pub(super) fn gam_failed(&mut self) {
        if let Some(gam) = &mut self.gam {
            gam.suspended = true;
        }
    }

    pub(super) fn gam_ended(&mut self) {
        if let Some(gam) = &mut self.gam {
            gam.ended = true;
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::integration::playback::PlaybackConnection;
    use rorotify_core::{PlaybackState, Track};
    pub(in crate::app::playback) fn playback() -> (
        Playback,
        async_channel::Receiver<crate::integration::playback::PlaybackRequest>,
    ) {
        let (connection, requests) = PlaybackConnection::fixture();
        (
            Playback {
                state: PlaybackState::default(),
                queue: Queue::default(),
                queue_store: Default::default(),
                external_device_queue: true,
                active_session_id: None,
                next_request: 1,
                pending_id: None,
                pending_device: None,
                intent: None,
                transition_backup: None,
                deferred_end: None,
                devices: Vec::new(),
                devices_loading: false,
                soloist_pairing_required: false,
                soloist_paired: false,
                soloist_active: false,
                status: String::new(),
                error: None,
                api_errors: Default::default(),
                busy: false,
                queue_visible: 0..24,
                queue_history: Default::default(),
                user_id: Some("user-1".into()),
                user_name: Some("User".into()),
                user_avatar: None,
                gam: None,
                volume_control: Default::default(),
                connection,
                queue_scroll: Default::default(),
                queue_rows: Default::default(),
                _events: gpui::Task::ready(()),
                _clock: gpui::Task::ready(()),
            },
            requests,
        )
    }

    fn track() -> Track {
        Track {
            uri: format!("spotify:track:{}", "a".repeat(22)),
            duration_ms: 180_000,
            ..Default::default()
        }
    }
    #[test]
    fn shared_queue_requests_preserve_local_storage_and_restore_without_autoplay() {
        let (mut playback, local) = playback();
        playback.queue.append(vec![track()]).unwrap();
        let path = std::env::temp_dir().join(format!(
            "gam-local-{}.toml",
            rorotify_gam::crypto::identifier()
        ));
        super::super::queue::persistence::save(&playback.queue, &path).unwrap();
        playback.queue_store.writer = Some(
            super::super::queue::QueueWriter::start(path.clone())
                .unwrap()
                .0,
        );
        let original = std::fs::read(&path).unwrap();
        let (sender, commands) = async_channel::bounded(8);
        playback.enter_gam(sender).unwrap();
        assert!(playback.queue_store.writer.is_none());
        playback.gam_snapshot(
            &SharedState::default(),
            Permissions {
                add: true,
                ..Permissions::none()
            },
            false,
            true,
            true,
        );
        assert!(playback.queue_available());
        assert!(!playback.play_now_available());
        playback.enqueue_tracks(vec![track()]).unwrap();
        assert!(matches!(
            commands.try_recv().unwrap(),
            GamCommand::Request(Action::Append { .. })
        ));
        assert!(playback.queue.is_empty());
        assert!(playback.play_track(track()).is_err());
        let mut shared = SharedState::default();
        shared.queue.append(vec![track(), track()]).unwrap();
        playback.gam_snapshot(&shared, Permissions::default(), false, true, true);
        assert!(playback.play_now_available());
        playback.leave_gam();
        assert!(playback.queue_store.writer.is_some());
        assert_eq!(playback.queue.upcoming().count(), 1);
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(matches!(
            local.try_recv().unwrap().command,
            PlaybackCommand::StopTrack
        ));
        assert!(local.try_recv().is_err());
        assert!(!playback.state.playing);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn paused_skip_releases_the_previous_track_and_waits_for_play() {
        let (mut playback, local) = playback();
        let (sender, _) = async_channel::bounded(8);
        playback.enter_gam(sender).unwrap();
        let mut state = SharedState::default();
        state.queue.play_now(track()).unwrap();
        let next = Track {
            title: "Next".into(),
            ..track()
        };
        state.queue.push(next.clone()).unwrap();
        state.playing = true;
        playback.gam_snapshot(&state, Permissions::default(), false, true, true);
        assert!(matches!(
            local.try_recv().unwrap().command,
            PlaybackCommand::StartTrack(_)
        ));
        playback.busy = false;
        state.playing = false;
        state.queue.advance(false);
        playback.gam_snapshot(&state, Permissions::default(), false, true, true);
        assert!(matches!(
            local.try_recv().unwrap().command,
            PlaybackCommand::StopTrack
        ));
        assert!(playback.active_session_id.is_none());
        assert!(!playback.state.playing);
        assert_eq!(playback.state.track.as_ref(), Some(&next));
        playback.busy = false;
        playback.gam_clock();
        assert!(local.try_recv().is_err());
        state.playing = true;
        playback.gam_snapshot(&state, Permissions::default(), false, true, true);
        assert!(
            matches!(local.try_recv().unwrap().command, PlaybackCommand::StartTrack(track) if track == next)
        );
    }

    #[test]
    fn host_controls_and_local_playback_sync_use_separate_command_paths() {
        let (mut playback, local) = playback();
        let (sender, commands) = async_channel::bounded(8);
        playback.enter_gam(sender).unwrap();
        let mut state = SharedState::default();
        let entry = state.queue.play_now(track()).unwrap();
        playback.gam_snapshot(&state, Permissions::default(), true, true, true);
        assert!(local.try_recv().is_err());
        assert!(playback.permits(&Action::Pause));
        playback.send(PlaybackCommand::Play);
        assert!(matches!(
            commands.try_recv().unwrap(),
            GamCommand::Request(Action::Play)
        ));
        assert!(local.try_recv().is_err());
        state.playing = true;
        state.position_ms = 20_000;
        playback.gam_snapshot(&state, Permissions::default(), true, true, true);
        assert!(matches!(
            local.try_recv().unwrap().command,
            PlaybackCommand::StartTrack(_)
        ));
        playback.busy = false;
        playback.state.track = Some(track());
        playback.state.playing = true;
        playback.gam.as_mut().unwrap().next_sync = Instant::now();
        playback.reconcile_gam();
        assert!(
            matches!(local.try_recv().unwrap().command,PlaybackCommand::Seek(position) if (20_000..22_000).contains(&position))
        );
        playback.busy = false;
        playback.reconcile_gam();
        assert!(local.try_recv().is_err());
        playback.gam_position(Some(entry.id), 21_000, false);
        assert!(matches!(
            local.try_recv().unwrap().command,
            PlaybackCommand::Pause
        ));
        playback.busy = false;
        playback.gam_ended();
        playback.active_session_id = None;
        playback.gam.as_mut().unwrap().next_sync = Instant::now();
        playback.gam_position(Some(entry.id), 21_000, true);
        assert!(local.try_recv().is_err());
    }
    #[test]
    fn spotify_profile_is_required_before_entering_gam() {
        let (mut playback, _) = playback();
        playback.user_name = None;
        let (sender, _) = async_channel::bounded(8);
        assert!(playback.enter_gam(sender).is_err());
        assert!(playback.gam.is_none());
    }
}
