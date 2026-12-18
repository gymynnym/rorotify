mod runtime;
mod worker;

use rorotify_core::{Device, PlaybackState, RepeatMode, Track};
pub use worker::PlaybackConnection;

#[derive(Clone, Debug)]
pub enum PlaybackCommand {
    Play,
    Pause,
    Next,
    Previous,
    Seek(u64),
    Volume(u8),
    Shuffle(bool),
    Repeat(RepeatMode),
    Transfer(String),
    PlayExternal {
        device_id: String,
        uris: Vec<String>,
        position_ms: u64,
    },
    TransferLocal {
        track: Option<Track>,
        position_ms: u64,
    },
    StartTrack(Track),
    StopTrack,
    InstallSoloist {
        staged: std::sync::Arc<super::soloist::install::PreparedInstall>,
        result: async_channel::Sender<anyhow::Result<()>>,
    },
    Refresh,
}

pub struct PlaybackRequest {
    pub id: u64,
    pub command: PlaybackCommand,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ApiOperation {
    Playback,
    Devices,
}

pub enum PlaybackEvent {
    ApiStatus {
        operation: ApiOperation,
        error: Option<String>,
    },
    State(PlaybackState),
    Devices(Vec<Device>),
    User {
        id: String,
        name: String,
        avatar: Option<String>,
    },
    Soloist {
        pairing_required: bool,
        paired: bool,
        active: bool,
    },
    Status(String),
    Error(String),
    CommandFinished(u64),
    CommandFailed {
        id: u64,
        message: String,
    },
    TrackEnded {
        instance: u64,
        completed: bool,
    },
}

pub(super) fn parse_repeat_mode(value: &str) -> RepeatMode {
    match value {
        "context" => RepeatMode::Context,
        "track" => RepeatMode::Track,
        _ => RepeatMode::Off,
    }
}
