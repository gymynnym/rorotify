use std::collections::{HashMap, HashSet};

use gpui::{Context, Window};
use rust_i18n::t;

use super::{LibraryTab, actions::ActionNotice};
use crate::{
    app::Client,
    integration::catalog::{
        CollectionKind, Item, LibraryActionEvent, Location, is_valid_library_uri,
    },
};

pub(in crate::app) fn album_uri(id: &str) -> Option<String> {
    let uri = format!("spotify:album:{id}");
    is_valid_library_uri(&uri).then_some(uri)
}

pub(in crate::app) fn playlist_uri(id: &str) -> Option<String> {
    let uri = format!("spotify:playlist:{id}");
    is_valid_library_uri(&uri).then_some(uri)
}

#[derive(Default)]
pub(super) struct SavedState {
    items: HashMap<String, bool>,
    pending_checks: HashSet<String>,
    in_flight: HashMap<String, Option<bool>>,
}

impl SavedState {
    pub fn clear(&mut self) {
        self.items.clear();
        self.pending_checks.clear();
        self.in_flight.clear();
    }

    pub fn is_saved(&self, uri: &str) -> bool {
        self.items.get(uri).copied().unwrap_or(false)
    }

    pub fn is_busy(&self, uri: &str) -> bool {
        self.in_flight.contains_key(uri)
    }

    pub fn mark_known(&mut self, uri: impl Into<String>, saved: bool) {
        let uri = uri.into();
        if !self.in_flight.contains_key(&uri) {
            self.items.insert(uri, saved);
        }
    }

    pub fn queue_unknown<I>(&mut self, uris: I) -> Vec<String>
    where
        I: IntoIterator<Item = String>,
    {
        let mut batch = Vec::new();
        for uri in uris {
            if !is_valid_library_uri(&uri)
                || self.items.contains_key(&uri)
                || self.pending_checks.contains(&uri)
                || self.in_flight.contains_key(&uri)
            {
                continue;
            }
            self.pending_checks.insert(uri.clone());
            batch.push(uri);
        }
        batch
    }

    pub fn finish_check(&mut self, uris: &[String], results: Result<&[bool], ()>) {
        for uri in uris {
            self.pending_checks.remove(uri);
        }
        if let Ok(flags) = results {
            for (uri, &saved) in uris.iter().zip(flags.iter()) {
                if !self.in_flight.contains_key(uri) {
                    self.items.insert(uri.clone(), saved);
                }
            }
        }
    }

    pub fn begin_toggle(&mut self, uri: &str) -> Option<bool> {
        if !is_valid_library_uri(uri) || self.in_flight.contains_key(uri) {
            return None;
        }
        let previous = self.items.get(uri).copied();
        let next = !previous.unwrap_or(false);
        self.in_flight.insert(uri.to_owned(), previous);
        self.items.insert(uri.to_owned(), next);
        Some(next)
    }

    pub fn finish_toggle(&mut self, uri: &str, saved: bool, ok: bool) -> bool {
        let Some(previous) = self.in_flight.remove(uri) else {
            return false;
        };
        if ok {
            self.items.insert(uri.to_owned(), saved);
        } else if let Some(prior) = previous {
            self.items.insert(uri.to_owned(), prior);
        } else {
            self.items.remove(uri);
        }
        true
    }
}

impl super::Library {
    pub(in crate::app) fn is_track_liked(&self, uri: &str) -> bool {
        self.saved.is_saved(uri)
    }

    pub(in crate::app) fn is_album_saved(&self, album_id: &str) -> bool {
        album_uri(album_id).is_some_and(|uri| self.saved.is_saved(&uri))
    }

    pub(in crate::app) fn is_playlist_followed(&self, playlist_id: &str) -> bool {
        playlist_uri(playlist_id).is_some_and(|uri| self.saved.is_saved(&uri))
    }

    pub(in crate::app) fn is_saved_busy(&self, uri: &str) -> bool {
        self.saved.is_busy(uri)
    }

    pub(in crate::app) fn is_album_busy(&self, album_id: &str) -> bool {
        album_uri(album_id).is_some_and(|uri| self.saved.is_busy(&uri))
    }

    pub(in crate::app) fn is_playlist_busy(&self, playlist_id: &str) -> bool {
        playlist_uri(playlist_id).is_some_and(|uri| self.saved.is_busy(&uri))
    }

    pub(super) fn mark_saved_albums_from_shelf(&mut self) {
        let items = &self.shelves[LibraryTab::Albums.index()].page.items;
        for item in items {
            if let Item::Collection(collection) = item
                && collection.kind == CollectionKind::Album
                && let Some(uri) = album_uri(&collection.id)
            {
                self.saved.mark_known(uri, true);
            }
        }
    }

    pub(super) fn mark_followed_playlists_from_shelf(&mut self) {
        let items = &self.shelves[LibraryTab::Playlists.index()].page.items;
        for item in items {
            if let Item::Collection(collection) = item
                && collection.kind == CollectionKind::Playlist
                && let Some(uri) = playlist_uri(&collection.id)
            {
                self.saved.mark_known(uri, true);
            }
        }
    }

    pub(super) fn sync_page_saved_items(&mut self) {
        let mut to_check = Vec::new();
        match self.navigation.location.source() {
            Location::LikedSongs => {
                for item in &self.page.items {
                    if let Item::Song(song) = item
                        && !song.unavailable
                    {
                        self.saved.mark_known(song.track.uri.clone(), true);
                    }
                }
                return;
            }
            Location::Albums => {
                for item in &self.page.items {
                    if let Item::Collection(collection) = item
                        && collection.kind == CollectionKind::Album
                        && let Some(uri) = album_uri(&collection.id)
                    {
                        self.saved.mark_known(uri, true);
                    }
                }
                return;
            }
            Location::Playlists => {
                for item in &self.page.items {
                    if let Item::Collection(collection) = item
                        && collection.kind == CollectionKind::Playlist
                        && let Some(uri) = playlist_uri(&collection.id)
                    {
                        self.saved.mark_known(uri, true);
                    }
                }
                return;
            }
            Location::Detail(collection) if collection.kind == CollectionKind::Album => {
                if let Some(uri) = album_uri(&collection.id) {
                    to_check.push(uri);
                }
            }
            Location::Detail(collection) if collection.kind == CollectionKind::Playlist => {
                if let Some(uri) = playlist_uri(&collection.id) {
                    to_check.push(uri);
                }
            }
            _ => {}
        }
        to_check.extend(self.page.items.iter().filter_map(|item| match item {
            Item::Song(song) if !song.unavailable => Some(song.track.uri.clone()),
            _ => None,
        }));
        let uris = self.saved.queue_unknown(to_check);
        if !uris.is_empty() && !self.mutation_worker.check_saved(uris.clone()) {
            self.saved.finish_check(&uris, Err(()));
        }
    }

    pub(in crate::app) fn ensure_track_saved_status(&mut self, uri: Option<&str>) {
        let Some(uri) = uri else {
            return;
        };
        let uris = self.saved.queue_unknown([uri.to_owned()]);
        if !uris.is_empty() && !self.mutation_worker.check_saved(uris.clone()) {
            self.saved.finish_check(&uris, Err(()));
        }
    }

    pub(in crate::app) fn ensure_album_saved_status(&mut self, album_id: Option<&str>) {
        let Some(uri) = album_id.and_then(album_uri) else {
            return;
        };
        let uris = self.saved.queue_unknown([uri]);
        if !uris.is_empty() && !self.mutation_worker.check_saved(uris.clone()) {
            self.saved.finish_check(&uris, Err(()));
        }
    }
}

impl Client {
    pub(in crate::app) fn toggle_track_liked(&mut self, uri: String, cx: &mut Context<Self>) {
        self.toggle_library_item(uri, cx);
    }

    pub(in crate::app) fn toggle_album_saved(&mut self, album_id: String, cx: &mut Context<Self>) {
        let Some(uri) = album_uri(&album_id) else {
            return;
        };
        self.toggle_library_item(uri, cx);
    }

    pub(in crate::app) fn toggle_playlist_followed(
        &mut self,
        playlist_id: String,
        cx: &mut Context<Self>,
    ) {
        let Some(uri) = playlist_uri(&playlist_id) else {
            return;
        };
        self.toggle_library_item(uri, cx);
    }

    fn toggle_library_item(&mut self, uri: String, cx: &mut Context<Self>) {
        let Some(next) = self.library.saved.begin_toggle(&uri) else {
            return;
        };
        self.library.action_error = None;
        if !self.library.mutation_worker.set_saved(uri.clone(), next) {
            self.library.saved.finish_toggle(&uri, next, false);
            self.library.action_error = Some(t!("library.error.connection_closed").into_owned());
        }
        self.notify_playback(cx);
        cx.notify();
    }

    pub(super) fn apply_library_action_event(
        &mut self,
        event: LibraryActionEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            LibraryActionEvent::SavedChecked { uris, result } => {
                match result {
                    Ok(flags) => self.library.saved.finish_check(&uris, Ok(&flags)),
                    Err(_) => self.library.saved.finish_check(&uris, Err(())),
                }
                self.notify_playback(cx);
            }
            LibraryActionEvent::SavedUpdated { uri, saved, result } => {
                match result {
                    Ok(()) => {
                        self.library.saved.finish_toggle(&uri, saved, true);
                        self.library.action_error = None;
                        self.library.saved_filter_stale = true;
                        self.library.connection.invalidate_cache();
                        let message = if let Some(album_id) = uri.strip_prefix("spotify:album:") {
                            self.library.shelf_connection.invalidate_cache();
                            if saved {
                                self.library.refresh_albums_shelf();
                                t!("library.saved_album")
                            } else {
                                self.library.remove_saved_album(album_id);
                                t!("library.removed_album")
                            }
                        } else if let Some(playlist_id) = uri.strip_prefix("spotify:playlist:") {
                            self.library.shelf_connection.invalidate_cache();
                            self.library.playlist_edit.playlists_cache = None;
                            if saved {
                                self.library.refresh_playlists_shelf();
                                t!("library.followed_playlist")
                            } else {
                                self.library.remove_followed_playlist(playlist_id);
                                t!("library.unfollowed_playlist")
                            }
                        } else {
                            if !saved
                                && self.library.navigation.location.source()
                                    == &Location::LikedSongs
                            {
                                let before = self.library.page.items.len();
                                self.library.page.items.retain(|item| {
                                    !matches!(item, Item::Song(song) if song.track.uri == uri)
                                });
                                let removed = before.saturating_sub(self.library.page.items.len());
                                if removed > 0 {
                                    self.cursor.cancel_song_selection();
                                }
                                self.library.page.total =
                                    self.library.page.total.saturating_sub(removed);
                            }
                            if saved {
                                t!("library.liked_track")
                            } else {
                                t!("library.unliked_track")
                            }
                        }
                        .into_owned();
                        self.set_library_notice(ActionNotice::Success(message), true, cx);
                    }
                    Err(error) => {
                        self.library.saved.finish_toggle(&uri, saved, false);
                        self.library.action_error = Some(error);
                    }
                }
                self.notify_playback(cx);
            }
            other => self.apply_playlist_action_event(other, window, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optimistic_toggle_commits_on_success_and_rolls_back_on_error() {
        let mut saved = SavedState::default();
        let uri = format!("spotify:track:{}", "A".repeat(22));
        assert!(!saved.is_saved(&uri));

        assert_eq!(saved.begin_toggle(&uri), Some(true));
        assert!(saved.is_saved(&uri));
        assert!(saved.is_busy(&uri));
        assert_eq!(saved.begin_toggle(&uri), None);

        assert!(saved.finish_toggle(&uri, true, false));
        assert!(!saved.is_saved(&uri));
        assert!(!saved.is_busy(&uri));

        assert_eq!(saved.begin_toggle(&uri), Some(true));
        assert!(saved.finish_toggle(&uri, true, true));
        assert!(saved.is_saved(&uri));

        assert_eq!(saved.begin_toggle(&uri), Some(false));
        assert!(!saved.is_saved(&uri));
        assert!(saved.finish_toggle(&uri, false, false));
        assert!(saved.is_saved(&uri));
    }

    #[test]
    fn queue_unknown_deduplicates_and_ignores_invalid_or_in_flight_uris() {
        let mut saved = SavedState::default();
        let a = format!("spotify:track:{}", "A".repeat(22));
        let b = format!("spotify:track:{}", "B".repeat(22));
        let batch = saved.queue_unknown([a.clone(), a.clone(), "invalid".into(), b.clone()]);
        assert_eq!(batch, vec![a.clone(), b.clone()]);
        assert!(saved.queue_unknown([a.clone(), b.clone()]).is_empty());

        saved.finish_check(&batch, Ok(&[true, false]));
        assert!(saved.is_saved(&a));
        assert!(!saved.is_saved(&b));
        assert!(saved.queue_unknown([a, b]).is_empty());
    }

    #[test]
    fn album_uri_validates_spotify_album_ids() {
        let id = "1".repeat(22);
        assert_eq!(
            album_uri(&id).as_deref(),
            Some(format!("spotify:album:{id}").as_str())
        );
        assert_eq!(album_uri(""), None);
        assert_eq!(album_uri("short"), None);
    }

    #[test]
    fn playlist_uri_validates_spotify_playlist_ids() {
        let id = "P".repeat(22);
        assert_eq!(
            playlist_uri(&id).as_deref(),
            Some(format!("spotify:playlist:{id}").as_str())
        );
        assert_eq!(playlist_uri(""), None);
        assert_eq!(playlist_uri("short"), None);
    }
}
