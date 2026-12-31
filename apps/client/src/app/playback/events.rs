use super::Playback;
use crate::integration::playback::PlaybackEvent;
use rust_i18n::t;

#[derive(Default)]
pub(super) struct PlaybackChanges {
    pub(super) queue: bool,
    pub(super) artwork: bool,
    pub(super) local_volume: Option<u8>,
}

impl Playback {
    pub(super) fn apply(&mut self, event: PlaybackEvent) -> PlaybackChanges {
        let mut changes = PlaybackChanges::default();
        let was_busy = self.busy;
        match event {
            PlaybackEvent::ApiStatus { operation, error } => {
                if operation == crate::integration::playback::ApiOperation::Devices
                    && error.is_some()
                {
                    self.devices_loading = false;
                }
                if let Some(error) = error {
                    self.api_errors.insert(operation, error);
                } else {
                    self.api_errors.remove(&operation);
                }
            }
            PlaybackEvent::State(state) => {
                if state.volume.is_none()
                    || state.device.as_ref().map(|device| &device.id)
                        != self.state.device.as_ref().map(|device| &device.id)
                {
                    self.reset_volume_requests();
                }
                self.volume_control.observe(state.volume);
                let is_local = self.active_session_id.is_some()
                    || state
                        .device
                        .as_ref()
                        .is_some_and(|device| device.id == "@soloist");
                if is_local
                    && !self.volume_control.in_flight()
                    && !self.volume_control.has_pending()
                    && let Some(volume) = state.volume
                    && self.state.volume != Some(volume)
                {
                    changes.local_volume = Some(volume);
                }
                if self.gam.is_none()
                    && let Some(track) = state.track.as_ref()
                {
                    if self.active_session_id.is_some() {
                        changes.queue = self.queue.update_current(track);
                    } else if state
                        .device
                        .as_ref()
                        .is_some_and(|device| device.active && device.id != "@soloist")
                    {
                        if self
                            .queue
                            .current()
                            .is_some_and(|current| current.track.uri == track.uri)
                        {
                            changes.queue = self.queue.update_current(track);
                        } else if self.external_device_queue
                            && self
                                .queue
                                .upcoming()
                                .next()
                                .is_some_and(|next| next.track.uri == track.uri)
                        {
                            let previous = self.queue.current().map(|entry| entry.id);
                            self.queue.advance(true);
                            if self.queue.current().map(|entry| entry.id) != previous {
                                self.queue_history.clear();
                            }
                            self.queue.update_current(track);
                            changes.queue = true;
                        }
                    }
                    if changes.queue && !self.busy {
                        self.queue_store.save(&self.queue);
                    }
                }
                changes.artwork = self.artwork_url()
                    != state.track.as_ref().and_then(|t| t.artwork_url.as_deref());
                self.state = state;
            }
            PlaybackEvent::User { id, name, avatar } => {
                self.user_id = (!id.is_empty()).then_some(id);
                self.user_name = Some(name);
                self.user_avatar = avatar;
            }
            PlaybackEvent::Devices(devices) => {
                self.devices = devices;
                self.devices_loading = false;
            }
            PlaybackEvent::Soloist {
                paired,
                active,
                pairing_required,
            } => {
                if paired
                    && self.soloist_pairing_required
                    && self.error.as_deref()
                        == Some(t!("playback.status.select_device_hint").as_ref())
                {
                    self.error = None;
                }
                self.soloist_pairing_required = pairing_required;
                self.soloist_paired = paired;
                self.soloist_active = active;
                self.status = if paired {
                    t!("playback.status.soloist_connected").into_owned()
                } else {
                    t!("playback.status.select_device_hint").into_owned()
                };
            }
            PlaybackEvent::Status(status) => self.status = status,
            PlaybackEvent::Error(error) => self.error = Some(error),
            PlaybackEvent::CommandFinished(id) => {
                if self.pending_id == Some(id) {
                    self.pending_id = None;
                    self.busy = false;
                    if let Some(volume) = self.finish_volume(true)
                        && self.is_local_device()
                    {
                        changes.local_volume = Some(volume);
                    }
                    self.error = None;
                    if let Some(intent) = self.intent.take()
                        && self.deferred_end.is_none()
                    {
                        if let Some(playing) = intent.sent {
                            self.state.position_ms = self.state.position();
                            self.state.observed_at = std::time::Instant::now();
                            self.state.playing = playing;
                        }
                        if intent.desired != self.state.playing {
                            let previous = self.active_session_id;
                            self.toggle();
                            changes.queue |= previous != self.active_session_id;
                        }
                    }
                    if let Some((request, device)) = self.pending_device.take() {
                        if request == id {
                            for item in &mut self.devices {
                                item.active = item.id == device.id;
                            }
                            self.state.device = Some(device);
                        } else {
                            self.pending_device = Some((request, device));
                        }
                    }
                    if let Some((request, queue)) = &self.transition_backup
                        && *request == id
                    {
                        if queue.current().map(|entry| entry.id)
                            != self.queue.current().map(|entry| entry.id)
                        {
                            self.queue_history.clear();
                        }
                        self.transition_backup = None;
                        self.queue_store.save(&self.queue);
                    }
                }
            }
            PlaybackEvent::CommandFailed { id, message } => {
                if self.pending_id == Some(id) {
                    if !self.volume_control.in_flight() {
                        self.gam_failed();
                    }
                    let _ = self.finish_volume(false);
                    self.pending_id = None;
                    self.busy = false;
                    self.intent = None;
                    if self
                        .pending_device
                        .as_ref()
                        .is_some_and(|(request, _)| *request == id)
                    {
                        self.pending_device = None;
                    }
                    if self.active_session_id == Some(id) {
                        self.active_session_id = None;
                        self.state.playing = false;
                    }
                    if let Some((request, backup)) = self.transition_backup.take()
                        && request == id
                    {
                        self.queue = backup;
                        changes.queue = true;
                        self.active_session_id = None;
                        self.state.playing = false;
                    }
                }
                self.error = Some(message);
            }
            PlaybackEvent::TrackEnded {
                instance,
                completed,
            } => {
                if self.active_session_id == Some(instance) {
                    self.deferred_end = Some((instance, completed));
                }
            }
        }
        if !self.busy
            && let Some((instance, completed)) = self.deferred_end.take()
            && self.active_session_id == Some(instance)
        {
            self.active_session_id = None;
            if completed {
                if self.gam.is_some() {
                    self.gam_ended();
                    if self.gam.as_ref().is_some_and(|gam| gam.host)
                        && let Some(entry) = self.queue.current()
                    {
                        let _ =
                            self.request_gam(rorotify_gam::state::Action::Ended { id: entry.id });
                    }
                } else {
                    self.transition(|queue| queue.advance(true));
                    changes.queue = true;
                }
            } else {
                self.error = Some(t!("playback.error.interrupted").into_owned());
            }
        }
        if was_busy && !self.busy {
            self.flush_volume();
        }
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::playback::shared::tests::playback;

    #[test]
    fn pairing_clears_only_the_device_selection_prompt() {
        let (mut player, _commands) = playback();
        let auth = |paired: bool| PlaybackEvent::Soloist {
            paired,
            active: false,
            pairing_required: !paired,
        };
        player.apply(auth(false));
        assert!(player.soloist_pairing_required);
        player.error = Some(t!("playback.status.select_device_hint").into_owned());
        player.apply(auth(true));
        assert!(!player.soloist_pairing_required);
        assert!(player.error.is_none());
        player.apply(auth(false));
        player.error = Some("unrelated".into());
        player.apply(auth(true));
        assert_eq!(player.error.as_deref(), Some("unrelated"));
    }

    #[test]
    fn local_volume_changes_report_persistence_while_external_devices_do_not() {
        let (mut player, commands) = playback();
        let local_device = rorotify_core::Device {
            id: "@soloist".into(),
            name: "Rorotify".into(),
            active: true,
            restricted: false,
        };
        let external_device = rorotify_core::Device {
            id: "speaker-1".into(),
            name: "Speaker".into(),
            active: true,
            restricted: false,
        };

        let changes = player.apply(PlaybackEvent::State(rorotify_core::PlaybackState {
            device: Some(local_device.clone()),
            volume: Some(64),
            ..Default::default()
        }));
        assert_eq!(changes.local_volume, Some(64));

        player.send(crate::integration::playback::PlaybackCommand::Volume(72));
        let request = commands.try_recv().unwrap();
        let changes = player.apply(PlaybackEvent::CommandFinished(request.id));
        assert_eq!(changes.local_volume, Some(72));

        player.set_volume(35);
        let reload_request = commands.try_recv().unwrap();
        assert!(matches!(
            reload_request.command,
            crate::integration::playback::PlaybackCommand::Volume(35)
        ));
        player.apply(PlaybackEvent::CommandFinished(reload_request.id));

        let changes = player.apply(PlaybackEvent::State(rorotify_core::PlaybackState {
            device: Some(external_device),
            volume: Some(85),
            ..Default::default()
        }));
        assert_eq!(changes.local_volume, None);

        player.send(crate::integration::playback::PlaybackCommand::Volume(90));
        let external_request = commands.try_recv().unwrap();
        let changes = player.apply(PlaybackEvent::CommandFinished(external_request.id));
        assert_eq!(changes.local_volume, None);

        player.set_volume(40);
        assert!(commands.try_recv().is_err());
    }
}
