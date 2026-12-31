use gpui::{
    Anchor, Context, EntityId, MouseButton, Pixels, Point, ScrollStrategy, SharedString, Window,
    anchored, deferred, div, prelude::*, px,
};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme, Disableable, Icon, Sizable, button::*, h_flex, label::Label,
        shimmer::ShimmerText, v_flex,
    },
};
use rust_i18n::t;

use super::{Library, LibraryTab, actions::ActionNotice};
use crate::{
    app::{
        Client, Overlay,
        cursor::{Section, Target},
        motion::{PopoverOrigin, present_popover_from},
    },
    appearance::ui_size,
    config::keybindings::Command,
    fonts::media_label,
    integration::catalog::{Collection, CollectionKind, Item, Location},
};

const POPOVER_PRIORITY: usize = 100;

#[derive(Clone)]
pub(super) struct PlaylistDrag {
    pub index: usize,
    pub owner: EntityId,
    pub title: SharedString,
    pub position: Point<Pixels>,
}

impl gpui::Render for PlaylistDrag {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .pl(self.position.x - px(100.))
            .pt(self.position.y - px(16.))
            .child(
                h_flex()
                    .w(px(220.))
                    .h(px(32.))
                    .px_3()
                    .gap_2()
                    .rounded(crate::appearance::small_radius(cx.theme().radius))
                    .when(cx.theme().shadow, |row| row.shadow_md())
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(Icon::new(IconName::ListMusic).small())
                    .child(media_label(self.title.clone(), cx).truncate()),
            )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct PlaylistReorder {
    pub playlist_id: String,
    pub source: usize,
    pub slot: usize,
}

impl PlaylistReorder {
    pub fn start(playlist_id: String, source: usize, len: usize) -> Option<Self> {
        (len > 1 && source < len).then_some(Self {
            playlist_id,
            source,
            slot: source,
        })
    }

    pub fn changed(&self) -> bool {
        self.source != self.slot
    }

    pub fn shift(&mut self, len: usize, command: Command, rows: usize) {
        use Command::*;
        let end = len.saturating_sub(1);
        self.slot = match command {
            First => 0,
            Last => end,
            Up | Left | Previous => self.slot.saturating_sub(1),
            Down | Right | Next => (self.slot + 1).min(end),
            PageUp => self.slot.saturating_sub(rows),
            PageDown => self.slot.saturating_add(rows).min(end),
            _ => return,
        };
    }

    pub fn indicator(&self, index: usize, len: usize) -> Option<bool> {
        if len == 0 || index >= len {
            return None;
        }
        if self.slot < self.source {
            (index == self.slot).then_some(false)
        } else if self.slot > self.source {
            (index == self.slot).then_some(true)
        } else {
            (index == self.source).then_some(false)
        }
    }
}

#[derive(Clone)]
pub(super) struct PlaylistPicker {
    pub track_uri: String,
    pub position: Point<Pixels>,
    pub above: bool,
    selected_id: Option<String>,
    scroll: gpui::ScrollHandle,
}

impl PlaylistPicker {
    fn selected(&self, playlists: &[Collection]) -> Option<usize> {
        let id = self.selected_id.as_ref()?;
        playlists.iter().position(|playlist| &playlist.id == id)
    }

    fn step(&mut self, playlists: &[Collection], up: bool) {
        let Some(last) = playlists.len().checked_sub(1) else {
            self.selected_id = None;
            return;
        };
        let index = match (self.selected(playlists), up) {
            (Some(index), true) => index.checked_sub(1).unwrap_or(last),
            (Some(index), false) => (index + 1) % playlists.len(),
            (None, true) => last,
            (None, false) => 0,
        };
        self.selected_id = Some(playlists[index].id.clone());
        self.scroll.scroll_to_item(index);
    }
}

struct PendingPlaylistBackup {
    playlist_id: String,
    items: Vec<Item>,
    total: usize,
}

#[derive(Default)]
pub(super) struct PlaylistEditState {
    pub busy_playlist: Option<String>,
    backup: Option<PendingPlaylistBackup>,
    pub picker: Option<PlaylistPicker>,
    pub moving: Option<PlaylistReorder>,
    pub playlists_cache: Option<Vec<Collection>>,
    pub playlists_loading: bool,
    pub playlists_error: Option<String>,
}

impl PlaylistEditState {
    pub fn clear(&mut self) {
        self.busy_playlist = None;
        self.backup = None;
        self.picker = None;
        self.moving = None;
        self.playlists_cache = None;
        self.playlists_loading = false;
        self.playlists_error = None;
    }
}

pub(super) fn apply_local_reorder(items: &mut Vec<Item>, from: usize, to: usize) -> bool {
    if from == to || from >= items.len() || to >= items.len() {
        return false;
    }
    let item = items.remove(from);
    items.insert(to, item);
    renumber_playlist_items(items);
    true
}

pub(super) fn renumber_playlist_items(items: &mut [Item]) {
    for (index, item) in items.iter_mut().enumerate() {
        if let Item::Song(song) = item {
            song.number = index + 1;
        }
    }
}

impl Library {
    pub(in crate::app) fn playlist_picker_open(&self) -> bool {
        self.playlist_edit.picker.is_some()
    }

    pub(in crate::app) fn playlist_moving(&self) -> bool {
        self.playlist_edit.moving.is_some()
    }

    pub(in crate::app) fn cancel_playlist_move(&mut self) {
        self.playlist_edit.moving = None;
    }

    pub(super) fn editable_playlist(&self, user_id: Option<&str>) -> Option<&Collection> {
        match &self.navigation.location {
            Location::Detail(collection) if collection.is_editable_by(user_id) => Some(collection),
            _ => None,
        }
    }

    pub(super) fn can_remove_from_playlist(&self, user_id: Option<&str>) -> Option<&Collection> {
        match self.navigation.location.source() {
            Location::Detail(collection) if collection.is_editable_by(user_id) => Some(collection),
            _ => None,
        }
    }

    pub(super) fn playlist_busy(&self, playlist_id: &str) -> bool {
        self.playlist_edit.busy_playlist.as_deref() == Some(playlist_id)
    }

    pub(super) fn editable_playlists(&self, user_id: Option<&str>) -> Vec<Collection> {
        if let Some(cached) = &self.playlist_edit.playlists_cache {
            return cached
                .iter()
                .filter(|collection| collection.is_editable_by(user_id))
                .cloned()
                .collect();
        }
        self.shelves[LibraryTab::Playlists.index()]
            .page
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Collection(collection) if collection.is_editable_by(user_id) => {
                    Some(collection.clone())
                }
                _ => None,
            })
            .collect()
    }

    pub(super) fn sync_playlists_cache_from_shelf(&mut self) {
        let shelf = &self.shelves[LibraryTab::Playlists.index()];
        if shelf.page.next.is_none() && !shelf.page.items.is_empty() {
            let playlists = shelf
                .page
                .items
                .iter()
                .filter_map(|item| match item {
                    Item::Collection(collection) if collection.kind == CollectionKind::Playlist => {
                        Some(collection.clone())
                    }
                    _ => None,
                })
                .collect();
            self.playlist_edit.playlists_cache = Some(playlists);
            self.playlist_edit.playlists_error = None;
        }
    }

    pub(super) fn update_playlist_snapshot(&mut self, playlist_id: &str, snapshot: Option<String>) {
        let Some(snapshot) = snapshot else {
            return;
        };
        update_location_snapshot(&mut self.navigation.location, playlist_id, &snapshot);
        for item in &mut self.shelves[LibraryTab::Playlists.index()].page.items {
            if let Item::Collection(collection) = item
                && collection.id == playlist_id
            {
                collection.snapshot_id = Some(snapshot.clone());
            }
        }
        if let Some(cache) = &mut self.playlist_edit.playlists_cache {
            for collection in cache {
                if collection.id == playlist_id {
                    collection.snapshot_id = Some(snapshot.clone());
                }
            }
        }
    }

    pub(super) fn refresh_playlists_shelf(&mut self) {
        if self.sidebar_tab == LibraryTab::Playlists {
            self.refresh_saved();
        } else {
            self.shelves[LibraryTab::Playlists.index()] = Default::default();
        }
    }
}

fn update_location_snapshot(location: &mut Location, playlist_id: &str, snapshot: &str) {
    match location {
        Location::Detail(collection) if collection.id == playlist_id => {
            collection.snapshot_id = Some(snapshot.to_owned());
        }
        Location::Filter { source, .. } => update_location_snapshot(source, playlist_id, snapshot),
        _ => {}
    }
}

impl Client {
    pub(in crate::app) fn open_playlist_picker(
        &mut self,
        track_uri: String,
        position: Point<Pixels>,
        above: bool,
        cx: &mut Context<Self>,
    ) {
        self.library.playlist_edit.picker = Some(PlaylistPicker {
            track_uri,
            position,
            above,
            selected_id: None,
            scroll: Default::default(),
        });
        if self.library.playlist_edit.playlists_cache.is_none()
            && !self.library.playlist_edit.playlists_loading
        {
            self.request_editable_playlists(cx);
        }
        cx.notify();
    }

    pub(in crate::app) fn close_playlist_picker(&mut self, cx: &mut Context<Self>) {
        if self.library.playlist_edit.picker.take().is_some() {
            cx.notify();
        }
    }

    pub(in crate::app) fn playlist_picker_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = &event.keystroke;
        if key.modifiers != Default::default()
            || !matches!(key.key.as_str(), "escape" | "up" | "down" | "enter")
        {
            return;
        }
        cx.stop_propagation();
        window.prevent_default();
        if key.key == "escape" {
            if !event.is_held {
                self.close_playlist_picker(cx);
                self.focus.focus(window, cx);
            }
            return;
        }
        if self.library.playlist_edit.busy_playlist.is_some() {
            return;
        }
        let playlists = self.library.editable_playlists(self.playback.user_id());
        let Some(picker) = self.library.playlist_edit.picker.as_mut() else {
            return;
        };
        if key.key == "enter" {
            if !event.is_held
                && let Some(index) = picker.selected(&playlists)
            {
                let playlist = &playlists[index];
                let uri = picker.track_uri.clone();
                self.add_track_to_playlist(playlist.id.clone(), playlist.title.clone(), uri, cx);
                self.focus.focus(window, cx);
            }
        } else {
            picker.step(&playlists, key.key == "up");
            cx.notify();
        }
    }

    fn request_editable_playlists(&mut self, cx: &mut Context<Self>) {
        if self.library.playlist_edit.playlists_loading {
            return;
        }
        self.library.playlist_edit.playlists_error = None;
        if self.library.mutation_worker.load_playlists() {
            self.library.playlist_edit.playlists_loading = true;
        } else {
            self.library.playlist_edit.playlists_error =
                Some(t!("library.error.connection_closed").into_owned());
        }
        cx.notify();
    }

    pub(in crate::app) fn add_track_to_playlist(
        &mut self,
        playlist_id: String,
        playlist_title: String,
        uri: String,
        cx: &mut Context<Self>,
    ) {
        self.library.playlist_edit.picker = None;
        if self.library.playlist_edit.busy_playlist.is_some() {
            return;
        }
        self.library.action_error = None;
        self.library.playlist_edit.busy_playlist = Some(playlist_id.clone());
        if !self
            .library
            .mutation_worker
            .add_playlist_track(playlist_id, playlist_title, uri)
        {
            self.library.playlist_edit.busy_playlist = None;
            self.library.action_error = Some(t!("library.error.connection_closed").into_owned());
        }
        cx.notify();
    }

    pub(in crate::app) fn remove_track_from_playlist(
        &mut self,
        playlist_id: String,
        uri: String,
        cx: &mut Context<Self>,
    ) {
        let user_id = self.playback.user_id().map(str::to_owned);
        let Some(collection) = self
            .library
            .can_remove_from_playlist(user_id.as_deref())
            .filter(|collection| collection.id == playlist_id)
            .cloned()
        else {
            return;
        };
        if self.library.playlist_edit.busy_playlist.is_some() {
            return;
        }
        self.library.cancel_playlist_move();
        self.library.action_error = None;
        let backup = PendingPlaylistBackup {
            playlist_id: playlist_id.clone(),
            items: self.library.page.items.clone(),
            total: self.library.page.total,
        };
        let before = self.library.page.items.len();
        self.library
            .page
            .items
            .retain(|item| !matches!(item, Item::Song(song) if song.track.uri == uri));
        let removed = before.saturating_sub(self.library.page.items.len());
        if removed == 0 {
            return;
        }
        self.library.page.total = self.library.page.total.saturating_sub(removed);
        if !self.library.navigation.location.is_search() {
            renumber_playlist_items(&mut self.library.page.items);
        }
        self.library.playlist_edit.busy_playlist = Some(playlist_id.clone());
        self.library.playlist_edit.backup = Some(backup);
        if !self.library.mutation_worker.remove_playlist_track(
            playlist_id,
            uri,
            collection.snapshot_id,
        ) {
            self.rollback_playlist_edit();
            self.library.action_error = Some(t!("library.error.connection_closed").into_owned());
        }
        cx.notify();
    }

    pub(in crate::app) fn reorder_playlist_track(
        &mut self,
        from: usize,
        to: usize,
        cx: &mut Context<Self>,
    ) {
        if from == to || self.library.playlist_edit.busy_playlist.is_some() {
            return;
        }
        let user_id = self.playback.user_id().map(str::to_owned);
        let Some(collection) = self.library.editable_playlist(user_id.as_deref()).cloned() else {
            return;
        };
        if from >= self.library.page.items.len() || to >= self.library.page.items.len() {
            return;
        }
        self.library.cancel_playlist_move();
        self.library.action_error = None;
        let backup = PendingPlaylistBackup {
            playlist_id: collection.id.clone(),
            items: self.library.page.items.clone(),
            total: self.library.page.total,
        };
        if !apply_local_reorder(&mut self.library.page.items, from, to) {
            return;
        }
        self.library.playlist_edit.busy_playlist = Some(collection.id.clone());
        self.library.playlist_edit.backup = Some(backup);
        if !self.library.mutation_worker.reorder_playlist_track(
            collection.id,
            from,
            to,
            collection.snapshot_id,
        ) {
            self.rollback_playlist_edit();
            self.library.action_error = Some(t!("library.error.connection_closed").into_owned());
        }
        cx.notify();
    }

    fn rollback_playlist_edit(&mut self) {
        self.library.playlist_edit.busy_playlist = None;
        if let Some(backup) = self.library.playlist_edit.backup.take()
            && matches!(
                self.library.navigation.location.source(),
                Location::Detail(collection) if collection.id == backup.playlist_id
            )
        {
            self.cursor.cancel_song_selection();
            self.library.page.items = backup.items;
            self.library.page.total = backup.total;
        }
    }

    pub(super) fn apply_playlist_action_event(
        &mut self,
        event: crate::integration::catalog::LibraryActionEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::integration::catalog::LibraryActionEvent::*;
        match event {
            PlaylistCreated(result) => self.finish_playlist_created(result, window, cx),
            PlaylistUpdated {
                playlist_id,
                name,
                description,
                public,
                result,
            } => self.finish_playlist_updated(
                super::playlist_dialog::PlaylistDetailsUpdate {
                    playlist_id,
                    name,
                    description,
                    public,
                },
                result,
                window,
                cx,
            ),
            PlaylistDeleted {
                playlist_id,
                playlist_title,
                result,
            } => self.finish_playlist_deleted(playlist_id, playlist_title, result, window, cx),
            PlaylistsLoaded(result) => {
                self.library.playlist_edit.playlists_loading = false;
                match result {
                    Ok(playlists) => {
                        self.library.playlist_edit.playlists_cache = Some(playlists);
                        self.library.playlist_edit.playlists_error = None;
                    }
                    Err(error) => {
                        self.library.playlist_edit.playlists_error = Some(error);
                    }
                }
            }
            PlaylistTrackAdded {
                playlist_id,
                playlist_title,
                result,
            } => {
                self.library.playlist_edit.busy_playlist = None;
                match result {
                    Ok(snapshot) => {
                        self.library.action_error = None;
                        self.library.saved_filter_stale = true;
                        self.library.connection.invalidate_cache();
                        self.library.shelf_connection.invalidate_cache();
                        self.library
                            .update_playlist_snapshot(&playlist_id, snapshot);
                        self.library.refresh_playlists_shelf();
                        if matches!(
                            self.library.navigation.location.source(),
                            Location::Detail(collection) if collection.id == playlist_id
                        ) {
                            self.library.request_page(0, true);
                        }
                        self.set_library_notice(
                            ActionNotice::Success(
                                t!("library.added_to_playlist", playlist = playlist_title)
                                    .into_owned(),
                            ),
                            true,
                            cx,
                        );
                    }
                    Err(error) => self.library.action_error = Some(error),
                }
            }
            PlaylistTrackRemoved {
                playlist_id,
                result,
            } => match result {
                Ok(snapshot) => {
                    self.library.playlist_edit.busy_playlist = None;
                    self.library.playlist_edit.backup = None;
                    self.library.action_error = None;
                    self.library.saved_filter_stale = true;
                    self.library.connection.invalidate_cache();
                    self.library.shelf_connection.invalidate_cache();
                    self.library
                        .update_playlist_snapshot(&playlist_id, snapshot);
                    self.library.refresh_playlists_shelf();
                    self.set_library_notice(
                        ActionNotice::Success(t!("library.removed_from_playlist").into_owned()),
                        true,
                        cx,
                    );
                }
                Err(error) => {
                    self.rollback_playlist_edit();
                    self.library.action_error = Some(error);
                }
            },
            PlaylistTrackReordered {
                playlist_id,
                result,
            } => match result {
                Ok(snapshot) => {
                    self.library.playlist_edit.busy_playlist = None;
                    self.library.playlist_edit.backup = None;
                    self.library.action_error = None;
                    self.library.saved_filter_stale = true;
                    self.library.connection.invalidate_cache();
                    self.library
                        .update_playlist_snapshot(&playlist_id, snapshot);
                    self.set_library_notice(
                        ActionNotice::Success(t!("library.reordered_playlist").into_owned()),
                        true,
                        cx,
                    );
                }
                Err(error) => {
                    self.rollback_playlist_edit();
                    self.library.action_error = Some(error);
                }
            },
            _ => {}
        }
    }

    pub(in crate::app) fn validate_playlist_move(&mut self) {
        let user_id = self.playback.user_id().map(str::to_owned);
        let valid = self.overlay == Overlay::None
            && self
                .library
                .playlist_edit
                .moving
                .as_ref()
                .is_some_and(|edit| {
                    self.library
                        .editable_playlist(user_id.as_deref())
                        .is_some_and(|collection| collection.id == edit.playlist_id)
                        && self.library.playlist_edit.busy_playlist.is_none()
                        && edit.source < self.library.page.items.len()
                        && edit.slot < self.library.page.items.len()
                });
        if !valid {
            self.library.cancel_playlist_move();
        }
    }

    pub(in crate::app) fn start_playlist_move(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.library.playlist_edit.busy_playlist.is_some() {
            return;
        }
        let user_id = self.playback.user_id().map(str::to_owned);
        let Some(collection) = self.library.editable_playlist(user_id.as_deref()).cloned() else {
            return;
        };
        if let Some(edit) =
            PlaylistReorder::start(collection.id, index, self.library.page.items.len())
        {
            self.library.playlist_edit.moving = Some(edit);
            cx.notify();
        }
    }

    pub(in crate::app) fn playlist_move_key(&mut self, command: Command, cx: &mut Context<Self>) {
        self.validate_playlist_move();
        let Some(mut edit) = self.library.playlist_edit.moving.clone() else {
            return;
        };
        match command {
            Command::Cancel => {
                self.library.cancel_playlist_move();
                cx.notify();
            }
            Command::Confirm => {
                self.library.cancel_playlist_move();
                if edit.changed() {
                    self.cursor.remember(Target::Item(edit.slot));
                    self.reorder_playlist_track(edit.source, edit.slot, cx);
                } else {
                    cx.notify();
                }
            }
            _ => {
                let len = self.library.page.items.len();
                let rows = crate::app::cursor::page_rows(
                    self.library.main_scroll(),
                    self.library.row_count(Section::Main, 1),
                );
                edit.shift(len, command, rows);
                self.library
                    .main_scroll()
                    .scroll_to_item(edit.slot, ScrollStrategy::Nearest);
                self.library.playlist_edit.moving = Some(edit);
                cx.notify();
            }
        }
    }

    pub(in crate::app) fn render_playlist_picker(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let picker = self.library.playlist_edit.picker.clone()?;
        let user_id = self.playback.user_id();
        let playlists = self.library.editable_playlists(user_id);
        let loading = self.library.playlist_edit.playlists_loading;
        let error = self.library.playlist_edit.playlists_error.clone();
        let busy = self.library.playlist_edit.busy_playlist.is_some();
        let client = cx.entity().downgrade();
        let dismiss_client = client.clone();
        let selected = picker.selected(&playlists);
        let track_uri = picker.track_uri;
        let anchor = if picker.above {
            Anchor::BottomLeft
        } else {
            Anchor::TopRight
        };
        let origin = if picker.above {
            PopoverOrigin::Below
        } else {
            PopoverOrigin::Above
        };

        let animated =
            present_popover_from(
                "playlist-picker-popover-presence",
                true,
                origin,
                move |cx| {
                    let colors = cx.theme();
                    let popover_bg = colors.popover;
                    let popover_fg = colors.popover_foreground;
                    let border = colors.border;
                    let muted_fg = colors.muted_foreground;
                    let danger = colors.danger;
                    let radius = colors.radius;
                    let shadow = colors.shadow;

                    let refresh_client = client.clone();
                    let header = h_flex()
                        .w_full()
                        .px_2()
                        .py_1()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .child(
                            Label::new(t!("library.add_to_playlist").into_owned())
                                .text_xs()
                                .text_color(muted_fg)
                                .truncate(),
                        )
                        .child(
                            Button::new("playlist-picker-refresh")
                                .ghost()
                                .xsmall()
                                .icon(IconName::RefreshCw)
                                .disabled(loading)
                                .accessibility_label(t!("common.refresh").into_owned())
                                .on_click(move |_, _, cx| {
                                    let _ = refresh_client.update(cx, |client, cx| {
                                        client.request_editable_playlists(cx);
                                    });
                                }),
                        );

                    let mut list = v_flex()
                        .id("playlist-picker-list")
                        .track_scroll(&picker.scroll)
                        .w_full()
                        .max_h(ui_size(240.))
                        .overflow_y_scroll()
                        .gap_0p5();

                    if loading && playlists.is_empty() {
                        list = list.child(
                            div().px_2().py_1p5().child(
                                ShimmerText::new(t!("library.loading_playlists").into_owned())
                                    .id("playlist-picker-loading")
                                    .text_xs()
                                    .text_color(muted_fg),
                            ),
                        );
                    } else if let Some(message) = error.filter(|_| playlists.is_empty()) {
                        list = list.child(
                            div()
                                .px_2()
                                .py_1p5()
                                .child(Label::new(message).text_xs().text_color(danger)),
                        );
                    } else if playlists.is_empty() {
                        list = list.child(
                            div().px_2().py_1p5().child(
                                Label::new(t!("library.no_editable_playlists").into_owned())
                                    .text_xs()
                                    .text_color(muted_fg),
                            ),
                        );
                    } else {
                        for (index, playlist) in playlists.into_iter().enumerate() {
                            let select_client = client.clone();
                            let playlist_id = playlist.id.clone();
                            let playlist_title = playlist.title.clone();
                            let uri = track_uri.clone();
                            list =
                                list.child(
                                    Button::new(("playlist-picker-item", index))
                                        .ghost()
                                        .small()
                                        .w_full()
                                        .h(ui_size(28.))
                                        .px_2()
                                        .justify_start()
                                        .disabled(busy)
                                        .when(selected == Some(index), |button| {
                                            button.bg(colors.list_hover)
                                        })
                                        .when(!busy, |button| button.cursor_pointer())
                                        .child(
                                            h_flex()
                                                .w_full()
                                                .min_w_0()
                                                .items_center()
                                                .gap_2p5()
                                                .child(
                                                    Icon::new(IconName::ListMusic)
                                                        .xsmall()
                                                        .flex_shrink_0()
                                                        .text_color(muted_fg),
                                                )
                                                .child(div().flex_1().min_w_0().child(
                                                    media_label(playlist.title, cx).truncate(),
                                                )),
                                        )
                                        .on_click(move |_, window, cx| {
                                            let _ = select_client.update(cx, |client, cx| {
                                                client.add_track_to_playlist(
                                                    playlist_id.clone(),
                                                    playlist_title.clone(),
                                                    uri.clone(),
                                                    cx,
                                                );
                                                client.focus.focus(window, cx);
                                            });
                                        }),
                                );
                        }
                    }

                    div()
                        .id("playlist-picker-surface")
                        .w(ui_size(240.))
                        .p_1()
                        .bg(popover_bg)
                        .text_color(popover_fg)
                        .border_1()
                        .border_color(border)
                        .rounded(radius)
                        .when(shadow, |surface| surface.shadow_md())
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            v_flex()
                                .w_full()
                                .gap_1()
                                .child(header)
                                .child(div().h(px(1.)).mx_neg_1().bg(border))
                                .child(list),
                        )
                },
                window,
                cx,
            )?;

        Some(
            deferred(
                div()
                    .id("playlist-picker-layer")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        let _ = dismiss_client.update(cx, |client, cx| {
                            client.close_playlist_picker(cx);
                            client.focus.focus(window, cx);
                        });
                    })
                    .child(
                        anchored()
                            .anchor(anchor)
                            .position(picker.position)
                            .snap_to_window_with_margin(px(8.))
                            .child(animated),
                    ),
            )
            .with_priority(POPOVER_PRIORITY)
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integration::catalog::Song;
    use rorotify_core::Track;

    fn song_item(id: &str, number: usize) -> Item {
        Item::Song(Song {
            artists: Default::default(),
            track: Track {
                uri: format!("spotify:track:{id}"),
                title: format!("Song {id}"),
                ..Default::default()
            },
            number,
            disc: 1,
            unavailable: false,
        })
    }

    #[test]
    fn playlist_reorder_moves_and_renumbers_tracks_in_both_directions() {
        let mut items = vec![
            song_item("A", 1),
            song_item("B", 2),
            song_item("C", 3),
            song_item("D", 4),
        ];
        assert!(apply_local_reorder(&mut items, 0, 2));
        let titles: Vec<_> = items.iter().map(Item::title).collect();
        assert_eq!(titles, vec!["Song B", "Song C", "Song A", "Song D"]);
        let numbers: Vec<_> = items
            .iter()
            .filter_map(|item| match item {
                Item::Song(song) => Some(song.number),
                _ => None,
            })
            .collect();
        assert_eq!(numbers, vec![1, 2, 3, 4]);

        assert!(apply_local_reorder(&mut items, 3, 1));
        let titles: Vec<_> = items.iter().map(Item::title).collect();
        assert_eq!(titles, vec!["Song B", "Song D", "Song C", "Song A"]);
    }

    #[test]
    fn keyboard_playlist_reorder_shifts_within_bounds_and_computes_indicator() {
        let mut edit = PlaylistReorder::start("pl-1".into(), 1, 4).unwrap();
        assert!(!edit.changed());
        assert_eq!(edit.indicator(1, 4), Some(false));

        edit.shift(4, Command::Down, 2);
        assert_eq!(edit.slot, 2);
        assert!(edit.changed());
        assert_eq!(edit.indicator(2, 4), Some(true));

        edit.shift(4, Command::First, 2);
        assert_eq!(edit.slot, 0);
        assert_eq!(edit.indicator(0, 4), Some(false));

        edit.shift(4, Command::Last, 2);
        assert_eq!(edit.slot, 3);
        assert_eq!(edit.indicator(3, 4), Some(true));

        assert!(PlaylistReorder::start("pl-1".into(), 0, 1).is_none());
    }

    #[test]
    fn picker_navigation_wraps_and_tracks_the_playlist_across_refreshes() {
        let mut picker = PlaylistPicker {
            track_uri: String::new(),
            position: Default::default(),
            above: false,
            selected_id: None,
            scroll: Default::default(),
        };
        let mut playlists = ["one", "two"].map(|id| Collection {
            id: id.into(),
            kind: CollectionKind::Playlist,
            title: "Mix".into(),
            artists: Default::default(),
            release_year: None,
            subtitle: String::new(),
            description: None,
            public: None,
            artwork_url: None,
            total: None,
            owner_id: None,
            collaborative: true,
            snapshot_id: None,
        });
        picker.step(&[], false);
        assert_eq!(picker.selected(&playlists), None);
        picker.step(&playlists, false);
        assert_eq!(picker.selected(&playlists), Some(0));
        picker.step(&playlists, true);
        assert_eq!(picker.selected(&playlists), Some(1));
        playlists.reverse();
        assert_eq!(picker.selected(&playlists), Some(0));
        assert_eq!(picker.selected(&playlists[1..]), None);
        picker.step(&playlists[1..], true);
        assert_eq!(picker.selected(&playlists[1..]), Some(0));
        picker.step(&playlists, false);
        assert_eq!(picker.selected(&playlists), Some(0));
    }

    #[test]
    fn collection_editability_checks_owner_and_collaborative_flag() {
        let base = Collection {
            id: "P".repeat(22),
            kind: CollectionKind::Playlist,
            title: "Mix".into(),
            artists: Default::default(),
            release_year: None,
            subtitle: "Owner".into(),
            description: None,
            public: None,
            artwork_url: None,
            total: Some(5),
            owner_id: Some("user-1".into()),
            collaborative: false,
            snapshot_id: Some("snap".into()),
        };
        assert!(base.is_editable_by(Some("user-1")));
        assert!(!base.is_editable_by(Some("user-2")));
        assert!(!base.is_editable_by(None));

        let mut collab = base.clone();
        collab.collaborative = true;
        assert!(collab.is_editable_by(Some("user-2")));

        let mut album = base.clone();
        album.kind = CollectionKind::Album;
        assert!(!album.is_editable_by(Some("user-1")));
    }

    #[test]
    fn collection_followability_excludes_owned_albums_and_unknown_owners() {
        let base = Collection {
            id: "P".repeat(22),
            kind: CollectionKind::Playlist,
            title: "Mix".into(),
            artists: Default::default(),
            release_year: None,
            subtitle: "Owner".into(),
            description: None,
            public: None,
            artwork_url: None,
            total: Some(5),
            owner_id: Some("user-1".into()),
            collaborative: false,
            snapshot_id: Some("snap".into()),
        };
        assert!(base.is_owned_by(Some("user-1")));
        assert!(!base.is_followable_by(Some("user-1")));
        assert!(base.is_followable_by(Some("user-2")));
        assert!(!base.is_followable_by(None));
        assert!(!base.is_followable_by(Some("")));

        let mut collab = base.clone();
        collab.collaborative = true;
        assert!(collab.is_followable_by(Some("user-2")));
        assert!(!collab.is_followable_by(Some("user-1")));

        let mut no_owner = base.clone();
        no_owner.owner_id = None;
        assert!(!no_owner.is_followable_by(Some("user-2")));

        let mut album = base;
        album.kind = CollectionKind::Album;
        assert!(!album.is_owned_by(Some("user-1")));
        assert!(!album.is_followable_by(Some("user-2")));
    }
}
