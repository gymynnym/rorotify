use super::{Playback, queue::QueueStore};
use crate::{
    app::Client,
    integration::playback::{PlaybackConnection, PlaybackEvent},
};
use gpui::Context;
use rorotify_core::Track;
use rust_i18n::t;
use std::time::Duration;

const MAX_EXTERNAL_URIS: usize = 100;

impl Playback {
    pub(crate) fn user_id(&self) -> Option<&str> {
        self.user_id.as_deref()
    }

    pub(crate) fn user_name(&self) -> String {
        self.user_name
            .clone()
            .unwrap_or_else(|| t!("playback.status.waiting_spotify").into_owned())
    }

    pub(crate) fn duration(&self) -> u64 {
        self.state
            .track
            .as_ref()
            .map(|track| track.duration_ms)
            .unwrap_or(0)
    }

    pub(crate) fn shutdown(&mut self) {
        self.queue_store.writer.take();
        self.gam.take();
        self.connection.shutdown();
    }

    pub(crate) fn new(settings: &crate::config::Playback, cx: &mut Context<Client>) -> Self {
        let (connection, mut events) =
            PlaybackConnection::start(settings.audio_quality, settings.volume);
        let (queue, queue_store) = QueueStore::load(cx);
        let task = cx.spawn(async move |client, cx| {
            while let Ok(event) = events.recv().await {
                if client
                    .update(cx, |client, cx| {
                        let user_updated = matches!(&event, PlaybackEvent::User { .. });
                        let refresh_settings = matches!(
                            &event,
                            PlaybackEvent::Devices(_)
                                | PlaybackEvent::Soloist { .. }
                                | PlaybackEvent::State(_)
                                | PlaybackEvent::ApiStatus {
                                    operation: crate::integration::playback::ApiOperation::Devices,
                                    ..
                                }
                        ) && client.overlay == crate::app::Overlay::Settings;
                        let needs_full_refresh =
                            !client.playback.authenticated() || user_updated || refresh_settings;
                        let changes = client.playback.apply(event);
                        if let Some(volume) = changes.local_volume {
                            client.sync_playback_volume(volume, cx);
                        }
                        if user_updated
                            && let Some(url) = client
                                .playback
                                .user_avatar()
                                .filter(|url| !url.trim().is_empty())
                                .map(str::to_owned)
                        {
                            client.ensure_avatar(url, cx);
                        }
                        client.playback.gam_clock();
                        if changes.artwork {
                            client.request_queue_artwork(cx);
                        }
                        if needs_full_refresh {
                            cx.notify();
                        } else {
                            client.notify_playback(cx);
                            if changes.queue {
                                client.notify_queue(cx);
                            }
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        let clock = cx.spawn(async move |client, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                if client
                    .update(cx, |client, cx| {
                        client.playback.gam_clock();
                        if client.playback.state.playing {
                            client.notify_playback(cx);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            state: Default::default(),
            queue,
            queue_store,
            external_device_queue: settings.external_device_queue,
            error: None,
            api_errors: Default::default(),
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
            status: t!("playback.status.connecting_spotify").into_owned(),
            busy: false,
            queue_visible: 0..24,
            queue_history: Default::default(),
            user_id: None,
            user_name: None,
            user_avatar: None,
            gam: None,
            volume_control: super::volume::VolumeControl::new(settings.volume),
            queue_scroll: Default::default(),
            queue_rows: Default::default(),
            connection,
            _events: task,
            _clock: clock,
        }
    }

    pub(crate) fn status(&self) -> String {
        self.error_message().cloned().unwrap_or_else(|| {
            if self.active_session_id.is_some() {
                t!("playback.status.playing_queue").into_owned()
            } else if self.soloist_active && self.soloist_paired {
                t!("playback.status.soloist_connected").into_owned()
            } else if self
                .state
                .device
                .as_ref()
                .is_some_and(|device| device.id == "@soloist")
            {
                t!("playback.status.queue_stopped").into_owned()
            } else if self
                .state
                .device
                .as_ref()
                .is_some_and(|device| device.active)
            {
                t!("playback.status.spotify_connected").into_owned()
            } else {
                self.status.clone()
            }
        })
    }
    pub(in crate::app) fn error_message(&self) -> Option<&String> {
        self.error
            .as_ref()
            .or(self.queue_store.error.as_ref())
            .or_else(|| self.api_errors.values().next())
    }

    pub(in crate::app) fn set_audio_quality(&self, quality: crate::config::AudioQuality) {
        self.connection.set_audio_quality(quality);
    }

    pub(in crate::app) fn set_volume(&mut self, volume: u8) {
        let volume = volume.min(100);
        self.connection.set_volume(volume);
        self.volume_control.observe(Some(volume));
        if self.is_local_device() && self.state.volume.is_some() {
            self.send(crate::integration::playback::PlaybackCommand::Volume(
                volume,
            ));
        }
    }

    pub(super) fn is_local_device(&self) -> bool {
        self.active_session_id.is_some()
            || self
                .state
                .device
                .as_ref()
                .is_some_and(|device| device.id == "@soloist")
    }

    pub(in crate::app) fn dismissable_error(&self) -> bool {
        self.error.is_some()
    }

    pub(in crate::app) fn dismiss_error(&mut self) {
        self.error = None;
    }

    pub(in crate::app) fn set_external_device_queue(&mut self, enabled: bool) {
        self.external_device_queue = enabled;
    }

    pub(in crate::app) fn devices(&self) -> &[rorotify_core::Device] {
        &self.devices
    }

    pub(in crate::app) fn devices_loading(&self) -> bool {
        self.devices_loading
    }

    pub(in crate::app) fn devices_error(&self) -> Option<&str> {
        self.api_errors
            .get(&crate::integration::playback::ApiOperation::Devices)
            .map(String::as_str)
    }

    pub(in crate::app) fn active_device(&self) -> Option<&rorotify_core::Device> {
        self.state.device.as_ref()
    }

    pub(in crate::app) fn local_session_active(&self) -> bool {
        self.active_session_id.is_some()
    }

    pub(super) fn external_device_id(&self) -> Option<String> {
        self.state
            .device
            .as_ref()
            .filter(|device| device.active && device.id != "@soloist" && !device.restricted)
            .map(|device| device.id.clone())
    }

    pub(super) fn external_playback_uris(&self, current: Option<&Track>) -> Vec<String> {
        let mut uris = Vec::new();
        let head = current
            .or(self.state.track.as_ref())
            .or_else(|| self.queue.current().map(|entry| &entry.track));
        if let Some(track) = head.filter(|track| is_playable_uri(&track.uri)) {
            uris.push(track.uri.clone());
        }
        if !self.external_device_queue {
            if uris.is_empty()
                && let Some(first) = self
                    .queue
                    .visible_ids()
                    .first()
                    .and_then(|id| self.queue.entry(*id))
                    .filter(|entry| is_playable_uri(&entry.track.uri))
            {
                uris.push(first.track.uri.clone());
            }
            return uris;
        }
        let has_current = current.is_some() || self.queue.current().is_some();
        let extra = if has_current {
            self.queue.pending_ids()
        } else {
            self.queue.visible_ids()
        };
        for (index, id) in extra.iter().enumerate() {
            if uris.len() >= MAX_EXTERNAL_URIS {
                break;
            }
            if let Some(entry) = self.queue.entry(*id)
                && is_playable_uri(&entry.track.uri)
            {
                if index == 0
                    && !has_current
                    && uris.first().is_some_and(|uri| uri == &entry.track.uri)
                {
                    continue;
                }
                uris.push(entry.track.uri.clone());
            }
        }
        uris
    }

    pub(crate) fn can_control(&self) -> bool {
        if let Some(gam) = &self.gam {
            return gam.ready;
        }
        self.active_session_id.is_some() && self.soloist_paired
            || self.soloist_paired && self.soloist_active
            || self.state.device.as_ref().is_some_and(|device| {
                device.active && device.id != "@soloist" && !device.restricted
            })
    }
}

pub(super) fn is_playable_uri(uri: &str) -> bool {
    uri.starts_with("spotify:track:") || uri.starts_with("spotify:episode:")
}
