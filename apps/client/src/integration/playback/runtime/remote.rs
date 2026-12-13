use super::{PlaybackRuntime, local::local_device};
use crate::integration::playback::{ApiOperation, PlaybackEvent};
use std::time::{Duration, Instant};

impl PlaybackRuntime<'_> {
    pub(super) fn poll(&mut self) {
        let active = self
            .local
            .as_ref()
            .is_some_and(|local| local.paired && (local.active || local.single_track()));
        if self.remote_polling
            && !self.single_track_mode
            && !active
            && Instant::now() >= self.poll_at
        {
            self.poll_playback();
        }
        if self.devices_requested && Instant::now() >= self.devices_at {
            self.poll_devices(active);
        }
    }

    fn poll_playback(&mut self) {
        match self.api.state() {
            Ok(state) => {
                self.emit(PlaybackEvent::ApiStatus {
                    operation: ApiOperation::Playback,
                    error: None,
                });
                self.state = state;
                self.emit(PlaybackEvent::State(self.state.clone()));
            }
            Err(error) => self.emit(PlaybackEvent::ApiStatus {
                operation: ApiOperation::Playback,
                error: Some(error.to_string()),
            }),
        }
        self.poll_at = self
            .api
            .retry_deadline("me/player")
            .unwrap_or_else(|| Instant::now() + Duration::from_secs(5));
    }

    fn poll_devices(&mut self, active: bool) {
        match self.api.devices() {
            Ok(mut devices) => {
                self.emit(PlaybackEvent::ApiStatus {
                    operation: ApiOperation::Devices,
                    error: None,
                });
                devices.retain(|device| !device.name.eq_ignore_ascii_case("rorotify"));
                let local_active = active
                    || self
                        .state
                        .device
                        .as_ref()
                        .is_some_and(|device| device.id == "@soloist");
                if local_active {
                    for device in &mut devices {
                        device.active = false;
                    }
                }
                if self.api.credentials.soloist_key.is_some() {
                    devices.insert(0, local_device(local_active, false));
                }
                self.emit(PlaybackEvent::Devices(devices));
            }
            Err(error) => self.emit(PlaybackEvent::ApiStatus {
                operation: ApiOperation::Devices,
                error: Some(error.to_string()),
            }),
        }
        self.devices_at = Instant::now() + Duration::from_secs(20);
        self.devices_requested = false;
    }
}
