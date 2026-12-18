use std::collections::{HashMap, HashSet};

use gpui::Context;
use rust_i18n::t;

use super::actions::ActionNotice;
use crate::{
    app::Client,
    integration::catalog::{Item, LibraryActionEvent, Location, is_valid_library_uri},
};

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

    pub(in crate::app) fn is_saved_busy(&self, uri: &str) -> bool {
        self.saved.is_busy(uri)
    }

    pub(super) fn sync_page_saved_tracks(&mut self) {
        if self.navigation.location.source() == &Location::LikedSongs {
            for item in &self.page.items {
                if let Item::Song(song) = item
                    && !song.unavailable
                {
                    self.saved.mark_known(song.track.uri.clone(), true);
                }
            }
            return;
        }
        let uris = self
            .saved
            .queue_unknown(self.page.items.iter().filter_map(|item| match item {
                Item::Song(song) if !song.unavailable => Some(song.track.uri.clone()),
                _ => None,
            }));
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
}

impl Client {
    pub(in crate::app) fn toggle_track_liked(&mut self, uri: String, cx: &mut Context<Self>) {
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
                        if !saved
                            && self.library.navigation.location.source() == &Location::LikedSongs
                        {
                            let before = self.library.page.items.len();
                            self.library.page.items.retain(
                                |item| !matches!(item, Item::Song(song) if song.track.uri == uri),
                            );
                            let removed = before.saturating_sub(self.library.page.items.len());
                            self.library.page.total =
                                self.library.page.total.saturating_sub(removed);
                        }
                        let message = if saved {
                            t!("library.liked_track")
                        } else {
                            t!("library.unliked_track")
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
}
