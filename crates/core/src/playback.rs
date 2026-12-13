use crate::Track;
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Clone, Default, Debug)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub restricted: bool,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub enum RepeatMode {
    #[default]
    Off,
    Context,
    Track,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Context,
            Self::Context => Self::Track,
            Self::Track => Self::Off,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PlaybackState {
    pub track: Option<Track>,
    pub playing: bool,
    pub position_ms: u64,
    pub observed_at: Instant,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub device: Option<Device>,
    pub volume: Option<u8>,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            track: None,
            playing: false,
            position_ms: 0,
            observed_at: Instant::now(),
            shuffle: false,
            repeat: RepeatMode::Off,
            device: None,
            volume: None,
        }
    }
}

impl PlaybackState {
    pub fn position(&self) -> u64 {
        let elapsed = if self.playing {
            self.observed_at.elapsed().as_millis() as u64
        } else {
            0
        };
        (self.position_ms + elapsed).min(self.track.as_ref().map(|t| t.duration_ms).unwrap_or(0))
    }
}
