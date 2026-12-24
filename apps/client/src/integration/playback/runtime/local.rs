use super::{InitialVolume, PlaybackRuntime, TrackExit, TrackSession};
use crate::integration::{
    playback::{PlaybackCommand, PlaybackEvent},
    soloist::{Soloist, update_local_state},
};
use anyhow::{Context, Result, ensure};
use rorotify_core::{Device, PlaybackState, Track};
use rust_i18n::t;
use std::{
    thread,
    time::{Duration, Instant},
};

impl PlaybackRuntime<'_> {
    pub(super) fn reconnect(&mut self) {
        if self.single_track_mode || self.local.is_some() || Instant::now() < self.reconnect_at {
            return;
        }
        self.reconnect_at = Instant::now() + Duration::from_secs(15);
        if let Some(key) = &self.api.credentials.soloist_key {
            match Soloist::start(key, self.audio_quality(), self.local_volume()) {
                Ok(local) => self.local = Some(local),
                Err(error) => self.emit(PlaybackEvent::Status(error.to_string())),
            }
        }
    }

    pub(super) fn require_local_session(&mut self) -> Result<()> {
        let key = self
            .api
            .credentials
            .soloist_key
            .as_deref()
            .with_context(|| t!("integration.runtime.api_key_required"))?;
        if self.local.is_none() && !self.paired {
            self.single_track_mode = false;
            self.local = Some(Soloist::start(
                key,
                self.audio_quality(),
                self.local_volume(),
            )?);
        }
        if let Some(local) = &self.local {
            ensure!(
                local.owned(),
                "{}",
                t!("integration.runtime.other_process_connected")
            );
            ensure!(local.paired, "{}", t!("playback.status.select_device_hint"));
        }
        Ok(())
    }

    pub(super) fn start_track(&mut self, session_id: u64, track: &Track) -> Result<()> {
        ensure!(
            track.uri.starts_with("spotify:track:") || track.uri.starts_with("spotify:episode:"),
            "{}",
            t!("integration.runtime.playable_only")
        );
        let key = self
            .api
            .credentials
            .soloist_key
            .as_ref()
            .with_context(|| t!("integration.runtime.api_key_required"))?;
        let volume = self.local_volume();
        self.session = None;
        self.initial_volume = None;
        self.local.take();
        self.emit_soloist(false);
        self.local = Some(
            match Soloist::start_track(key, &track.uri, self.audio_quality(), volume) {
                Ok(local) => local,
                Err(error) => {
                    self.single_track_mode = false;
                    self.paired = false;
                    self.reconnect_at = Instant::now();
                    self.emit_soloist(false);
                    return Err(error);
                }
            },
        );
        self.single_track_mode = true;
        self.remote_polling = false;
        self.paired = true;
        self.initial_volume = Some(InitialVolume::Pending(volume));
        self.session = Some(TrackSession {
            instance: session_id,
            track: track.clone(),
            last: None,
            paused: false,
        });
        self.state = PlaybackState {
            track: Some(track.clone()),
            device: Some(local_device(true, false)),
            volume: Some(volume),
            ..Default::default()
        };
        self.emit(PlaybackEvent::State(self.state.clone()));

        Ok(())
    }

    pub(super) fn command_while_suspended(&mut self, command: &PlaybackCommand) -> Result<()> {
        match command {
            PlaybackCommand::Play => {
                let key = self
                    .api
                    .credentials
                    .soloist_key
                    .as_deref()
                    .with_context(|| t!("integration.runtime.api_key_required"))?;
                let volume = self.local_volume();
                let quality = self.audio_quality();
                let session = self
                    .session
                    .as_mut()
                    .with_context(|| t!("integration.runtime.no_local_track"))?;
                self.local = Some(Soloist::resume_track(
                    key,
                    &session.track.uri,
                    quality,
                    volume,
                    self.state.position_ms,
                )?);
                session.paused = false;
                self.initial_volume = Some(InitialVolume::Pending(volume));
                self.state.playing = true;
                self.state.observed_at = Instant::now();
                session.observe(&self.state);
                self.emit_soloist(true);
            }
            PlaybackCommand::Seek(position) => {
                self.state.position_ms = self
                    .state
                    .track
                    .as_ref()
                    .map_or(*position, |track| (*position).min(track.duration_ms));
            }
            PlaybackCommand::Volume(volume) => {
                self.set_local_volume(*volume);
                self.state.volume = Some(self.local_volume());
            }
            PlaybackCommand::Pause => return Ok(()),
            _ => anyhow::bail!("{}", t!("integration.runtime.no_local_track")),
        }
        self.emit(PlaybackEvent::State(self.state.clone()));
        Ok(())
    }

    pub(super) fn stop_track(&mut self) {
        if self.local.as_ref().is_some_and(Soloist::single_track) {
            self.local.take();
        }
        self.session = None;
        self.initial_volume = None;
        self.state.track = None;
        self.state.position_ms = 0;
        self.state.observed_at = Instant::now();
        self.state.playing = false;
        self.state.device = Some(local_device(false, false));
        self.emit(PlaybackEvent::State(self.state.clone()));
        self.emit_soloist(false);
    }

    pub(super) fn connect_local_device(&mut self) -> Result<()> {
        let key = self
            .api
            .credentials
            .soloist_key
            .as_ref()
            .with_context(|| t!("integration.runtime.api_key_required"))?;
        self.local = Some(Soloist::start(
            key,
            self.audio_quality(),
            self.local_volume(),
        )?);
        self.initial_volume = None;
        self.single_track_mode = false;
        self.remote_polling = false;

        Ok(())
    }

    pub(super) fn read_local(&mut self) {
        let Some(local) = &mut self.local else {
            thread::park_timeout(Duration::from_millis(120));
            return;
        };
        match local.read() {
            Ok(Some(value)) => {
                let kind = value["type"].as_str().unwrap_or("");
                if matches!(kind, "auth_state" | "device_changed") {
                    if let Some(paired) = value["logged_in"].as_bool() {
                        local.paired = paired;
                        self.paired = paired;
                    }
                    if let Some(active) = value["is_active"].as_bool() {
                        let was_active = local.active;
                        local.active = active;
                        if active {
                            self.remote_polling = false;
                        } else if was_active && !local.single_track() {
                            self.remote_polling = true;
                        }
                    }
                    let paired = local.paired;
                    let active = local.active || local.single_track();
                    if paired {
                        let _ = local.command(&PlaybackCommand::Refresh);
                    }
                    self.emit_soloist(active);
                    self.devices_at = Instant::now();
                    self.poll_at = Instant::now();
                }
                if kind == "command_result"
                    && value["command"] == "set_volume"
                    && matches!(self.initial_volume, Some(InitialVolume::Reapplying(_)))
                {
                    self.initial_volume = None;
                }
                if kind == "error" {
                    if matches!(self.initial_volume, Some(InitialVolume::Reapplying(_))) {
                        self.initial_volume = None;
                    }
                    self.emit(PlaybackEvent::Error(
                        t!("integration.runtime.playback_rejected").into_owned(),
                    ));
                }
                let active = self
                    .local
                    .as_ref()
                    .is_some_and(|local| local.paired && (local.active || local.single_track()));
                if active && update_local_state(&mut self.state, &value) {
                    if self.single_track_mode {
                        self.state.device = Some(local_device(true, false));
                    }
                    if matches!(kind, "playback_state" | "volume_changed") {
                        self.reconcile_local_volume();
                    }
                    if let Some(session) = &mut self.session {
                        session.observe(&self.state);
                    }
                    self.emit(PlaybackEvent::State(self.state.clone()));
                }
            }
            Ok(None) => {}
            Err(error) => {
                self.initial_volume = None;
                if let Some(session) = self.session.take() {
                    let status = local.wait_for_exit().ok().flatten();
                    let exit = match status {
                        Some(_) if session.paused && local.playback_timed_out() => {
                            TrackExit::Timeout
                        }
                        Some(status) if status.success() => TrackExit::Success,
                        _ => TrackExit::Failure,
                    };
                    self.local.take();
                    self.finish_track(session, exit);
                } else {
                    self.local.take();
                    self.emit(PlaybackEvent::Status(error.to_string()));
                }
                self.emit_soloist(false);
            }
        }
    }

    pub(super) fn finish_track(&mut self, mut session: TrackSession, exit: TrackExit) {
        let suspended = session.paused
            && exit == TrackExit::Timeout
            && session.last.as_ref().is_some_and(|state| !state.playing);
        let completed = session.completed(exit == TrackExit::Success);
        self.state = session.last.take().unwrap_or_else(|| PlaybackState {
            track: Some(session.track.clone()),
            ..Default::default()
        });
        self.state.position_ms = self.state.position();
        self.state.observed_at = Instant::now();
        self.state.playing = false;
        self.state.volume = Some(self.local_volume());
        self.state.device = Some(local_device(suspended, false));
        self.emit(PlaybackEvent::State(self.state.clone()));
        if suspended {
            self.session = Some(session);
        } else {
            self.emit(PlaybackEvent::TrackEnded {
                instance: session.instance,
                completed,
            });
        }
    }

    pub(super) fn reconcile_local_volume(&mut self) {
        match self.initial_volume {
            Some(InitialVolume::Pending(expected)) => {
                if self.state.volume == Some(expected) {
                    self.initial_volume = None;
                } else {
                    self.state.volume = Some(expected);
                    let reapplied = self.local.as_mut().is_some_and(|local| {
                        local
                            .send("set_volume", serde_json::json!({ "volume": expected }))
                            .is_ok()
                    });
                    self.initial_volume = reapplied.then_some(InitialVolume::Reapplying(expected));
                }
            }
            Some(InitialVolume::Reapplying(expected)) => {
                if self.state.volume == Some(expected) {
                    self.initial_volume = None;
                } else {
                    self.state.volume = Some(expected);
                }
            }
            None => {
                if let Some(volume) = self.state.volume {
                    self.set_local_volume(volume);
                }
            }
        }
    }
}

pub(super) fn local_device(active: bool, restricted: bool) -> Device {
    Device {
        id: "@soloist".into(),
        name: t!("integration.local_device_name").into_owned(),
        active,
        restricted,
    }
}
