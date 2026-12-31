mod artwork;
mod commands;
mod controller;
pub(super) mod devices;
mod events;
mod keyboard;
mod layout;
mod os_media;
mod progress;
mod queue;
pub(super) mod regions;
mod shared;
mod volume;

pub(super) use layout::render;
pub(super) use queue::{QueueSearch, render as queue};

use crate::integration::playback::PlaybackConnection;
use gpui::Task;
use rorotify_core::{Device, PlaybackState};

pub(super) struct Playback {
    state: PlaybackState,
    queue: queue::Queue,
    queue_history: std::collections::VecDeque<queue::Queue>,
    queue_store: queue::QueueStore,
    external_device_queue: bool,
    active_session_id: Option<u64>,
    next_request: u64,
    pending_id: Option<u64>,
    pending_device: Option<(u64, Device)>,
    intent: Option<commands::PlaybackIntent>,
    transition_backup: Option<(u64, queue::Queue)>,
    deferred_end: Option<(u64, bool)>,
    devices: Vec<Device>,
    devices_loading: bool,
    pub(super) soloist_pairing_required: bool,
    soloist_paired: bool,
    soloist_active: bool,
    status: String,
    error: Option<String>,
    api_errors: std::collections::BTreeMap<crate::integration::playback::ApiOperation, String>,
    busy: bool,
    queue_visible: std::ops::Range<usize>,
    user_id: Option<String>,
    user_name: Option<String>,
    user_avatar: Option<String>,
    gam: Option<shared::SharedPlayback>,
    volume_control: volume::VolumeControl,
    connection: PlaybackConnection,
    queue_scroll: gpui::UniformListScrollHandle,
    queue_rows: crate::app::resize::RowHeightTracker,
    _events: Task<()>,
    _clock: Task<()>,
}

impl Playback {
    pub(in crate::app) fn reflow_queue(&mut self, window: &gpui::Window, collapsed: bool) {
        self.queue_rows
            .reflow_window(window, &self.queue_scroll, queue::row_height(collapsed));
    }
}
