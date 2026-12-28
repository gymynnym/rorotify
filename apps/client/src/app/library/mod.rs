use gpui_kit::assets::IconName;
mod actions;
mod artist;
mod artwork;
mod controller;
mod discs;
mod grid;
mod keyboard;
mod layout;
mod navigation;
mod playlist;
mod playlist_dialog;
mod refresh;
mod saved;
mod scrolling;
mod search;
mod sidebar;
mod song;
mod table;

use gpui::{Entity, Subscription, Task, UniformListScrollHandle};
use rust_i18n::t;

use crate::integration::catalog::{CatalogConnection, LibraryWorker, Location, Page};
use gpui_kit::component::input::InputState;
use navigation::Navigation;

pub(super) use actions::ActionNotice;
pub(super) use layout::render;
pub(super) use saved::album_uri;
pub(super) use sidebar::render as sidebar;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum LibraryTab {
    Albums,
    Playlists,
}

impl LibraryTab {
    fn label(self) -> String {
        match self {
            Self::Albums => t!("common.albums"),
            Self::Playlists => t!("common.playlists"),
        }
        .into_owned()
    }
    fn icon(self) -> IconName {
        match self {
            Self::Albums => IconName::Image,
            Self::Playlists => IconName::ListMusic,
        }
    }
    fn location(self) -> Location {
        match self {
            Self::Albums => Location::Albums,
            Self::Playlists => Location::Playlists,
        }
    }
}

pub(super) struct Library {
    collection_action: Option<actions::PendingCollection>,
    action_notice: Option<ActionNotice>,
    action_notice_timer: Option<Task<()>>,
    action_error: Option<String>,
    navigation: Navigation,
    page: Page,
    loading: Option<u64>,
    saved_filter_stale: bool,
    filter_progress: Option<(usize, usize)>,
    requested_offset: usize,
    next_request: u64,
    error: Option<String>,
    table_view: bool,
    search_input: Entity<InputState>,
    sidebar_tab: LibraryTab,
    shelves: [refresh::Shelf; 2],
    shelf_connection: CatalogConnection,
    _shelf_events: Task<()>,
    rows_scroll: UniformListScrollHandle,
    disc_scroll: gpui_kit::component::VirtualListScrollHandle,
    grid_layout: Option<grid::GridLayout>,
    visible: std::ops::Range<usize>,
    connection: CatalogConnection,
    _events: Task<()>,
    _submit: Subscription,
    search_delay: Option<Task<()>>,
    catalog_lookup: Option<Task<()>>,
    saved: saved::SavedState,
    playlist_edit: playlist::PlaylistEditState,
    playlist_dialog: Option<playlist_dialog::PlaylistDialog>,
    song_menu: song::SongMenuState,
    mutation_worker: LibraryWorker,
    _mutation_events: Task<()>,
}

impl Library {
    pub(in crate::app) fn collection_loading_title(&self) -> Option<&str> {
        self.collection_action
            .as_ref()
            .map(|action| action.title.as_str())
    }

    pub(in crate::app) fn action_error(&self) -> Option<&str> {
        self.action_error.as_deref()
    }

    pub(in crate::app) fn action_notice(&self) -> Option<&ActionNotice> {
        self.action_notice.as_ref()
    }

    pub(in crate::app) fn checking_catalog(&self) -> bool {
        self.catalog_lookup.is_some()
    }

    pub(in crate::app) fn loading_more(&self) -> bool {
        self.loading.is_some() && self.requested_offset > 0
    }

    pub(in crate::app) fn filter_progress(&self) -> Option<(usize, usize)> {
        self.filter_progress
    }

    pub(super) fn sidebar_has_liked_songs(&self) -> bool {
        self.sidebar_tab == LibraryTab::Playlists
    }

    pub(in crate::app) fn reflow_sidebar(&mut self, window: &gpui::Window, collapsed: bool) {
        let shelf = &mut self.shelves[self.sidebar_tab.index()];
        shelf
            .rows
            .reflow_window(window, &shelf.scroll, sidebar::row_height(collapsed));
    }

    pub(super) fn main_has_liked_songs(&self) -> bool {
        if self.navigation.location.source() != &Location::Playlists {
            return false;
        }
        let Some(query) = self.navigation.location.query() else {
            return true;
        };
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        let title = t!("common.liked_songs").to_lowercase();
        query.split_whitespace().all(|word| title.contains(word))
    }
}

impl From<crate::config::LibraryTab> for LibraryTab {
    fn from(tab: crate::config::LibraryTab) -> Self {
        match tab {
            crate::config::LibraryTab::Albums => Self::Albums,
            crate::config::LibraryTab::Playlists => Self::Playlists,
        }
    }
}

impl Library {
    pub(in crate::app) fn preferences(
        &self,
        saved: &crate::config::Library,
    ) -> crate::config::Library {
        crate::config::Library {
            selected_tab: match self.sidebar_tab {
                LibraryTab::Albums => crate::config::LibraryTab::Albums,
                LibraryTab::Playlists => crate::config::LibraryTab::Playlists,
            },
            view_mode: if self.table_view {
                crate::config::ViewMode::Table
            } else {
                crate::config::ViewMode::Grid
            },
            ..saved.clone()
        }
    }
}
