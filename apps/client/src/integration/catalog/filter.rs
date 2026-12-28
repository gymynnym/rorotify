use super::{Item, Location, Page};
use anyhow::{Result, ensure};
use rust_i18n::t;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct CatalogCache {
    source: Option<Location>,
    pages: BTreeMap<usize, Page>,
}

impl CatalogCache {
    pub fn load(
        &mut self,
        location: &Location,
        offset: usize,
        refresh: bool,
        mut fetch: impl FnMut(&Location, usize) -> Result<Page>,
        cancelled: impl Fn() -> bool,
        mut progress: impl FnMut(Page, usize, usize),
    ) -> Result<Page> {
        if matches!(location, Location::Search { .. }) {
            return fetch(location, offset);
        }
        let source = location.source();
        if refresh || self.source.as_ref() != Some(source) {
            self.pages.clear();
            self.source = Some(source.clone());
        }
        let query = location.query().unwrap_or_default().trim().to_lowercase();
        if query.is_empty() {
            if let Some(page) = self.pages.get(&offset) {
                return Ok(page.clone());
            }
            let mut page = fetch(source, offset)?;
            if offset == 0
                && source.is_album()
                && !page.multi_disc
                && let Some(size) = page.next.filter(|size| *size > 0 && *size < page.total)
                && !cancelled()
            {
                let last = (page.total - 1) / size * size;
                if let Ok(tail) = fetch(source, last)
                    && tail.offset == last
                    && tail.total == page.total
                {
                    page.multi_disc = tail.multi_disc;
                    self.pages.insert(last, tail);
                }
            }
            self.pages.insert(offset, page.clone());
            return Ok(page);
        }

        let mut multi_disc = false;
        let mut start = 0;
        let mut total = None;
        let limit = if source.is_tracks() { 50 } else { 30 };
        let mut matches = Vec::new();
        loop {
            ensure!(
                !cancelled(),
                "{}",
                t!("integration.catalog.filter_cancelled")
            );
            if let std::collections::btree_map::Entry::Vacant(slot) = self.pages.entry(start) {
                slot.insert(fetch(source, start)?);
            }
            let page = &self.pages[&start];
            ensure!(
                page.offset == start && total.is_none_or(|n| n == page.total),
                "{}",
                t!("integration.catalog.list_changed")
            );
            total = Some(page.total);
            multi_disc |= page.multi_disc;
            matches.extend(
                page.items
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| matches_query(item, &query))
                    .map(|(index, _)| (start, index)),
            );
            let Some(next) = page.next else { break };
            ensure!(
                next > start && next < page.total,
                "{}",
                t!("integration.catalog.invalid_next_page")
            );
            if !self.pages.contains_key(&next) {
                progress(
                    Page {
                        multi_disc,
                        items: self.results(&matches, offset, limit),
                        offset,
                        total: matches.len(),
                        ..Default::default()
                    },
                    next,
                    page.total,
                );
            }
            start = next;
        }
        let total = matches.len();
        let offset = offset.min(total.saturating_sub(1) / limit * limit);
        Ok(Page {
            multi_disc,
            items: self.results(&matches, offset, limit),
            offset,
            total,
            next: (offset + limit < total).then_some(offset + limit),
        })
    }

    fn results(&self, matches: &[(usize, usize)], offset: usize, limit: usize) -> Vec<Item> {
        matches
            .iter()
            .skip(offset)
            .take(limit)
            .map(|(start, index)| self.pages[start].items[*index].clone())
            .collect()
    }
}

fn matches_query(item: &Item, query: &str) -> bool {
    let album = match item {
        Item::Song(song) => song.track.album.as_str(),
        Item::Artist(_) | Item::Collection(_) => "",
    };
    let text = format!("{} {} {}", item.title(), item.subtitle(), album).to_lowercase();
    query.split_whitespace().all(|word| text.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integration::catalog::{Collection, CollectionKind, Song};
    use rorotify_core::Track;

    fn page(start: usize) -> Page {
        Page {
            items: (start..start + 2)
                .map(|index| {
                    Item::Song(Song {
                        artists: Default::default(),
                        track: Track {
                            title: format!("Track {index}"),
                            artist: "Artist".into(),
                            album: "Album".into(),
                            ..Default::default()
                        },
                        number: index + 1,
                        disc: 1,
                        unavailable: false,
                    })
                })
                .collect(),
            offset: start,
            total: 4,
            next: (start == 0).then_some(2),
            ..Default::default()
        }
    }

    fn detail(kind: CollectionKind) -> Location {
        Location::Detail(Collection {
            id: "id".into(),
            kind,
            title: "List".into(),
            artists: Default::default(),
            release_year: None,
            subtitle: String::new(),
            description: None,
            public: None,
            artwork_url: None,
            total: Some(4),
            owner_id: None,
            collaborative: false,
            snapshot_id: None,
        })
    }

    #[test]
    fn long_albums_reuse_the_last_page_to_identify_multiple_discs_before_scrolling() {
        let source = detail(CollectionKind::Album);
        let mut cache = CatalogCache::default();
        let mut offsets = Vec::new();
        let first = cache
            .load(
                &source,
                0,
                false,
                |_, offset| {
                    offsets.push(offset);
                    let mut result = page(offset);
                    result.multi_disc = offset == 2;
                    Ok(result)
                },
                || false,
                |_, _, _| {},
            )
            .unwrap();
        assert_eq!(offsets, [0, 2]);
        assert!(first.multi_disc);
        let last = cache
            .load(
                &source,
                2,
                false,
                |_, _| panic!("tail was already fetched"),
                || false,
                |_, _, _| {},
            )
            .unwrap();
        assert_eq!(last.offset, 2);
        let filtered = cache
            .load(
                &Location::Filter {
                    source: Box::new(source),
                    query: "Track 0".into(),
                },
                0,
                false,
                |_, _| panic!("expected cached results"),
                || false,
                |_, _, _| {},
            )
            .unwrap();
        assert!(filtered.multi_disc);
        assert_eq!(filtered.items.len(), 1);
    }

    #[test]
    fn a_failed_disc_probe_preserves_the_first_page_and_allows_retry() {
        let source = detail(CollectionKind::Album);
        let mut cache = CatalogCache::default();
        let first = cache
            .load(
                &source,
                0,
                false,
                |_, offset| {
                    if offset != 0 {
                        anyhow::bail!("offline")
                    }
                    Ok(page(0))
                },
                || false,
                |_, _, _| {},
            )
            .unwrap();
        assert_eq!(first.next, Some(2));
        assert!(!first.multi_disc);
        let tail = cache
            .load(
                &source,
                2,
                false,
                |_, offset| Ok(page(offset)),
                || false,
                |_, _, _| {},
            )
            .unwrap();
        assert_eq!(tail.offset, 2);
    }

    #[test]
    fn local_search_reuses_pages_and_preserves_track_numbers() {
        let source = detail(CollectionKind::Playlist);
        let mut cache = CatalogCache::default();
        cache
            .load(
                &source,
                0,
                false,
                |_, offset| Ok(page(offset)),
                || false,
                |_, _, _| {},
            )
            .unwrap();
        let filter = |query: &str| Location::Filter {
            source: Box::new(source.clone()),
            query: query.into(),
        };
        let mut progress = Vec::new();
        let result = cache
            .load(
                &filter("artist Track 3"),
                0,
                false,
                |location, offset| {
                    assert_eq!(location, &source);
                    assert_eq!(offset, 2);
                    Ok(page(offset))
                },
                || false,
                |page, read, total| progress.push((page.total, read, total)),
            )
            .unwrap();
        assert_eq!(progress, [(0, 2, 4)]);
        assert!(matches!(&result.items[..], [Item::Song(song)] if song.number == 4));
        let all = cache
            .load(
                &filter("ALBUM"),
                0,
                false,
                |_, _| panic!("refetched cached page"),
                || false,
                |_, _, _| {},
            )
            .unwrap();
        assert_eq!(all.total, 4);
        let cleared = cache
            .load(
                &filter(""),
                0,
                false,
                |_, _| panic!(),
                || false,
                |_, _, _| {},
            )
            .unwrap();
        assert_eq!(cleared.next, Some(2));
    }

    #[test]
    fn partial_results_arrive_before_cancellation_and_cached_pages_survive() {
        let mut cache = CatalogCache::default();
        let filter = Location::Filter {
            source: Box::new(Location::Albums),
            query: "Track".into(),
        };
        let cancelled = std::cell::Cell::new(false);
        let result = cache.load(
            &filter,
            0,
            false,
            |_, offset| {
                assert_eq!(offset, 0);
                Ok(page(offset))
            },
            || cancelled.get(),
            |partial, scanned, total| {
                assert_eq!((partial.items.len(), scanned, total), (2, 2, 4));
                cancelled.set(true);
            },
        );
        assert!(cancelled.get() && result.is_err());
        let original = cache
            .load(
                &Location::Albums,
                0,
                false,
                |_, _| panic!("refetched first page"),
                || false,
                |_, _, _| {},
            )
            .unwrap();
        assert_eq!(original.items.len(), 2);
    }

    #[test]
    fn changing_scope_and_refreshing_discard_cached_results() {
        let mut cache = CatalogCache::default();
        for (scope, refresh) in [
            (Location::Albums, false),
            (Location::Playlists, false),
            (Location::Playlists, true),
        ] {
            let mut calls = 0;
            cache
                .load(
                    &Location::Filter {
                        source: Box::new(scope.clone()),
                        query: "example".into(),
                    },
                    0,
                    refresh,
                    |location, offset| {
                        assert_eq!(location, &scope);
                        calls += 1;
                        Ok(page(offset))
                    },
                    || false,
                    |_, _, _| {},
                )
                .unwrap();
            assert_eq!(calls, 2);
        }
    }
}
