use gpui::{AppContext, Context, Focusable, Window};
use gpui_kit::component::{
    VirtualListScrollHandle,
    input::{InputEvent, InputState},
};
use rust_i18n::t;

use super::{
    Library,
    navigation::{ListLayout, Navigation, PreviousPage, SavedList},
};
use crate::{
    app::{
        Client,
        cursor::{Section, Target},
    },
    integration::catalog::{
        CatalogConnection, CatalogEvent, Collection, LibraryWorker, Location, SearchKind,
    },
};

impl Library {
    pub(crate) fn new(
        window: &mut Window,
        preferences: &crate::config::Library,
        cx: &mut Context<Client>,
    ) -> Self {
        let (connection, events) = CatalogConnection::start();
        let search_input = cx.new(|cx| InputState::new(window, cx));
        let submit = cx.subscribe(
            &search_input,
            |client, _, event: &InputEvent, cx| match event {
                InputEvent::Change => client.schedule_library_search(cx),
                InputEvent::PressEnter { .. } => {
                    client.library.search_delay = None;
                    client.submit_library_search(cx);
                }
                _ => {}
            },
        );
        let task = cx.spawn(async move |client, cx| {
            while let Ok(event) = events.recv().await {
                if client
                    .update(cx, |client, cx| {
                        match event {
                            CatalogEvent::CollectionLoaded { id, result } => {
                                client.apply_library_collection(id, result, cx)
                            }
                            CatalogEvent::Filtering {
                                id,
                                page,
                                scanned,
                                total,
                            } if client.library.loading == Some(id)
                                && client.library.requested_offset == 0 =>
                            {
                                client.library.filter_progress = Some((scanned, total));
                                let changed = client.library.page.items.len() != page.items.len();
                                client.library.page = page;
                                if changed {
                                    client.library.request_artwork(cx);
                                }
                            }
                            CatalogEvent::Loaded { id, result }
                                if client.library.loading == Some(id) =>
                            {
                                let partial = client.library.filter_progress.take().is_some();
                                client.library.loading = None;
                                match result {
                                    Ok(page) => {
                                        let library = &mut client.library;
                                        if library.requested_offset == 0 {
                                            library.page = page;
                                            if !partial {
                                                library.rows_scroll = Default::default();
                                                library.disc_scroll =
                                                    VirtualListScrollHandle::new();
                                                library.visible = 0..0;
                                            }
                                        } else if let Err(error) = super::scrolling::append(
                                            &mut library.page,
                                            page,
                                            library.requested_offset,
                                        ) {
                                            library.error = Some(error);
                                        }
                                        library.sync_page_saved_items();
                                        library.request_artwork(cx);
                                    }
                                    Err(error) => client.library.error = Some(error),
                                }
                            }
                            _ => {}
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        let (shelf_connection, shelf_events) = CatalogConnection::start();
        let shelf_task = cx.spawn_in(window, async move |client, cx| {
            while let Ok(event) = shelf_events.recv().await {
                if client
                    .update_in(cx, |client, window, cx| {
                        match event {
                            CatalogEvent::Loaded { id, result } => {
                                client.apply_shelf(id, result, window, cx)
                            }
                            _ => return,
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        let (mutation_worker, mutation_events) = LibraryWorker::start();
        let mutation_task = cx.spawn_in(window, async move |client, cx| {
            while let Ok(event) = mutation_events.recv().await {
                if client
                    .update_in(cx, |client, window, cx| {
                        client.apply_library_action_event(event, window, cx);
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        let tab = super::LibraryTab::from(preferences.selected_tab);
        let mut library = Self {
            collection_action: None,
            action_notice: None,
            action_notice_timer: None,
            action_error: None,
            navigation: Navigation {
                location: tab.location(),
                ..Default::default()
            },
            page: Default::default(),
            loading: None,
            saved_filter_stale: false,
            filter_progress: None,
            requested_offset: 0,
            next_request: 1,
            error: None,
            table_view: preferences.view_mode == crate::config::ViewMode::Table,
            search_input,
            sidebar_tab: tab,
            shelves: Default::default(),
            shelf_connection,
            _shelf_events: shelf_task,
            rows_scroll: Default::default(),
            disc_scroll: VirtualListScrollHandle::new(),
            grid_layout: None,
            visible: 0..0,
            connection,
            _events: task,
            _submit: submit,
            search_delay: None,
            catalog_lookup: None,
            saved: Default::default(),
            playlist_edit: Default::default(),
            playlist_dialog: None,
            song_menu: Default::default(),
            mutation_worker,
            _mutation_events: mutation_task,
        };
        library.load_shelf(tab);
        library
    }

    pub(super) fn load(&mut self, offset: usize) {
        self.request_page(offset, false);
    }

    pub(super) fn request_page(&mut self, offset: usize, refresh: bool) {
        if self.showing_saved() {
            if refresh {
                self.refresh_saved();
            } else {
                self.load_shelf(self.sidebar_tab);
            }
            return;
        }
        let refresh = if offset == 0
            && matches!(
                self.navigation.location.source(),
                Location::Albums | Location::Playlists | Location::LikedSongs
            ) {
            std::mem::take(&mut self.saved_filter_stale) || refresh
        } else {
            refresh
        };
        let id = self.next_request;
        self.next_request = self.next_request.wrapping_add(1);
        self.requested_offset = offset;
        self.filter_progress = None;
        self.error = None;
        if matches!(&self.navigation.location, Location::Search { query, .. } if query.trim().is_empty())
        {
            self.connection.cancel_load();
            self.page = Default::default();
            self.loading = None;
        } else if self
            .connection
            .load(id, self.navigation.location.clone(), offset, refresh)
        {
            self.loading = Some(id);
        } else {
            self.loading = None;
            self.error = Some(t!("library.error.connection_closed").into_owned());
        }
    }

    fn reset_page(&mut self, cx: &mut Context<Client>) {
        self.connection.cancel_load();
        self.cancel_playlist_move();
        self.loading = None;
        self.filter_progress = None;
        self.visible = 0..0;
        self.rows_scroll = Default::default();
        self.disc_scroll = VirtualListScrollHandle::new();
        if self.showing_saved() {
            self.ensure_shelf(self.sidebar_tab);
            self.page = self.shelves[self.sidebar_tab.index()].page.clone();
            self.sync_saved_status();
            self.sync_page_saved_items();
            self.request_artwork(cx);
            return;
        }
        self.page = Default::default();
        self.sync_page_saved_items();
        if !matches!(self.navigation.location, Location::Filter { .. }) {
            self.request_artwork(cx);
        }
        self.load(0);
    }

    fn restore_list(&mut self, list: SavedList, cx: &mut Context<Client>) {
        self.connection.cancel_load();
        self.cancel_playlist_move();
        self.loading = None;
        self.requested_offset = 0;
        self.filter_progress = None;
        self.error = None;
        self.page = list.page;
        self.rows_scroll = list.scroll;
        self.visible = list.visible;
        if self.showing_saved() {
            self.shelves[self.sidebar_tab.index()].append_missing(&mut self.page);
            self.sync_saved_status();
        }
        self.sync_page_saved_items();
        self.request_artwork(cx);
    }

    pub(in crate::app) fn reload_after_auth(&mut self, cx: &mut Context<Client>) {
        self.catalog_lookup = None;
        self.navigation.discard_lists();
        self.shelves = Default::default();
        self.saved.clear();
        self.playlist_edit.clear();
        self.playlist_dialog = None;
        self.song_menu = Default::default();
        self.mutation_worker.invalidate();
        self.connection.invalidate_cache();
        self.shelf_connection.invalidate_cache();
        self.ensure_shelf(self.sidebar_tab);
        self.reset_page(cx);
    }
}

impl Client {
    pub(in crate::app) fn navigate_library(
        &mut self,
        location: Location,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.library.navigation.visit(location);
        self.load_library_location(window, cx);
    }

    fn list_layout(&self, window: &Window) -> ListLayout {
        ListLayout {
            width: crate::appearance::layout_width(window) - self.sidebar_widths(window).total(),
            height: window.viewport_size().height,
            rem: window.rem_size(),
            table: self.library.table_view,
        }
    }

    fn load_library_location(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cursor.cancel_song_selection();
        if !self.library.pending_page() && self.library.filter_progress.is_none() {
            let layout = self.list_layout(window);
            let library = &mut self.library;
            library.navigation.save_list(
                &mut library.page,
                &mut library.rows_scroll,
                &mut library.visible,
                self.cursor.last(Section::Main),
                layout,
            );
        }
        self.restore_library_input(window, cx);
        self.library.reset_page(cx);
        cx.notify();
    }

    pub(in crate::app) fn library_history(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if forward {
            if self.library.navigation.forward() {
                self.load_library_location(window, cx);
            }
            return;
        }
        let Some(previous) = self.library.navigation.back() else {
            return;
        };
        self.apply_previous_page(previous, window, cx);
    }

    pub(super) fn apply_previous_page(
        &mut self,
        previous: PreviousPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.restore_library_input(window, cx);
        match previous {
            PreviousPage::Reload => self.library.reset_page(cx),
            PreviousPage::List(list) => {
                list.restore_scroll(self.list_layout(window), self.columns(window));
                self.cursor.remember(Target::Item(list.selected));
                self.library.restore_list(list, cx);
            }
        }
        cx.notify();
    }

    fn restore_library_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.library.search_delay = None;
        self.library.catalog_lookup = None;
        let location = self.library.navigation.location.clone();
        let tab = match location.source() {
            Location::Albums => Some(super::LibraryTab::Albums),
            Location::Playlists | Location::LikedSongs => Some(super::LibraryTab::Playlists),
            _ => None,
        };
        if let Some(tab) = tab {
            self.library.select_shelf(tab);
        }
        if let Some(query) = location.query() {
            let placeholder = match location.source() {
                Location::Artist {
                    section: crate::integration::catalog::ArtistSection::Tracks,
                    ..
                } => t!("library.search_placeholder.detail"),
                Location::Artist { .. } => t!("library.search_placeholder.releases"),
                Location::Albums => t!("library.search_placeholder.albums"),
                Location::Playlists => t!("library.search_placeholder.playlists"),
                Location::LikedSongs => t!("library.search_placeholder.liked_songs"),
                Location::Detail(_) => t!("library.search_placeholder.detail"),
                _ => t!("library.search_placeholder.spotify"),
            }
            .into_owned();
            self.library.search_input.update(cx, |input, cx| {
                input.set_placeholder(placeholder, window, cx);
                input.set_value(query.to_owned(), window, cx);
            });
        } else {
            self.focus.focus(window, cx);
        }
    }

    pub(in crate::app) fn explore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.library.navigation.location, Location::Search { .. }) {
            self.navigate_library(
                Location::Search {
                    query: String::new(),
                    kind: SearchKind::All,
                },
                window,
                cx,
            );
        }
        self.library.search_input.focus_handle(cx).focus(window, cx);
    }

    pub(in crate::app) fn open_library_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.library.navigation.location.is_search() {
            self.library.navigation.visit(Location::Filter {
                source: Box::new(self.library.navigation.location.clone()),
                query: String::new(),
            });
            self.restore_library_input(window, cx);
            cx.notify();
        }
        self.library.search_input.focus_handle(cx).focus(window, cx);
    }

    fn schedule_library_search(&mut self, cx: &mut Context<Self>) {
        self.library.search_delay = None;
        let Some(query) = self.library.navigation.location.query() else {
            return;
        };
        let value = self.library.search_input.read(cx).value();
        if value.trim() == query {
            return;
        }
        if value.trim().is_empty() {
            self.submit_library_search(cx);
            return;
        }
        self.library.search_delay = Some(cx.spawn(async move |client, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(500))
                .await;
            let _ = client.update(cx, |client, cx| client.submit_library_search(cx));
        }));
    }

    pub(super) fn submit_library_search(&mut self, cx: &mut Context<Self>) {
        let query = self.library.search_input.read(cx).value().trim().to_owned();
        if self.library.navigation.set_query(query) {
            self.library.catalog_lookup = None;
            self.library.reset_page(cx);
            cx.notify();
        }
    }

    pub(in crate::app) fn open_playing_album(
        &mut self,
        album: Collection,
        uri: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.library.action_error = None;
        if !album.id.is_empty() {
            self.navigate_library(Location::Detail(album), window, cx);
            return;
        }
        self.lookup_library(
            crate::integration::catalog::Lookup::TrackAlbum(uri),
            window,
            cx,
        );
    }

    pub(in crate::app) fn lookup_library(
        &mut self,
        lookup: crate::integration::catalog::Lookup,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.library.action_error = None;
        let task = cx.background_spawn(async move { lookup.resolve() });
        self.library.catalog_lookup = Some(cx.spawn_in(window, async move |client, cx| {
            let result = task.await;
            let _ = client.update_in(cx, |client, window, cx| {
                client.library.catalog_lookup = None;
                match result {
                    Ok(location) => client.navigate_library(location, window, cx),
                    Err(error) => {
                        client.library.action_error = Some(error.to_string());
                        cx.notify();
                    }
                }
            });
        }));
        cx.notify();
    }
}

impl Client {
    pub(in crate::app) fn apply_library_preferences(
        &mut self,
        preferences: &crate::config::Library,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.library.table_view = preferences.view_mode == crate::config::ViewMode::Table;
        self.library.rows_scroll = Default::default();
        let tab = super::LibraryTab::from(preferences.selected_tab);
        if self.library.sidebar_tab != tab {
            self.navigate_library(tab.location(), window, cx);
        }
    }
}
