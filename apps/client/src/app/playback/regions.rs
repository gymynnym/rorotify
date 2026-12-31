use super::{Playback, queue::Queue};
use crate::app::{
    Client,
    cursor::{Reorder, Section, Target, Visual},
};
use gpui::{Context, Render, WeakEntity, Window, div, prelude::*};
use gpui_kit::component::v_flex;

#[derive(Clone, PartialEq)]
struct QueueLayout {
    gam: bool,
    collapsed: bool,
    width: f32,
    zoom: f64,
    appearance: crate::config::Appearance,
    themes: crate::config::ThemeSelection,
}

struct QueuePresentation {
    queue: Queue,
    permissions: [bool; 2],
    layout: QueueLayout,
}

impl QueuePresentation {
    fn permissions(playback: &Playback) -> [bool; 2] {
        use rorotify_gam::state::Action;
        [
            playback.permits(&Action::Clear),
            playback.permits(&Action::Move {
                id: 0,
                before: None,
            }),
        ]
    }

    fn capture(playback: &Playback, layout: QueueLayout) -> Self {
        Self {
            queue: playback.queue.clone(),
            permissions: Self::permissions(playback),
            layout,
        }
    }

    fn matches(&self, playback: &Playback, layout: &QueueLayout) -> bool {
        self.layout == *layout
            && self.permissions == Self::permissions(playback)
            && self.queue.same_visible_entries(&playback.queue)
    }
}

pub(in crate::app) struct Player {
    pub client: WeakEntity<Client>,
}
impl Render for Player {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.client
            .update(cx, |client, cx| {
                client.sync_playback_sliders(window, cx);
                client.library.ensure_track_saved_status(
                    client
                        .playback
                        .state
                        .track
                        .as_ref()
                        .map(|track| track.uri.as_str()),
                );
                let playing_album_id = client.playback.playing_album().map(|(_, album)| album.id);
                client
                    .library
                    .ensure_album_saved_status(playing_album_id.as_deref());
                v_flex()
                    .flex_shrink_0()
                    .child(super::render(client, cx))
                    .child(client.status_bar(cx))
            })
            .unwrap_or_else(|_| div())
    }
}
pub(in crate::app) struct QueuePanel {
    pub client: WeakEntity<Client>,
    presentation: Option<QueuePresentation>,
    cursor: Option<(Option<Target>, Option<Reorder>, Option<Visual>)>,
}
impl QueuePanel {
    pub fn new(client: WeakEntity<Client>) -> Self {
        Self {
            client,
            presentation: None,
            cursor: None,
        }
    }
}
impl Render for QueuePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.client
            .update(cx, |client, cx| {
                client.playback.reflow_queue(window, client.queue_collapsed);
                super::queue(
                    &client.playback,
                    &client.cursor,
                    client.queue_search.as_ref(),
                    client.gam.active(),
                    client.queue_collapsed,
                    cx,
                )
            })
            .unwrap_or_else(|_| div())
    }
}
impl Client {
    pub(in crate::app) fn notify_playback(&self, cx: &mut Context<Self>) {
        self.sync_os_media();
        self.player_region.update(cx, |_, cx| cx.notify());
    }
    pub(in crate::app) fn notify_queue_cursor(&self, cx: &mut Context<Self>) {
        let cursor = (self.cursor.active == Some(Section::Queue)).then(|| {
            (
                self.cursor.current(),
                self.cursor.moving.clone(),
                self.cursor.visual.clone(),
            )
        });
        if self.queue_region.read(cx).cursor != cursor {
            self.queue_region.update(cx, |panel, cx| {
                panel.cursor = cursor;
                cx.notify();
            });
        }
    }

    pub(in crate::app) fn notify_queue(&mut self, cx: &mut Context<Self>) {
        self.validate_reorder();
        if self.cursor.active == Some(Section::Queue) {
            self.reconcile_queue_cursor();
        }
        self.notify_queue_cursor(cx);
        let layout = QueueLayout {
            gam: self.gam.active(),
            collapsed: self.queue_collapsed,
            width: self.config.value.sidebars.queue.width,
            zoom: self.config.value.window.zoom,
            appearance: self.config.value.appearance.clone(),
            themes: self.config.value.themes.clone(),
        };
        let changed = self.queue_region.update(cx, |panel, cx| {
            let changed = !panel
                .presentation
                .as_ref()
                .is_some_and(|view| view.matches(&self.playback, &layout));
            panel.presentation = Some(QueuePresentation::capture(&self.playback, layout));
            if changed {
                cx.notify();
            }
            changed
        });
        if changed {
            self.refresh_queue_matches(cx);
            self.request_queue_artwork(cx);
            self.sync_os_media();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integration::playback::PlaybackCommand;
    use rorotify_core::{RepeatMode, Track};
    use rorotify_gam::state::{Permissions, SharedState};

    fn layout(gam: bool) -> QueueLayout {
        QueueLayout {
            gam,
            collapsed: false,
            width: 280.,
            zoom: 1.,
            appearance: Default::default(),
            themes: Default::default(),
        }
    }

    fn track(id: u64) -> Track {
        Track {
            uri: format!("spotify:track:{id:022}"),
            title: format!("Track {id}"),
            duration_ms: 180_000,
            ..Default::default()
        }
    }

    fn playback() -> (
        Playback,
        async_channel::Receiver<crate::integration::playback::PlaybackRequest>,
    ) {
        let (mut playback, local) = super::super::shared::tests::playback();
        playback
            .queue
            .append(vec![track(1), track(2), track(3)])
            .unwrap();
        playback.queue.start();
        playback.active_session_id = Some(42);
        playback.state.track = Some(track(1));
        (playback, local)
    }

    #[test]
    fn playback_controls_and_command_progress_preserve_queue_presentation() {
        let (mut playback, local) = playback();
        playback.soloist_paired = true;
        playback.state.volume = Some(64);
        let layout = layout(false);
        let snapshot = QueuePresentation::capture(&playback, layout.clone());
        for command in [
            PlaybackCommand::Pause,
            PlaybackCommand::Play,
            PlaybackCommand::Seek(12_000),
            PlaybackCommand::Volume(40),
            PlaybackCommand::Repeat(RepeatMode::Context),
        ] {
            let local_command = !matches!(command, PlaybackCommand::Repeat(_));
            playback.send(command);
            if local_command {
                assert!(playback.busy);
                local.try_recv().unwrap();
                playback.send(PlaybackCommand::Pause);
                assert!(local.try_recv().is_err());
            }
            assert!(playback.can_control());
            assert!(playback.device_enabled());
            assert!(playback.volume().is_some());
            let mut targets = Vec::new();
            playback.append_targets(Section::Playback, true, &mut targets);
            assert!(targets.contains(&Target::Seek));
            assert!(snapshot.matches(&playback, &layout));
            playback.state.playing = !playback.state.playing;
            playback.state.position_ms += 1000;
            playback.state.volume = Some(35);
            assert!(snapshot.matches(&playback, &layout));
            playback.busy = false;
            playback.pending_id = None;
        }
        playback.state.track = None;
        assert!(snapshot.matches(&playback, &layout));
    }

    #[test]
    fn gam_play_pause_seek_and_repeat_preserve_queue_presentation() {
        let (mut playback, _local) = super::super::shared::tests::playback();
        let (sender, _commands) = async_channel::bounded(16);
        playback.enter_gam(sender).unwrap();
        let mut state = SharedState::default();
        state.queue.play_now(track(1)).unwrap();
        playback.gam_snapshot(&state, Permissions::default(), true, true, true);
        let layout = layout(true);
        let snapshot = QueuePresentation::capture(&playback, layout.clone());
        state.playing = true;
        state.position_ms = 20_000;
        playback.gam_snapshot(&state, Permissions::default(), true, true, true);
        assert!(playback.busy);
        assert!(snapshot.matches(&playback, &layout));
        state.playing = false;
        state.position_ms = 30_000;
        state.queue.set_repeat(RepeatMode::Track);
        playback.gam_snapshot(&state, Permissions::default(), true, true, true);
        assert!(snapshot.matches(&playback, &layout));
        playback.gam_snapshot(&state, Permissions::none(), false, true, false);
        assert!(!snapshot.matches(&playback, &layout));
    }

    #[test]
    fn queue_edits_selection_metadata_and_layout_invalidate_presentation() {
        let (mut playback, _local) = playback();
        let mut layout = layout(false);
        let snapshot = QueuePresentation::capture(&playback, layout.clone());
        assert!(playback.queue.move_before(2, Some(1)));
        assert!(!snapshot.matches(&playback, &layout));
        let snapshot = QueuePresentation::capture(&playback, layout.clone());
        let mut current = track(1);
        current.title = "Updated Title".into();
        playback.queue.update_current(&current);
        assert!(!snapshot.matches(&playback, &layout));
        let snapshot = QueuePresentation::capture(&playback, layout.clone());
        playback.queue.select(2);
        assert!(!snapshot.matches(&playback, &layout));
        let snapshot = QueuePresentation::capture(&playback, layout.clone());
        layout.collapsed = true;
        assert!(!snapshot.matches(&playback, &layout));
    }

    #[test]
    fn pending_pause_does_not_block_queue_edits() {
        let (mut playback, _local) = super::super::shared::tests::playback();
        playback.queue.append(vec![track(1), track(2)]).unwrap();
        playback.queue.start();
        playback.active_session_id = Some(42);
        playback.send(PlaybackCommand::Pause);
        assert!(playback.busy);
        assert!(playback.queue_available());
        assert_eq!(playback.enqueue_tracks(vec![track(3)]).unwrap(), 1);
        playback.remove_entry(2);
        assert!(playback.queue.entry(2).is_none());
        playback.clear_queue();
        assert_eq!(playback.queue.upcoming().count(), 0);
    }
}
