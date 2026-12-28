use crate::{
    app::cursor::Target,
    integration::catalog::{Item, Location, Page},
};
use gpui::{Pixels, ScrollStrategy, UniformListScrollHandle};
use std::ops::Range;

pub(super) struct HistoryEntry {
    location: Location,
    page: PreviousPage,
}

impl HistoryEntry {
    fn is_saved_tab(&self, tab: &Location) -> bool {
        self.location.source() == tab && self.location.query().is_none_or(str::is_empty)
    }
}

pub(super) enum PreviousPage {
    Reload,
    List(SavedList),
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct ListLayout {
    pub width: f32,
    pub height: Pixels,
    pub rem: Pixels,
    pub table: bool,
}

pub(super) struct SavedList {
    pub page: Page,
    pub scroll: UniformListScrollHandle,
    pub visible: Range<usize>,
    pub selected: usize,
    pub pinned: bool,
    layout: ListLayout,
}

impl SavedList {
    pub fn page_selected(&self) -> Option<usize> {
        self.selected.checked_sub(usize::from(self.pinned))
    }

    pub fn restore_scroll(&self, layout: ListLayout, columns: usize) {
        let visible = self
            .page_selected()
            .is_some_and(|index| self.visible.contains(&index));
        if layout != self.layout || !visible {
            self.scroll
                .scroll_to_item(self.selected / columns, ScrollStrategy::Nearest);
        }
    }
}

#[derive(Default)]
pub(super) struct Navigation {
    pub location: Location,
    pub back: Vec<HistoryEntry>,
    pub forward: Vec<Location>,
}

impl Navigation {
    pub fn set_query(&mut self, value: String) -> bool {
        match &mut self.location {
            Location::Filter { query, .. } | Location::Search { query, .. } if *query != value => {
                *query = value;
                self.forward.clear();
                true
            }
            _ => false,
        }
    }

    pub fn visit(&mut self, location: Location) {
        if self.location != location {
            self.push(location);
            self.forward.clear();
        }
    }

    fn push(&mut self, location: Location) {
        if self.back.len() == 32 {
            self.back.remove(0);
        }
        self.back.push(HistoryEntry {
            location: std::mem::replace(&mut self.location, location),
            page: PreviousPage::Reload,
        });
    }

    pub fn save_list(
        &mut self,
        page: &mut Page,
        scroll: &mut UniformListScrollHandle,
        visible: &mut Range<usize>,
        cursor: Option<Target>,
        layout: ListLayout,
    ) {
        let pinned = self
            .back
            .last()
            .is_some_and(|entry| entry.is_saved_tab(&Location::Playlists));
        let offset = usize::from(pinned);
        let selected = match &self.location {
            Location::LikedSongs if pinned => 0,
            Location::Artist { artist, .. } => {
                let Some(index) = page.items.iter().position(
                    |item| matches!(item, Item::Artist(candidate) if candidate.id == artist.id),
                ) else {
                    return;
                };
                index
            }
            Location::Detail(opened) => {
                let matches = |item: &Item| matches!(item, Item::Collection(c) if c.kind == opened.kind && c.id == opened.id);
                match cursor {
                    Some(Target::Item(index))
                        if index
                            .checked_sub(offset)
                            .and_then(|i| page.items.get(i))
                            .is_some_and(matches) =>
                    {
                        index
                    }
                    _ => match page.items.iter().position(matches) {
                        Some(index) => index + offset,
                        None => return,
                    },
                }
            }
            _ => return,
        };
        self.discard_lists();
        if let Some(entry) = self.back.last_mut() {
            entry.page = PreviousPage::List(SavedList {
                page: std::mem::take(page),
                scroll: std::mem::take(scroll),
                visible: std::mem::take(visible),
                selected,
                pinned,
                layout,
            });
        }
    }

    pub fn saved_list(&self, location: &Location) -> Option<&SavedList> {
        self.back.iter().find_map(|entry| match &entry.page {
            PreviousPage::List(list) if entry.is_saved_tab(location) => Some(list),
            _ => None,
        })
    }

    pub fn refresh_list(&mut self, location: &Location, page: &Page) {
        for entry in &mut self.back {
            if entry.is_saved_tab(location)
                && let PreviousPage::List(list) = &mut entry.page
            {
                let offset = usize::from(list.pinned);
                if list.pinned && list.selected == 0 {
                    list.page = page.clone();
                } else if let Some(selected) = list
                    .page_selected()
                    .and_then(|index| super::refresh::remap(&list.page, index, page))
                {
                    list.selected = selected + offset;
                    list.page = page.clone();
                } else {
                    entry.page = PreviousPage::Reload;
                }
            }
        }
    }

    pub fn discard_lists(&mut self) {
        for entry in &mut self.back {
            entry.page = PreviousPage::Reload;
        }
    }

    pub fn update_playlist_details(
        &mut self,
        playlist_id: &str,
        name: &str,
        description: Option<&str>,
        public: Option<bool>,
    ) {
        update_location_details(&mut self.location, playlist_id, name, description, public);
        for entry in &mut self.back {
            update_location_details(&mut entry.location, playlist_id, name, description, public);
            if let PreviousPage::List(list) = &mut entry.page {
                for item in &mut list.page.items {
                    if let Item::Collection(collection) = item
                        && collection.id == playlist_id
                    {
                        apply_collection_details(collection, name, description, public);
                    }
                }
            }
        }
        for location in &mut self.forward {
            update_location_details(location, playlist_id, name, description, public);
        }
    }

    pub fn leave_deleted_playlist(&mut self, playlist_id: &str) -> Option<PreviousPage> {
        self.back
            .retain(|entry| !is_playlist_detail(&entry.location, playlist_id));
        self.forward
            .retain(|location| !is_playlist_detail(location, playlist_id));
        if !is_playlist_detail(&self.location, playlist_id) {
            return None;
        }
        if self
            .back
            .last()
            .is_some_and(|entry| entry.is_saved_tab(&Location::Playlists))
            && let Some(entry) = self.back.pop()
        {
            self.location = entry.location;
            return Some(entry.page);
        }
        self.location = Location::Playlists;
        Some(PreviousPage::Reload)
    }

    pub fn back(&mut self) -> Option<PreviousPage> {
        let entry = self.back.pop()?;
        self.forward
            .push(std::mem::replace(&mut self.location, entry.location));
        Some(entry.page)
    }

    pub fn forward(&mut self) -> bool {
        let Some(location) = self.forward.pop() else {
            return false;
        };
        self.push(location);
        true
    }
}

fn update_location_details(
    location: &mut Location,
    playlist_id: &str,
    name: &str,
    description: Option<&str>,
    public: Option<bool>,
) {
    match location {
        Location::Detail(collection) if collection.id == playlist_id => {
            apply_collection_details(collection, name, description, public);
        }
        Location::Filter { source, .. } => {
            update_location_details(source, playlist_id, name, description, public);
        }
        _ => {}
    }
}

fn apply_collection_details(
    collection: &mut crate::integration::catalog::Collection,
    name: &str,
    description: Option<&str>,
    public: Option<bool>,
) {
    collection.title = name.to_owned();
    collection.description = description.map(str::to_owned);
    if let Some(public) = public {
        collection.public = Some(public);
    }
}

fn is_playlist_detail(location: &Location, playlist_id: &str) -> bool {
    matches!(
        location.source(),
        Location::Detail(collection)
            if collection.kind == crate::integration::catalog::CollectionKind::Playlist
                && collection.id == playlist_id
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integration::catalog::{Collection, CollectionKind, SearchKind};
    use gpui::{point, px};

    fn album(index: usize) -> Collection {
        Collection {
            id: index.to_string(),
            kind: CollectionKind::Album,
            title: format!("Album {index}"),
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
        }
    }

    fn albums() -> Page {
        Page {
            items: (0..90).map(|i| Item::Collection(album(i))).collect(),
            offset: 0,
            total: 120,
            next: Some(90),
            ..Default::default()
        }
    }

    fn layout(table: bool) -> ListLayout {
        ListLayout {
            width: 820.,
            height: px(720.),
            rem: px(16.),
            table,
        }
    }

    #[test]
    fn back_restores_the_opened_album_and_exact_scroll_across_loaded_pages() {
        for table in [false, true] {
            let mut history = Navigation::default();
            let mut page = albums();
            let mut scroll = UniformListScrollHandle::new();
            let offset = point(px(0.), px(-3124.5));
            scroll.0.borrow().base_handle.set_offset(offset);
            history.visit(Location::Detail(album(73)));
            for cursor in [
                Some(Target::Item(73)),
                Some(Target::Forward),
                Some(Target::Item(5)),
            ] {
                let mut visible = 65..80;
                history.save_list(&mut page, &mut scroll, &mut visible, cursor, layout(table));
                assert!(page.items.is_empty());
                let Some(PreviousPage::List(list)) = history.back() else {
                    panic!("back should resume the list without reloading");
                };
                assert_eq!(history.location, Location::Albums);
                list.restore_scroll(layout(table), if table { 1 } else { 5 });
                assert_eq!(list.selected, 73);
                assert_eq!(list.page.items[list.selected].title(), "Album 73");
                assert_eq!(list.visible, 65..80);
                assert_eq!(list.page.next, Some(90));
                assert_eq!(list.scroll.0.borrow().base_handle.offset(), offset);
                assert!(list.scroll.0.borrow().deferred_scroll_to_item.is_none());
                assert!(history.forward());
                assert_eq!(history.location, Location::Detail(album(73)));
                page = list.page;
                scroll = list.scroll;
            }
        }
    }

    #[test]
    fn back_tracks_the_opened_id_when_the_shelf_changes_during_details() {
        let mut history = Navigation::default();
        let mut page = albums();
        history.visit(Location::Detail(album(73)));
        history.save_list(
            &mut page,
            &mut UniformListScrollHandle::new(),
            &mut (70..75),
            Some(Target::Item(73)),
            layout(false),
        );
        let mut fresh = albums();
        fresh.items.insert(0, Item::Collection(album(120)));
        fresh.total += 1;
        fresh.next = Some(91);
        history.refresh_list(&Location::Playlists, &Page::default());
        history.refresh_list(&Location::Albums, &fresh);
        assert_eq!(history.saved_list(&Location::Albums).unwrap().selected, 74);
        assert_eq!(history.location, Location::Detail(album(73)));
        fresh.items.remove(74);
        fresh.total -= 1;
        fresh.next = Some(90);
        history.refresh_list(&Location::Albums, &fresh);
        let Some(PreviousPage::List(list)) = history.back() else {
            panic!("expected the refreshed list");
        };
        assert_eq!(list.page.items[list.selected].title(), "Album 74");
        assert_eq!(list.visible, 70..75);
        assert_eq!(list.page.next, Some(90));
    }

    #[test]
    fn a_changed_layout_reveals_the_selected_album_in_its_new_row() {
        let list = SavedList {
            page: albums(),
            scroll: UniformListScrollHandle::new(),
            visible: 65..80,
            selected: 73,
            pinned: false,
            layout: layout(false),
        };
        let narrower = ListLayout {
            width: 500.,
            ..layout(false)
        };
        for (layout, columns, row) in [(narrower, 3, 24), (layout(true), 1, 73)] {
            list.restore_scroll(layout, columns);
            let request = list
                .scroll
                .0
                .borrow_mut()
                .deferred_scroll_to_item
                .take()
                .unwrap();
            assert_eq!(request.item_index, row);
            assert_eq!(request.strategy, ScrollStrategy::Nearest);
        }
    }

    #[test]
    fn unrelated_collections_and_authentication_changes_force_a_reload() {
        let mut playlist = album(73);
        playlist.kind = CollectionKind::Playlist;
        let mut history = Navigation::default();
        let mut page = albums();
        let mut scroll = UniformListScrollHandle::new();
        for (opened, saved) in [(playlist, false), (album(73), true)] {
            history.visit(Location::Detail(opened));
            history.save_list(
                &mut page,
                &mut scroll,
                &mut (65..80),
                Some(Target::Item(73)),
                layout(false),
            );
            assert_eq!(page.items.is_empty(), saved);
            if saved {
                history.discard_lists();
            }
            assert!(matches!(history.back(), Some(PreviousPage::Reload)));
        }
    }

    #[test]
    fn artist_navigation_restores_results_then_release_selection() {
        use crate::integration::catalog::{Artist, ArtistSection};
        let artist = Artist {
            id: "artist".into(),
            name: "Artist".into(),
            artwork_url: None,
        };
        let search = Location::Search {
            query: "Artist".into(),
            kind: SearchKind::Artists,
        };
        let mut history = Navigation {
            location: search.clone(),
            ..Default::default()
        };
        let mut results = Page {
            items: vec![Item::Artist(artist.clone())],
            total: 1,
            ..Default::default()
        };
        history.visit(artist.clone().location());
        history.save_list(
            &mut results,
            &mut UniformListScrollHandle::new(),
            &mut (0..1),
            None,
            layout(false),
        );
        let Some(PreviousPage::List(list)) = history.back() else {
            panic!()
        };
        assert_eq!(history.location, search);
        assert_eq!(list.selected, 0);
        assert!(history.forward());
        let singles = Location::Artist {
            artist,
            section: ArtistSection::Singles,
        };
        history.visit(singles.clone());
        history.visit(Location::Detail(album(31)));
        history.save_list(
            &mut albums(),
            &mut UniformListScrollHandle::new(),
            &mut (28..36),
            Some(Target::Item(31)),
            layout(false),
        );
        let Some(PreviousPage::List(list)) = history.back() else {
            panic!()
        };
        assert_eq!(history.location, singles);
        assert_eq!(list.selected, 31);
        assert_eq!(list.visible, 28..36);
    }

    #[test]
    fn history_restores_search_and_discards_abandoned_forward_path() {
        let mut history = Navigation::default();
        let search = Location::Search {
            query: "\u{d55c}\u{ae00} search \u{1f3b5}".into(),
            kind: SearchKind::Tracks,
        };
        history.visit(search.clone());
        history.visit(Location::Playlists);
        assert!(history.back().is_some());
        assert_eq!(history.location, search);
        assert!(history.forward());
        assert_eq!(history.location, Location::Playlists);
        assert!(history.back().is_some());
        history.visit(Location::Albums);
        assert!(!history.forward());
    }

    #[test]
    fn editing_a_filter_preserves_its_scope_and_single_back_step() {
        let mut history = Navigation::default();
        history.visit(Location::Filter {
            source: Box::new(Location::Albums),
            query: String::new(),
        });
        assert!(history.set_query("a".into()));
        assert!(history.set_query("album".into()));
        assert!(!history.set_query("album".into()));
        assert!(history.back().is_some());
        assert_eq!(history.location, Location::Albums);
        assert!(history.forward());
        assert_eq!(history.location.query(), Some("album"));
        assert_eq!(history.location.source(), &Location::Albums);
    }

    #[test]
    fn playlists_back_from_liked_songs_restores_pinned_first_item() {
        let mut history = Navigation {
            location: Location::Playlists,
            ..Default::default()
        };
        let mut page = albums();
        let mut scroll = UniformListScrollHandle::new();
        history.visit(Location::LikedSongs);
        history.save_list(
            &mut page,
            &mut scroll,
            &mut (0..10),
            Some(Target::Item(0)),
            layout(true),
        );
        let Some(PreviousPage::List(list)) = history.back() else {
            panic!("expected saved playlists list when returning from liked songs");
        };
        assert_eq!(history.location, Location::Playlists);
        assert!(list.pinned);
        assert_eq!(list.selected, 0);
        assert_eq!(list.page_selected(), None);
    }

    #[test]
    fn updating_playlist_details_syncs_current_history_and_saved_list() {
        let mut playlist = album(7);
        playlist.kind = CollectionKind::Playlist;
        playlist.title = "Old Name".into();
        playlist.description = Some("Old desc".into());
        playlist.public = Some(false);

        let mut history = Navigation {
            location: Location::Playlists,
            ..Default::default()
        };
        let mut page = Page {
            items: vec![Item::Collection(playlist.clone())],
            offset: 0,
            total: 1,
            next: None,
            ..Default::default()
        };
        history.visit(Location::Detail(playlist.clone()));
        history.save_list(
            &mut page,
            &mut UniformListScrollHandle::new(),
            &mut (0..1),
            Some(Target::Item(1)),
            layout(false),
        );

        history.update_playlist_details("7", "New Name", Some("Updated"), Some(true));
        let Location::Detail(current) = &history.location else {
            panic!("expected playlist detail location");
        };
        assert_eq!(current.title, "New Name");
        assert_eq!(current.description.as_deref(), Some("Updated"));
        assert_eq!(current.public, Some(true));

        let Some(PreviousPage::List(saved)) = history.back() else {
            panic!("expected saved list");
        };
        let Item::Collection(listed) = &saved.page.items[0] else {
            panic!("expected playlist item");
        };
        assert_eq!(listed.title, "New Name");
        assert_eq!(listed.description.as_deref(), Some("Updated"));
        assert_eq!(listed.public, Some(true));

        assert!(history.forward());
        let Location::Detail(forward) = &history.location else {
            panic!("expected forward playlist detail");
        };
        assert_eq!(forward.title, "New Name");
        assert_eq!(forward.description.as_deref(), Some("Updated"));
        assert_eq!(forward.public, Some(true));
    }

    #[test]
    fn leaving_deleted_playlist_prunes_history_and_returns_to_playlists() {
        let mut playlist = album(9);
        playlist.kind = CollectionKind::Playlist;
        let mut other = album(10);
        other.kind = CollectionKind::Playlist;

        let mut history = Navigation {
            location: Location::Playlists,
            ..Default::default()
        };
        let mut page = Page {
            items: vec![
                Item::Collection(playlist.clone()),
                Item::Collection(other.clone()),
            ],
            offset: 0,
            total: 2,
            next: None,
            ..Default::default()
        };
        history.visit(Location::Detail(playlist.clone()));
        history.save_list(
            &mut page,
            &mut UniformListScrollHandle::new(),
            &mut (0..2),
            Some(Target::Item(1)),
            layout(false),
        );
        history.visit(Location::Detail(other.clone()));
        assert!(history.back().is_some());

        let result = history.leave_deleted_playlist("9");
        assert!(matches!(result, Some(PreviousPage::List(_))));
        assert_eq!(history.location, Location::Playlists);
        assert!(history.back.is_empty());
        assert_eq!(history.forward, vec![Location::Detail(other)]);
    }
}
