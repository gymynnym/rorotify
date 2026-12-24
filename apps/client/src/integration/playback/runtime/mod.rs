mod local;
mod remote;
#[cfg(test)]
mod tests;

use super::{PlaybackCommand, PlaybackEvent, PlaybackRequest};
use crate::config::AudioQuality;
use crate::integration::{credentials::Credentials, soloist::Soloist, spotify::Spotify};
use anyhow::{Context, Result, bail};
use async_channel::{Receiver, Sender};
use rorotify_core::{PlaybackState, Track};
use rust_i18n::t;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
enum TrackExit {
    Success,
    Timeout,
    Failure,
}

struct TrackSession {
    instance: u64,
    track: Track,
    last: Option<PlaybackState>,
    paused: bool,
}

impl TrackSession {
    fn observe(&mut self, state: &PlaybackState) {
        if state
            .track
            .as_ref()
            .is_some_and(|track| track.uri == self.track.uri)
        {
            self.last = Some(state.clone());
        }
    }

    fn completed(&self, success: bool) -> bool {
        success
            && self.last.as_ref().is_some_and(|state| {
                let duration = state
                    .track
                    .as_ref()
                    .map(|track| track.duration_ms)
                    .unwrap_or(0);
                duration > 0 && state.position() >= duration.saturating_sub(1500)
            })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum InitialVolume {
    Pending(u8),
    Reapplying(u8),
}

pub(super) fn run(
    commands: Receiver<PlaybackRequest>,
    events: &Sender<PlaybackEvent>,
    quality: Arc<Mutex<AudioQuality>>,
    volume: Arc<Mutex<u8>>,
) -> Result<()> {
    let credentials = Credentials::load()?;
    let mut runtime = PlaybackRuntime {
        quality,
        volume,
        initial_volume: None,
        api: Spotify::new(credentials)?,
        local: None,
        events,
        state: PlaybackState::default(),
        session: None,
        single_track_mode: false,
        remote_polling: false,
        devices_requested: false,
        paired: false,
        poll_at: Instant::now(),
        devices_at: Instant::now(),
        reconnect_at: Instant::now(),
    };
    let (id, name, avatar) = runtime
        .api
        .user_profile()
        .with_context(|| t!("integration.runtime.profile_failed"))?;
    runtime.emit(PlaybackEvent::User { id, name, avatar });
    runtime.emit(PlaybackEvent::Status(
        t!("playback.status.connecting_spotify").into_owned(),
    ));
    while !events.is_closed() {
        runtime.reconnect();
        while let Ok(request) = commands.try_recv() {
            if events.is_closed() {
                return Ok(());
            }
            if let PlaybackCommand::InstallSoloist { staged, result } = request.command {
                let installed = std::sync::Arc::into_inner(staged)
                    .with_context(|| t!("integration.soloist.install_failed"))
                    .and_then(|staged| {
                        runtime.prepare_soloist_update()?;
                        staged.persist()
                    });
                let _ = result.try_send(installed);
                continue;
            }
            match runtime.command(&request) {
                Ok(()) => runtime.emit(PlaybackEvent::CommandFinished(request.id)),
                Err(error) => runtime.emit(PlaybackEvent::CommandFailed {
                    id: request.id,
                    message: error.to_string(),
                }),
            }
        }
        runtime.read_local();
        runtime.poll();
    }
    Ok(())
}

struct PlaybackRuntime<'a> {
    quality: Arc<Mutex<AudioQuality>>,
    volume: Arc<Mutex<u8>>,
    initial_volume: Option<InitialVolume>,
    api: Spotify,
    local: Option<Soloist>,
    events: &'a Sender<PlaybackEvent>,
    state: PlaybackState,
    session: Option<TrackSession>,
    single_track_mode: bool,
    remote_polling: bool,
    devices_requested: bool,
    paired: bool,
    poll_at: Instant,
    devices_at: Instant,
    reconnect_at: Instant,
}

impl PlaybackRuntime<'_> {
    fn audio_quality(&self) -> AudioQuality {
        *self.quality.lock().unwrap()
    }

    fn local_volume(&self) -> u8 {
        (*self.volume.lock().unwrap()).min(100)
    }

    fn set_local_volume(&self, volume: u8) {
        *self.volume.lock().unwrap() = volume.min(100);
    }

    fn emit(&self, event: PlaybackEvent) {
        let _ = self.events.send_blocking(event);
    }

    fn emit_soloist(&self, active: bool) {
        self.emit(PlaybackEvent::Soloist {
            paired: self.paired,
            active,
            pairing_required: self
                .local
                .as_ref()
                .is_some_and(|local| !local.single_track() && !local.paired),
        });
    }

    fn prepare_soloist_update(&mut self) -> Result<()> {
        if self.session.is_some()
            || self
                .local
                .as_ref()
                .is_some_and(|local| local.single_track() || (local.active && self.state.playing))
        {
            bail!("{}", t!("integration.soloist.busy"));
        }
        if self.local.as_ref().is_some_and(|local| !local.owned()) {
            bail!("{}", t!("integration.soloist.external_process"));
        }
        self.local.take();
        self.initial_volume = None;
        self.paired = false;
        self.single_track_mode = false;
        self.reconnect_at = Instant::now();
        if self.api.credentials.soloist_key.is_some() {
            self.emit_soloist(false);
        }
        Ok(())
    }

    fn stop_local_for_external(&mut self) {
        if self.local.as_ref().is_some_and(Soloist::single_track) {
            self.local.take();
            self.reconnect_at = Instant::now() + Duration::from_secs(1);
        }
        if let Some(local) = &mut self.local {
            local.active = false;
        }
        self.session = None;
        self.initial_volume = None;
        self.single_track_mode = false;
        self.emit_soloist(false);
    }

    fn command(&mut self, request: &PlaybackRequest) -> Result<()> {
        match &request.command {
            PlaybackCommand::StartTrack(track) => {
                self.require_local_session()?;
                return self.start_track(request.id, track);
            }
            PlaybackCommand::StopTrack => {
                self.stop_track();
                return Ok(());
            }
            PlaybackCommand::Refresh => {
                if let Some(local) = &mut self.local
                    && (local.single_track() || local.active)
                {
                    let _ = local.command(&PlaybackCommand::Refresh);
                }
                self.devices_at = Instant::now();
                self.devices_requested = true;
                return Ok(());
            }
            PlaybackCommand::PlayExternal { position_ms, .. } => {
                self.stop_local_for_external();
                self.api.command(&request.command)?;
                self.remote_polling = true;
                self.state.position_ms = *position_ms;
                self.state.observed_at = Instant::now();
                self.state.playing = true;
                self.poll_at = Instant::now() + Duration::from_millis(350);
                self.devices_at = Instant::now();
                self.devices_requested = true;
                return Ok(());
            }
            PlaybackCommand::TransferLocal { track, position_ms } => {
                self.require_local_session()?;
                if self.remote_polling {
                    let _ = self.api.command(&PlaybackCommand::Pause);
                }
                self.remote_polling = false;
                if let Some(track) = track {
                    self.start_track(request.id, track)?;
                    if *position_ms > 0
                        && let Some(local) = &mut self.local
                    {
                        let _ = local.command(&PlaybackCommand::Seek(*position_ms));
                        self.state.position_ms = *position_ms;
                        self.state.observed_at = Instant::now();
                        self.emit(PlaybackEvent::State(self.state.clone()));
                    }
                    self.emit_soloist(true);
                } else {
                    if self.local.as_ref().is_some_and(Soloist::single_track) {
                        self.local.take();
                    }
                    self.session = None;
                    self.single_track_mode = false;
                    self.reconnect_at = Instant::now();
                    self.state.position_ms = self.state.position();
                    self.state.observed_at = Instant::now();
                    self.state.playing = false;
                    self.state.volume = Some(self.local_volume());
                    self.state.device = Some(local::local_device(true, false));
                    self.emit(PlaybackEvent::State(self.state.clone()));
                    self.emit_soloist(true);
                }
                self.devices_at = Instant::now();
                self.devices_requested = true;
                return Ok(());
            }
            PlaybackCommand::Transfer(id) if id == "@soloist" && self.local.is_none() => {
                self.connect_local_device()?;
            }
            PlaybackCommand::Transfer(id) if id != "@soloist" => {
                self.stop_local_for_external();
            }
            PlaybackCommand::Next
            | PlaybackCommand::Previous
            | PlaybackCommand::Shuffle(_)
            | PlaybackCommand::Repeat(_) => {
                bail!("{}", t!("integration.runtime.managed_by_rorotify"))
            }
            _ => {}
        }
        let local_target = self
            .local
            .as_ref()
            .is_some_and(|local| local.single_track() || local.active)
            && !matches!(&request.command, PlaybackCommand::Transfer(id) if id != "@soloist");
        if local_target
            || matches!(&request.command, PlaybackCommand::Transfer(id) if id == "@soloist")
        {
            self.local
                .as_mut()
                .with_context(|| t!("integration.runtime.soloist_not_connected"))?
                .command(&request.command)?;
            if matches!(&request.command, PlaybackCommand::Transfer(id) if id == "@soloist") {
                self.remote_polling = false;
            }
        } else if self.single_track_mode
            && matches!(
                &request.command,
                PlaybackCommand::Play
                    | PlaybackCommand::Pause
                    | PlaybackCommand::Seek(_)
                    | PlaybackCommand::Volume(_)
            )
        {
            if self.session.as_ref().is_some_and(|session| session.paused) {
                return self.command_while_suspended(&request.command);
            }
            bail!("{}", t!("integration.runtime.no_local_track"));
        } else {
            self.api.command(&request.command)?;
        }
        if matches!(
            request.command,
            PlaybackCommand::Play | PlaybackCommand::Pause
        ) {
            self.state.position_ms = self.state.position();
            self.state.observed_at = Instant::now();
            self.state.playing = matches!(request.command, PlaybackCommand::Play);
            if let Some(session) = &mut self.session {
                session.paused = !self.state.playing;
                session.observe(&self.state);
            }
        }
        if let PlaybackCommand::Volume(volume) = request.command {
            let clamped = volume.min(100);
            self.state.volume = Some(clamped);
            if local_target {
                self.initial_volume = None;
                self.set_local_volume(clamped);
            }
        }
        if let PlaybackCommand::Transfer(id) = &request.command
            && id != "@soloist"
        {
            self.remote_polling = true;
        }
        self.poll_at = Instant::now() + Duration::from_millis(350);
        if matches!(
            &request.command,
            PlaybackCommand::Transfer(_) | PlaybackCommand::Refresh
        ) {
            self.devices_at = Instant::now();
            self.devices_requested = true;
        }
        Ok(())
    }
}
