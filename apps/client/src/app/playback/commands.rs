use super::{Playback, queue::Queue};
use crate::integration::playback::{PlaybackCommand, PlaybackRequest};
use rust_i18n::t;

pub(super) struct PlaybackIntent {
    pub(super) sent: Option<bool>,
    pub(super) desired: bool,
}

impl Playback {
    pub(super) fn playing(&self) -> bool {
        self.intent
            .as_ref()
            .map_or(self.state.playing, |intent| intent.desired)
    }

    pub(super) fn toggle(&mut self) {
        if let Some(intent) = &mut self.intent {
            intent.desired = !intent.desired;
        } else if self.busy && self.gam.is_none() {
            self.intent = Some(PlaybackIntent {
                sent: None,
                desired: !self.state.playing,
            });
        } else {
            self.send(if self.state.playing {
                PlaybackCommand::Pause
            } else {
                PlaybackCommand::Play
            });
        }
    }

    pub(crate) fn send(&mut self, command: PlaybackCommand) {
        if let PlaybackCommand::Volume(volume) = command {
            self.queue_volume(volume);
            self.flush_volume();
            return;
        }
        if matches!(command, PlaybackCommand::Refresh) {
            self.refresh_devices();
            return;
        }
        if self.route_gam(&command) {
            return;
        }
        if self.busy {
            return;
        }
        match command {
            PlaybackCommand::Next => {
                self.transition(|queue| queue.advance(false));
            }
            PlaybackCommand::Previous => {
                let position = self.state.position();
                self.transition(|queue| queue.previous(position));
            }
            PlaybackCommand::StopTrack => {
                if self.active_session_id.is_none() {
                    return;
                }
                self.active_session_id = None;
                self.deferred_end = None;
                self.dispatch(PlaybackCommand::StopTrack);
            }
            PlaybackCommand::Play
                if self.active_session_id.is_none()
                    && (self.external_device_id().is_none() || self.state.track.is_none()) =>
            {
                if !self.queue.is_empty() {
                    self.transition(Queue::start);
                } else if self.external_device_id().is_none()
                    && let Some(track) = self
                        .state
                        .track
                        .clone()
                        .filter(|track| super::controller::is_playable_uri(&track.uri))
                {
                    if let Err(error) = self.play_track(track) {
                        self.error = Some(error.to_string());
                    }
                } else {
                    self.dispatch(PlaybackCommand::Play);
                }
            }
            PlaybackCommand::Shuffle(enabled) => {
                if self.queue.shuffled() != enabled {
                    let previous = self.queue.clone();
                    self.queue.set_shuffle(enabled);
                    self.record_queue_edit(previous);
                }
            }
            PlaybackCommand::Repeat(repeat) => {
                self.queue.set_repeat(repeat);
                self.queue_store.save(&self.queue);
            }
            PlaybackCommand::Transfer(id) if id == "@soloist" => {
                if self.active_session_id.is_some() {
                    self.error = Some(t!("playback.error.transfer_blocked").into_owned());
                } else {
                    self.transfer_to_local();
                }
            }
            PlaybackCommand::Transfer(id) => {
                self.transfer_to_external(id);
            }
            _ => {
                self.dispatch(command);
            }
        }
    }

    pub(in crate::app) fn refresh_devices(&mut self) {
        if self.gam.is_some() {
            return;
        }
        self.devices_loading = true;
        if !self.connection.send(PlaybackRequest {
            id: 0,
            command: PlaybackCommand::Refresh,
        }) {
            self.devices_loading = false;
        }
    }

    pub(in crate::app) fn soloist_install_blocked(&self) -> bool {
        self.local_session_active()
            || self.gam_active()
            || (self.soloist_active && self.state.playing)
    }

    pub(in crate::app) fn install_soloist(
        &self,
        staged: crate::integration::soloist::install::PreparedInstall,
    ) -> anyhow::Result<async_channel::Receiver<anyhow::Result<()>>> {
        anyhow::ensure!(
            !self.soloist_install_blocked(),
            "{}",
            t!("integration.soloist.busy")
        );
        Ok(self.connection.install_soloist(staged))
    }

    fn transfer_to_local(&mut self) {
        let track = if self.state.playing {
            self.state
                .track
                .clone()
                .filter(|track| super::controller::is_playable_uri(&track.uri))
                .or_else(|| self.queue.current().map(|entry| entry.track.clone()))
        } else {
            None
        };
        let position_ms = track
            .as_ref()
            .filter(|track| {
                self.state
                    .track
                    .as_ref()
                    .is_some_and(|current| current.uri == track.uri)
            })
            .map_or(0, |_| self.state.position());
        let has_track = track.is_some();
        let target_device = self
            .devices
            .iter()
            .find(|device| device.id == "@soloist")
            .cloned()
            .map(|mut device| {
                device.active = true;
                device.restricted = false;
                device
            })
            .unwrap_or_else(|| rorotify_core::Device {
                id: "@soloist".into(),
                name: t!("integration.local_device_name").into_owned(),
                active: true,
                restricted: false,
            });
        if let Some(request_id) =
            self.dispatch(PlaybackCommand::TransferLocal { track, position_ms })
        {
            self.deferred_end = None;
            self.active_session_id = has_track.then_some(request_id);
            self.pending_device = Some((request_id, target_device));
        }
    }

    fn transfer_to_external(&mut self, device_id: String) {
        let uris = self.external_playback_uris(None);
        let position_ms = if uris.first().is_some_and(|uri| {
            self.state
                .track
                .as_ref()
                .is_some_and(|track| track.uri == *uri)
        }) {
            self.state.position()
        } else {
            0
        };
        let target_device = self
            .devices
            .iter()
            .find(|device| device.id == device_id)
            .cloned()
            .map(|mut device| {
                device.active = true;
                device
            });
        let command = if uris.is_empty() {
            PlaybackCommand::Transfer(device_id)
        } else {
            PlaybackCommand::PlayExternal {
                device_id,
                uris,
                position_ms,
            }
        };
        let started_queue = if self.state.track.is_none()
            && self.queue.current().is_none()
            && !self.queue.is_empty()
        {
            let backup = self.queue.clone();
            self.queue.start();
            Some(backup)
        } else {
            None
        };
        if let Some(request_id) = self.dispatch(command) {
            self.active_session_id = None;
            self.deferred_end = None;
            if let Some(backup) = started_queue {
                self.transition_backup = Some((request_id, backup));
            }
            if let Some(device) = target_device {
                self.pending_device = Some((request_id, device));
            }
        } else if let Some(backup) = started_queue {
            self.queue = backup;
        }
    }

    pub(super) fn dispatch(&mut self, command: PlaybackCommand) -> Option<u64> {
        let id = self.next_request;
        self.next_request = id.checked_add(1)?;
        let playing = match command {
            PlaybackCommand::Play
            | PlaybackCommand::StartTrack(_)
            | PlaybackCommand::PlayExternal { .. }
            | PlaybackCommand::TransferLocal { track: Some(_), .. } => Some(true),
            PlaybackCommand::Pause | PlaybackCommand::TransferLocal { track: None, .. } => {
                Some(false)
            }
            _ => None,
        };
        if self.connection.send(PlaybackRequest { id, command }) {
            if self.gam.is_none() {
                self.intent = playing.map(|sent| PlaybackIntent {
                    sent: Some(sent),
                    desired: sent,
                });
            }
            self.busy = true;
            self.pending_id = Some(id);
            self.error = None;
            Some(id)
        } else {
            self.error = Some(t!("playback.error.command_send_failed").into_owned());
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::shared::tests::playback;
    use crate::integration::playback::{PlaybackCommand, PlaybackEvent};

    #[test]
    fn toggles_immediately_and_only_dispatches_the_latest_change_after_ack() {
        let (mut player, commands) = playback();
        player.state.playing = true;
        player.toggle();
        let pause = commands.try_recv().unwrap();
        assert!(matches!(pause.command, PlaybackCommand::Pause));
        assert!(!player.playing());
        player.toggle();
        assert!(player.playing());
        player.toggle();
        assert!(!player.playing());
        assert!(commands.is_empty());
        player.apply(PlaybackEvent::CommandFinished(pause.id));
        assert!(!player.playing());
        assert!(commands.is_empty());
        assert!(!player.busy);

        player.toggle();
        let play = commands.try_recv().unwrap();
        assert!(matches!(play.command, PlaybackCommand::Play));
        assert!(player.playing());
        player.toggle();
        assert!(!player.playing());
        player.apply(PlaybackEvent::CommandFinished(pause.id));
        assert!(commands.is_empty());
        player.apply(PlaybackEvent::CommandFinished(play.id));
        let followup = commands.try_recv().unwrap();
        assert!(matches!(followup.command, PlaybackCommand::Pause));
        assert!(!player.playing());
        player.apply(PlaybackEvent::CommandFinished(followup.id));
        assert!(!player.state.playing);
        assert!(!player.busy);
    }

    #[test]
    fn toggle_during_seek_waits_for_completion_and_then_pauses() {
        let (mut player, commands) = playback();
        player.state.playing = true;
        player.send(PlaybackCommand::Seek(1000));
        let seek = commands.try_recv().unwrap();
        player.toggle();
        assert!(!player.playing());
        assert!(commands.is_empty());
        player.apply(PlaybackEvent::CommandFinished(seek.id));
        assert!(matches!(
            commands.try_recv().unwrap().command,
            PlaybackCommand::Pause
        ));
    }

    #[test]
    fn failed_pause_restores_the_confirmed_state_without_replaying_clicks() {
        let (mut player, commands) = playback();
        player.state.playing = true;
        player.toggle();
        let pause = commands.try_recv().unwrap();
        player.apply(PlaybackEvent::State(player.state.clone()));
        assert!(!player.playing());
        player.apply(PlaybackEvent::CommandFailed {
            id: pause.id,
            message: "offline".into(),
        });
        assert!(player.playing());
        assert!(!player.busy);
        assert!(commands.is_empty());
    }

    fn track(ch: char) -> rorotify_core::Track {
        rorotify_core::Track {
            uri: format!("spotify:track:{}", ch.to_string().repeat(22)),
            title: format!("Track {ch}"),
            duration_ms: 180_000,
            ..Default::default()
        }
    }

    fn external_device(active: bool) -> rorotify_core::Device {
        rorotify_core::Device {
            id: "speaker-1".into(),
            name: "Living Room Speaker".into(),
            active,
            restricted: false,
        }
    }

    #[test]
    fn soloist_updates_allow_remote_playback_and_protect_local_tracks() {
        let (mut player, _commands) = playback();
        player.state.device = Some(external_device(true));
        player.state.playing = true;
        assert!(!player.soloist_install_blocked());
        player.soloist_active = true;
        assert!(player.soloist_install_blocked());
        player.state.playing = false;
        player.active_session_id = Some(42);
        assert!(player.soloist_install_blocked());
        player.active_session_id = None;
        assert!(!player.soloist_install_blocked());
    }

    #[test]
    fn transfer_to_external_sends_current_and_queue_by_default_and_preserves_position() {
        let (mut player, commands) = playback();
        let first = track('a');
        let second = track('b');
        let third = track('c');
        player
            .queue
            .append(vec![first.clone(), second.clone(), third.clone()])
            .unwrap();
        player.queue.start();
        player.active_session_id = Some(42);
        player.state.track = Some(first.clone());
        player.state.position_ms = 24_500;
        player.state.playing = false;
        player.devices = vec![external_device(false)];

        player.send(PlaybackCommand::Transfer("speaker-1".into()));

        let request = commands.try_recv().unwrap();
        assert!(player.active_session_id.is_none());
        assert!(matches!(
            request.command,
            PlaybackCommand::PlayExternal {
                ref device_id,
                ref uris,
                position_ms: 24_500,
            } if device_id == "speaker-1"
                && uris == &vec![first.uri, second.uri, third.uri]
        ));

        player.apply(PlaybackEvent::CommandFinished(request.id));
        assert_eq!(
            player
                .state
                .device
                .as_ref()
                .map(|d| (d.id.as_str(), d.active)),
            Some(("speaker-1", true))
        );
    }

    #[test]
    fn transfer_to_external_sends_only_current_track_when_queue_option_is_disabled() {
        let (mut player, commands) = playback();
        player.set_external_device_queue(false);
        let first = track('a');
        let second = track('b');
        player
            .queue
            .append(vec![first.clone(), second.clone()])
            .unwrap();
        player.queue.start();
        player.state.track = Some(first.clone());
        player.state.position_ms = 12_000;

        player.send(PlaybackCommand::Transfer("speaker-1".into()));

        let request = commands.try_recv().unwrap();
        assert!(matches!(
            request.command,
            PlaybackCommand::PlayExternal {
                ref device_id,
                ref uris,
                position_ms: 12_000,
            } if device_id == "speaker-1" && uris == &vec![first.uri]
        ));
    }

    #[test]
    fn transfer_to_external_without_track_or_queue_falls_back_to_plain_transfer() {
        let (mut player, commands) = playback();
        player.send(PlaybackCommand::Transfer("speaker-1".into()));

        let request = commands.try_recv().unwrap();
        assert!(matches!(
            request.command,
            PlaybackCommand::Transfer(ref id) if id == "speaker-1"
        ));
    }

    #[test]
    fn external_device_playback_routes_queue_transitions_and_resumes_in_place() {
        let (mut player, commands) = playback();
        let first = track('a');
        let second = track('b');
        player.state.device = Some(external_device(true));
        player
            .queue
            .append(vec![first.clone(), second.clone()])
            .unwrap();

        player.send(PlaybackCommand::Play);
        let start = commands.try_recv().unwrap();
        assert!(player.active_session_id.is_none());
        assert!(matches!(
            start.command,
            PlaybackCommand::PlayExternal {
                ref device_id,
                ref uris,
                position_ms: 0,
            } if device_id == "speaker-1" && uris == &vec![first.uri.clone(), second.uri.clone()]
        ));
        player.apply(PlaybackEvent::CommandFinished(start.id));

        player.state.track = Some(first.clone());
        player.state.playing = false;
        player.send(PlaybackCommand::Play);
        let resume = commands.try_recv().unwrap();
        assert!(matches!(resume.command, PlaybackCommand::Play));
        player.apply(PlaybackEvent::CommandFinished(resume.id));

        player.set_external_device_queue(false);
        player.send(PlaybackCommand::Next);
        let next = commands.try_recv().unwrap();
        assert!(matches!(
            next.command,
            PlaybackCommand::PlayExternal {
                ref device_id,
                ref uris,
                position_ms: 0,
            } if device_id == "speaker-1" && uris == &vec![second.uri]
        ));
    }

    #[test]
    fn external_state_advances_queue_cursor_when_next_queued_track_starts() {
        let (mut player, _) = playback();
        let first = track('a');
        let second = track('b');
        player
            .queue
            .append(vec![first.clone(), second.clone()])
            .unwrap();
        player.queue.start();

        let state = rorotify_core::PlaybackState {
            track: Some(second.clone()),
            playing: true,
            device: Some(external_device(true)),
            ..Default::default()
        };
        let changes = player.apply(PlaybackEvent::State(state));
        assert!(changes.queue);
        assert_eq!(
            player.queue.current().map(|entry| entry.track.uri.as_str()),
            Some(second.uri.as_str())
        );
    }

    #[test]
    fn refreshing_devices_does_not_block_selecting_a_device() {
        let (mut player, commands) = playback();
        player.refresh_devices();
        assert!(player.devices_loading());
        assert!(!player.busy);
        let refresh = commands.try_recv().unwrap();
        assert!(matches!(refresh.command, PlaybackCommand::Refresh));

        player.send(PlaybackCommand::Transfer("speaker-1".into()));
        let transfer = commands.try_recv().unwrap();
        assert!(matches!(
            transfer.command,
            PlaybackCommand::Transfer(ref id) if id == "speaker-1"
        ));

        player.apply(PlaybackEvent::Devices(vec![external_device(false)]));
        assert!(!player.devices_loading());
        assert_eq!(player.devices().len(), 1);
    }

    #[test]
    fn transfer_back_to_local_moves_playing_track_and_position_to_soloist() {
        let (mut player, commands) = playback();
        let current = track('a');
        player.state.device = Some(external_device(true));
        player.state.track = Some(current.clone());
        player.state.position_ms = 33_000;
        player.state.observed_at = std::time::Instant::now();
        player.state.playing = true;

        player.send(PlaybackCommand::Transfer("@soloist".into()));

        let request = commands.try_recv().unwrap();
        assert_eq!(player.active_session_id, Some(request.id));
        assert!(matches!(
            request.command,
            PlaybackCommand::TransferLocal {
                track: Some(ref item),
                position_ms,
            } if item.uri == current.uri && (33_000..34_000).contains(&position_ms)
        ));

        player.apply(PlaybackEvent::CommandFinished(request.id));
        assert_eq!(
            player
                .state
                .device
                .as_ref()
                .map(|d| (d.id.as_str(), d.active)),
            Some(("@soloist", true))
        );
        assert!(player.external_device_id().is_none());
    }

    #[test]
    fn transfer_back_to_local_while_paused_activates_local_without_autoplaying() {
        let (mut player, commands) = playback();
        let current = track('a');
        player.state.device = Some(external_device(true));
        player.state.track = Some(current);
        player.state.playing = false;

        player.send(PlaybackCommand::Transfer("@soloist".into()));

        let request = commands.try_recv().unwrap();
        assert!(player.active_session_id.is_none());
        assert!(matches!(
            request.command,
            PlaybackCommand::TransferLocal {
                track: None,
                position_ms: 0,
            }
        ));

        player.apply(PlaybackEvent::CommandFinished(request.id));
        assert_eq!(
            player
                .state
                .device
                .as_ref()
                .map(|d| (d.id.as_str(), d.active)),
            Some(("@soloist", true))
        );
        assert!(!player.state.playing);
    }
}
