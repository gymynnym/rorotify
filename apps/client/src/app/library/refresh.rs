use super::{Library, LibraryTab, scrolling};
use crate::{
    app::{
        Client,
        cursor::{Section, Target},
    },
    integration::catalog::{Item, Page},
};
use gpui::{Context, ScrollStrategy, Window};
use rust_i18n::t;
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

const REFRESH_INTERVAL: Duration = Duration::from_secs(60);

pub(super) struct Shelf {
    pub page: Page,
    pub visible: std::ops::Range<usize>,
    pub scroll: gpui::UniformListScrollHandle,
    pub rows: crate::app::resize::RowHeightTracker,
    pub loading: Option<u64>,
    pub error: Option<String>,
    pub refresh: Option<Page>,
    last_check: Option<Instant>,
}

impl Default for Shelf {
    fn default() -> Self {
        Self {
            page: Page {
                next: Some(0),
                ..Default::default()
            },
            visible: 0..0,
            scroll: Default::default(),
            rows: Default::default(),
            loading: None,
            error: None,
            refresh: None,
            last_check: None,
        }
    }
}

fn item_key(item: &Item) -> Option<&str> {
    match item {
        Item::Collection(collection) if !collection.id.is_empty() => Some(&collection.id),
        Item::Song(song) if !song.track.uri.is_empty() => Some(&song.track.uri),
        _ => None,
    }
}

pub(super) fn remap(old: &Page, selected: usize, new: &Page) -> Option<usize> {
    let item = old.items.get(selected)?;
    let last = new.items.len().checked_sub(1)?;
    let locate = |item: &Item| {
        let key = item_key(item)?;
        new.items
            .iter()
            .position(|item| item_key(item) == Some(key))
    };
    locate(item)
        .or_else(|| old.items.get(selected + 1).and_then(locate))
        .or_else(|| {
            if old.next.is_some() && selected == old.items.len() - 1 {
                return None;
            }
            selected
                .checked_sub(1)
                .and_then(|previous| locate(&old.items[previous]))
        })
        .or(Some(selected.min(last)))
}

fn changed(current: &Page, page: &Page) -> bool {
    if page.offset != 0 && current.total != page.total {
        return true;
    }
    let mut incoming = HashSet::new();
    page.items
        .iter()
        .filter_map(item_key)
        .any(|key| !incoming.insert(key))
        || current
            .items
            .iter()
            .filter_map(item_key)
            .any(|key| incoming.contains(key))
}

impl Shelf {
    pub(super) fn append_missing(&self, page: &mut Page) {
        if let Some(items) = self.page.items.get(page.items.len()..) {
            page.items.extend_from_slice(items);
            page.total = self.page.total;
            page.next = self.page.next;
        } else {
            *page = self.page.clone();
        }
    }

    fn due(&self, now: Instant) -> bool {
        self.loading.is_none()
            && self
                .last_check
                .is_none_or(|last| now.duration_since(last) >= REFRESH_INTERVAL)
    }

    fn cancel(&mut self) {
        self.loading = None;
        self.refresh = None;
    }

    fn fail(&mut self, error: String) {
        self.cancel();
        self.error = Some(error);
    }

    fn receive(
        &mut self,
        request: u64,
        result: Result<Page, String>,
        selections: [Option<usize>; 3],
    ) -> Update {
        if self.loading != Some(request) {
            return Update::Ignore;
        }
        self.loading = None;
        match result.and_then(|page| self.merge(page, selections)) {
            Ok(update) => update,
            Err(error) => {
                self.fail(error);
                Update::Failed
            }
        }
    }

    fn merge(&mut self, page: Page, selections: [Option<usize>; 3]) -> Result<Update, String> {
        let refreshing = self.refresh.is_some();
        let target = self.refresh.as_mut().unwrap_or(&mut self.page);
        scrolling::validate_page(target.next, &page)?;
        if changed(target, &page) {
            if refreshing {
                return Err(t!("integration.catalog.list_changed").into_owned());
            }
            return Ok(Update::Restart);
        }
        target.items.extend(page.items);
        target.total = page.total;
        target.next = page.next;
        let Some(pending) = self.refresh.take() else {
            return Ok(Update::Appended);
        };
        let missing = |index| {
            self.page
                .items
                .get(index)
                .and_then(item_key)
                .is_some_and(|key| !pending.items.iter().any(|item| item_key(item) == Some(key)))
        };
        if pending.next.is_some()
            && (pending.items.len() < self.page.items.len()
                || selections.into_iter().flatten().any(missing))
        {
            self.refresh = Some(pending);
            Ok(Update::Continue)
        } else {
            Ok(Update::Replace(pending))
        }
    }
}

enum Update {
    Ignore,
    Failed,
    Restart,
    Continue,
    Appended,
    Replace(Page),
}

impl Library {
    pub(super) fn showing_saved(&self) -> bool {
        let location = &self.navigation.location;
        location.source() == &self.sidebar_tab.location()
            && location.query().is_none_or(str::is_empty)
    }

    pub(super) fn refreshing(&self) -> bool {
        self.shelves[self.sidebar_tab.index()].refresh.is_some()
    }

    pub(super) fn sync_saved_status(&mut self) {
        if self.showing_saved() {
            let shelf = &self.shelves[self.sidebar_tab.index()];
            self.loading = shelf.loading;
            self.error = shelf.error.clone();
            self.requested_offset = if shelf.error.is_some() {
                0
            } else {
                shelf.page.items.len()
            };
        }
    }

    pub(super) fn select_shelf(&mut self, tab: LibraryTab) {
        if self.sidebar_tab != tab {
            self.shelf_connection.cancel_load();
            self.shelves[self.sidebar_tab.index()].cancel();
            self.sidebar_tab = tab;
        }
        self.ensure_shelf(tab);
    }

    pub(super) fn ensure_shelf(&mut self, tab: LibraryTab) {
        if self.shelves[tab.index()].page.next == Some(0) {
            self.load_shelf(tab);
        }
    }

    pub(in crate::app) fn refresh_on_activation(&mut self) {
        if self.shelves[self.sidebar_tab.index()].due(Instant::now()) {
            self.refresh_saved();
        }
    }

    pub(super) fn refresh_albums_shelf(&mut self) {
        if self.sidebar_tab == LibraryTab::Albums {
            self.refresh_saved();
        } else {
            self.shelves[LibraryTab::Albums.index()] = Shelf::default();
        }
    }

    pub(super) fn remove_saved_album(&mut self, album_id: &str) {
        let shelf = &mut self.shelves[LibraryTab::Albums.index()];
        let before = shelf.page.items.len();
        shelf.page.items.retain(|item| {
            !matches!(
                item,
                Item::Collection(collection)
                    if collection.kind == crate::integration::catalog::CollectionKind::Album
                        && collection.id == album_id
            )
        });
        let removed = before.saturating_sub(shelf.page.items.len());
        shelf.page.total = shelf.page.total.saturating_sub(removed);
        let updated = shelf.page.clone();
        self.navigation
            .refresh_list(&crate::integration::catalog::Location::Albums, &updated);
        if self.navigation.location.source() == &crate::integration::catalog::Location::Albums {
            let before = self.page.items.len();
            self.page.items.retain(|item| {
                !matches!(
                    item,
                    Item::Collection(collection)
                        if collection.kind == crate::integration::catalog::CollectionKind::Album
                            && collection.id == album_id
                )
            });
            let removed = before.saturating_sub(self.page.items.len());
            self.page.total = self.page.total.saturating_sub(removed);
        }
    }

    pub(super) fn remove_followed_playlist(&mut self, playlist_id: &str) {
        let shelf = &mut self.shelves[LibraryTab::Playlists.index()];
        let before = shelf.page.items.len();
        shelf.page.items.retain(|item| {
            !matches!(
                item,
                Item::Collection(collection)
                    if collection.kind == crate::integration::catalog::CollectionKind::Playlist
                        && collection.id == playlist_id
            )
        });
        let removed = before.saturating_sub(shelf.page.items.len());
        shelf.page.total = shelf.page.total.saturating_sub(removed);
        let updated = shelf.page.clone();
        self.navigation
            .refresh_list(&crate::integration::catalog::Location::Playlists, &updated);
        if self.navigation.location.source() == &crate::integration::catalog::Location::Playlists {
            let before = self.page.items.len();
            self.page.items.retain(|item| {
                !matches!(
                    item,
                    Item::Collection(collection)
                        if collection.kind == crate::integration::catalog::CollectionKind::Playlist
                            && collection.id == playlist_id
                )
            });
            let removed = before.saturating_sub(self.page.items.len());
            self.page.total = self.page.total.saturating_sub(removed);
        }
        if let Some(cache) = &mut self.playlist_edit.playlists_cache {
            cache.retain(|collection| collection.id != playlist_id);
        }
    }

    pub(super) fn refresh_saved(&mut self) {
        if self.refreshing() {
            return;
        }
        let shelf = &mut self.shelves[self.sidebar_tab.index()];
        shelf.loading = None;
        shelf.refresh = Some(Page {
            next: Some(0),
            ..Default::default()
        });
        self.load_shelf(self.sidebar_tab);
    }

    pub(super) fn load_shelf(&mut self, tab: LibraryTab) {
        let shelf = &mut self.shelves[tab.index()];
        let Some(offset) = shelf.refresh.as_ref().unwrap_or(&shelf.page).next else {
            return;
        };
        if shelf.loading.is_some() || self.sidebar_tab != tab {
            return;
        }
        let id = self.next_request;
        self.next_request = self.next_request.wrapping_add(1);
        if offset == 0 {
            shelf.last_check = Some(Instant::now());
        }
        if self.shelf_connection.load(id, tab.location(), offset, true) {
            shelf.loading = Some(id);
            shelf.error = None;
        } else {
            shelf.fail(t!("library.error.shelf_connection_closed").into_owned());
        }
        self.sync_saved_status();
    }
}

impl Client {
    pub(super) fn apply_shelf(
        &mut self,
        request: u64,
        result: Result<Page, String>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let library = &mut self.library;
        let tab = library.sidebar_tab;
        let showing = library.showing_saved();
        let pinned_offset = usize::from(tab == LibraryTab::Playlists);
        let selections = [
            library
                .navigation
                .saved_list(&tab.location())
                .and_then(|list| list.page_selected()),
            match self.cursor.last(Section::Main) {
                Some(Target::Item(index)) if showing => index.checked_sub(pinned_offset),
                _ => None,
            },
            match self.cursor.last(Section::Library) {
                Some(Target::Saved(index)) => index.checked_sub(pinned_offset),
                _ => None,
            },
        ];
        let shelf = &mut library.shelves[tab.index()];
        match shelf.receive(request, result, selections) {
            Update::Ignore => return,
            Update::Failed => (),
            Update::Restart => return library.refresh_saved(),
            Update::Continue => return library.load_shelf(tab),
            Update::Appended => {
                if showing {
                    shelf.append_missing(&mut library.page);
                }
            }
            Update::Replace(page) => self.commit_saved(page, window),
        }
        self.library.sync_saved_status();
        if tab == LibraryTab::Albums {
            self.library.mark_saved_albums_from_shelf();
        } else {
            self.library.mark_followed_playlists_from_shelf();
            self.library.sync_playlists_cache_from_shelf();
        }
        self.library.request_artwork(cx);
    }

    fn commit_saved(&mut self, page: Page, window: &Window) {
        let columns = self.columns(window);
        let showing = self.library.showing_saved();
        let library = &mut self.library;
        let pinned = library.sidebar_has_liked_songs();
        let offset = usize::from(pinned);
        let shelf = &mut library.shelves[library.sidebar_tab.index()];
        if let Some(Target::Saved(old)) = self.cursor.last(Section::Library) {
            let selected = if pinned && old == 0 {
                Some(0)
            } else {
                old.checked_sub(offset)
                    .and_then(|idx| remap(&shelf.page, idx, &page))
                    .map(|idx| idx + offset)
            };
            self.cursor
                .replace_last(Section::Library, selected.map(Target::Saved));
            if let Some(index) = selected
                && let Some(old_page) = old.checked_sub(offset)
                && let Some(new_page) = index.checked_sub(offset)
                && shelf.visible.contains(&old_page)
                && !shelf.visible.contains(&new_page)
            {
                shelf.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
            }
        }
        if showing {
            if let Some(Target::Item(old)) = self.cursor.last(Section::Main) {
                let selected = if pinned && old == 0 {
                    Some(0)
                } else {
                    old.checked_sub(offset)
                        .and_then(|idx| remap(&library.page, idx, &page))
                        .map(|idx| idx + offset)
                };
                self.cursor
                    .replace_last(Section::Main, selected.map(Target::Item));
                if let Some(index) = selected
                    && let Some(old_page) = old.checked_sub(offset)
                    && let Some(new_page) = index.checked_sub(offset)
                    && library.visible.contains(&old_page)
                    && !library.visible.contains(&new_page)
                {
                    library
                        .rows_scroll
                        .scroll_to_item(index / columns, ScrollStrategy::Nearest);
                }
            }
            library.page = page.clone();
        }
        library
            .navigation
            .refresh_list(&library.sidebar_tab.location(), &page);
        library.saved_filter_stale = true;
        shelf.page = page;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integration::catalog::{Collection, CollectionKind};

    fn page(ids: &[&str], offset: usize, total: usize) -> Page {
        let end = offset + ids.len();
        Page {
            items: ids
                .iter()
                .map(|key| {
                    Item::Collection(Collection {
                        id: key.to_string(),
                        kind: CollectionKind::Playlist,
                        title: "Same title".into(),
                        artists: Default::default(),
                        release_year: None,
                        subtitle: String::new(),
                        description: None,
                        public: None,
                        artwork_url: None,
                        total: None,
                        owner_id: None,
                        collaborative: false,
                        snapshot_id: None,
                    })
                })
                .collect(),
            offset,
            total,
            next: (end < total).then_some(end),
            ..Default::default()
        }
    }

    #[test]
    fn selection_follows_ids_then_neighbors_or_clears() {
        let old = page(&["a", "b", "c"], 0, 3);
        assert_eq!(remap(&old, 1, &page(&["x", "a", "b", "c"], 0, 4)), Some(2));
        assert_eq!(remap(&old, 1, &page(&["b", "c", "a"], 0, 3)), Some(0));
        assert_eq!(remap(&old, 1, &page(&["a", "c"], 0, 2)), Some(1));
        assert_eq!(remap(&old, 1, &page(&["c", "x"], 0, 2)), Some(0));
        assert_eq!(remap(&old, 2, &page(&["a", "b"], 0, 2)), Some(1));
        assert_eq!(remap(&old, 0, &Page::default()), None);
        let partial = page(&["a", "b"], 0, 3);
        assert_eq!(remap(&partial, 1, &page(&["a", "c"], 0, 2)), Some(1));
    }

    #[test]
    fn refresh_crosses_page_boundary_without_exposing_partial_results() {
        for slot in 0..3 {
            let mut shelf = Shelf {
                page: page(&["a", "b"], 0, 4),
                refresh: Some(Shelf::default().page),
                loading: Some(1),
                ..Default::default()
            };
            let mut selection = [None; 3];
            selection[slot] = Some(1);
            assert!(matches!(
                shelf.receive(1, Ok(page(&["x", "a"], 0, 5)), selection),
                Update::Continue
            ));
            assert_eq!(item_key(&shelf.page.items[1]), Some("b"));
            shelf.loading = Some(2);
            let Update::Replace(new) = shelf.receive(2, Ok(page(&["b", "c"], 2, 5)), selection)
            else {
                panic!("expected an atomic refresh");
            };
            assert_eq!(remap(&shelf.page, 1, &new), Some(2));
            assert_eq!(new.next, Some(4));
        }
    }

    #[test]
    fn pagination_restarts_on_overlap_or_changed_total_and_keeps_old_page_on_failure() {
        for incoming in [page(&["b", "c"], 2, 4), page(&["d"], 2, 3)] {
            let mut shelf = Shelf {
                loading: Some(1),
                ..Default::default()
            };
            assert!(matches!(
                shelf.receive(1, Ok(page(&["a", "b"], 0, 4)), [None; 3]),
                Update::Appended
            ));
            shelf.loading = Some(2);
            assert!(matches!(
                shelf.receive(2, Ok(incoming), [None; 3]),
                Update::Restart
            ));
            shelf.refresh = Some(Shelf::default().page);
            shelf.loading = Some(3);
            assert!(matches!(
                shelf.receive(2, Ok(page(&["old"], 0, 1)), [None; 3]),
                Update::Ignore
            ));
            assert_eq!(shelf.loading, Some(3));
            assert!(matches!(
                shelf.receive(3, Err("offline".into()), [None; 3]),
                Update::Failed
            ));
            assert_eq!(shelf.page.next, Some(2));
            assert_eq!(shelf.page.items.len(), 2);
            assert!(shelf.refresh.is_none());
            assert_eq!(shelf.error.as_deref(), Some("offline"));
        }
    }

    #[test]
    fn invalid_offsets_and_repeated_changes_do_not_overwrite_the_last_good_page() {
        for incoming in [page(&["x", "a"], 0, 4), page(&["b", "c"], 2, 4)] {
            let mut shelf = Shelf {
                loading: Some(4),
                page: page(&["old"], 0, 1),
                refresh: Some(page(&["a", "b"], 0, 4)),
                ..Default::default()
            };
            assert!(matches!(
                shelf.receive(4, Ok(incoming), [None; 3]),
                Update::Failed
            ));
            assert_eq!(item_key(&shelf.page.items[0]), Some("old"));
            assert!(shelf.refresh.is_none());
        }
    }

    #[test]
    fn switching_tabs_discards_late_refreshes_and_back_includes_newly_loaded_rows() {
        let mut shelf = Shelf {
            loading: Some(8),
            page: page(&["a", "b", "c", "d"], 0, 6),
            refresh: Some(page(&["x", "a"], 0, 5)),
            ..Default::default()
        };
        shelf.cancel();
        assert!(matches!(
            shelf.receive(8, Ok(page(&["b", "c"], 2, 5)), [None; 3]),
            Update::Ignore
        ));
        assert!(shelf.refresh.is_none());
        let mut saved = page(&["a", "b"], 0, 6);
        shelf.append_missing(&mut saved);
        shelf.append_missing(&mut saved);
        assert_eq!(saved.next, Some(4));
        assert_eq!(
            saved.items.iter().filter_map(item_key).collect::<Vec<_>>(),
            ["a", "b", "c", "d"]
        );
    }

    #[test]
    fn activation_is_throttled_per_tab_and_skips_in_flight_requests() {
        let now = Instant::now();
        let mut shelf = Shelf {
            last_check: Some(now),
            ..Default::default()
        };
        assert!(!shelf.due(now));
        assert!(Shelf::default().due(now));
        assert!(shelf.due(now + REFRESH_INTERVAL));
        shelf.loading = Some(1);
        assert!(!shelf.due(now + REFRESH_INTERVAL));
    }
}
