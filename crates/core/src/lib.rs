rust_i18n::i18n!("locales", fallback = "en-US");

pub mod playback;
pub mod queue;
pub mod track;

pub use playback::{Device, PlaybackState, RepeatMode};
pub use queue::{EntryId, Queue, QueueEntry};
pub use track::Track;
