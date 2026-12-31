use super::{Library, LibraryTab, actions::QueueAction, layout::grid_dimensions};
use crate::{
    app::{
        Client,
        cursor::{Section, Target, Visual},
    },
    config::keybindings::Command,
    integration::catalog::{Item, Location, is_valid_library_uri},
};
use gpui::{Context, ScrollStrategy, UniformListScrollHandle, Window};

impl Library {
    pub(in crate::app) fn row_count(&self, section: Section, columns: usize) -> usize {
        if section == Section::Library {
            usize::from(self.sidebar_has_liked_songs())
                + self.shelves[self.sidebar_tab.index()].page.items.len()
        } else {
            (usize::from(self.main_has_liked_songs()) + self.page.items.len()).div_ceil(columns)
        }
    }

    pub(in crate::app) fn pending_page(&self) -> bool {
        self.loading.is_some() && self.requested_offset == 0 && self.filter_progress.is_none()
    }

    pub(in crate::app) fn search_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        use gpui::Focusable;
        self.search_input.focus_handle(cx).is_focused(window)
    }

    pub(in crate::app) fn shelf_scroll(&self) -> &UniformListScrollHandle {
        &self.shelves[self.sidebar_tab.index()].scroll
    }

    pub(in crate::app) fn scroll_main_to(&self, index: usize, columns: usize) {
        if self.page.multi_disc {
            self.disc_scroll
                .scroll_to_item(index, ScrollStrategy::Nearest);
        } else {
            self.rows_scroll
                .scroll_to_item(index / columns, ScrollStrategy::Nearest);
        }
    }

    pub(in crate::app) fn main_page_rows(&self, columns: usize) -> usize {
        if self.page.multi_disc {
            self.visible.len().saturating_sub(1).max(1)
        } else {
            crate::app::cursor::page_rows(&self.rows_scroll, self.row_count(Section::Main, columns))
        }
    }

    pub(in crate::app) fn main_scroll(&self) -> &UniformListScrollHandle {
        &self.rows_scroll
    }

    pub(in crate::app) fn append_targets(&self, section: Section, targets: &mut Vec<Target>) {
        match section {
            Section::Library => {
                targets.extend([Target::Explore, Target::Albums, Target::Playlists]);
                let count = usize::from(self.sidebar_has_liked_songs())
                    + self.shelves[self.sidebar_tab.index()].page.items.len();
                targets.extend((0..count).map(Target::Saved));
            }
            Section::Main if !self.pending_page() => {
                let offset = usize::from(self.main_has_liked_songs());
                if offset == 1 {
                    targets.push(Target::Item(0));
                }
                targets.extend(
                    self.page
                        .items
                        .iter()
                        .enumerate()
                        .filter_map(|(index, item)| {
                            let enabled = match item {
                                Item::Song(song) => !song.unavailable,
                                Item::Artist(_) => true,
                                Item::Collection(collection) => !collection.id.is_empty(),
                            };
                            enabled.then_some(Target::Item(index + offset))
                        }),
                );
            }
            _ => {}
        }
    }
}

impl Client {
    pub(in crate::app) fn columns(&self, window: &Window) -> usize {
        if self.library.table_view || self.library.navigation.location.is_tracks() {
            return 1;
        }
        grid_dimensions(window, self.sidebar_widths(window).total()).1
    }

    pub(in crate::app) fn library_command(
        &mut self,
        target: Target,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Target::Item(index) = target {
            if command == Command::Visual && self.library.song_at(index).is_some() {
                self.cursor.visual = self.cursor.visual.is_none().then_some(Visual::Songs(index));
                cx.notify();
                return;
            }
            if let Some(range) = self.cursor.song_span() {
                if matches!(command, Command::Enqueue | Command::EnqueueNext)
                    && self.playback.queue_available()
                    && self.library.collection_action.is_none()
                {
                    let tracks = range
                        .filter_map(|index| self.library.song_at(index))
                        .map(|song| song.track.clone())
                        .collect();
                    self.enqueue_selection(tracks, command == Command::EnqueueNext, cx);
                }
                return;
            }
        }
        match command {
            Command::Play => self.library_target(target, QueueAction::Play, window, cx),
            Command::Enqueue => self.library_target(target, QueueAction::Enqueue, window, cx),
            Command::EnqueueNext => {
                self.library_target(target, QueueAction::EnqueueNext, window, cx)
            }
            Command::Remove => {
                if let Target::Item(index) = target
                    && !self.library.pending_page()
                    && !self.library.main_has_liked_songs()
                {
                    let user_id = self.playback.user_id().map(str::to_owned);
                    if let Some(playlist_id) = self
                        .library
                        .can_remove_from_playlist(user_id.as_deref())
                        .map(|playlist| playlist.id.clone())
                        && let Some(Item::Song(song)) = self.library.page.items.get(index)
                        && !song.unavailable
                        && is_valid_library_uri(&song.track.uri)
                    {
                        self.remove_track_from_playlist(playlist_id, song.track.uri.clone(), cx);
                    }
                }
            }
            Command::Move => {
                if let Target::Item(index) = target
                    && !self.library.pending_page()
                    && !self.library.main_has_liked_songs()
                {
                    self.start_playlist_move(index, cx);
                }
            }
            _ => {}
        }
    }

    pub(super) fn library_target(
        &mut self,
        target: Target,
        action: QueueAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(target, Target::Item(_)) && self.library.pending_page() {
            return;
        }
        let enqueue = !matches!(action, QueueAction::Play);
        let hit_liked = (matches!(target, Target::Saved(0))
            && self.library.sidebar_has_liked_songs())
            || (matches!(target, Target::Item(0)) && self.library.main_has_liked_songs());
        if hit_liked {
            if !enqueue {
                self.navigate_library(Location::LikedSongs, window, cx);
                self.cursor.remember(Target::Item(0));
            } else if self.playback.queue_available() {
                self.library_liked_songs(action, cx);
            }
            return;
        }
        let item = match target {
            Target::Saved(index) => {
                let offset = usize::from(self.library.sidebar_has_liked_songs());
                index.checked_sub(offset).and_then(|i| {
                    self.library.shelves[self.library.sidebar_tab.index()]
                        .page
                        .items
                        .get(i)
                        .cloned()
                })
            }
            Target::Item(index) => {
                let offset = usize::from(self.library.main_has_liked_songs());
                index
                    .checked_sub(offset)
                    .and_then(|i| self.library.page.items.get(i).cloned())
            }
            _ => None,
        };
        if !enqueue && let Some(destination) = item.as_ref().and_then(Item::destination) {
            self.navigate_library(destination, window, cx);
            self.cursor.remember(Target::Item(0));
            return;
        }
        match item {
            Some(Item::Collection(collection)) if enqueue && !collection.id.is_empty() => {
                self.library_collection(collection, action, cx)
            }
            Some(Item::Song(song)) => self.library_song(&song, action, cx),
            _ => {}
        }
    }

    pub(in crate::app) fn switch_shelf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (location, target) = match self.library.sidebar_tab {
            LibraryTab::Albums => (Location::Playlists, Target::Playlists),
            LibraryTab::Playlists => (Location::Albums, Target::Albums),
        };
        self.navigate_library(location, window, cx);
        self.cursor.remember(target);
    }
}
