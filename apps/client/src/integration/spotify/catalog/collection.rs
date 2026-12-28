use anyhow::{Result, ensure};
use rust_i18n::t;

use super::Spotify;
use crate::integration::catalog::{CollectionTracks, Item, Location, Page};

impl Spotify {
    pub fn collection(
        &mut self,
        location: &Location,
        cancelled: impl Fn() -> bool,
    ) -> Result<CollectionTracks> {
        collect_tracks(|offset| self.catalog(location, offset), cancelled)
    }
}

fn collect_tracks(
    mut fetch: impl FnMut(usize) -> Result<Page>,
    cancelled: impl Fn() -> bool,
) -> Result<CollectionTracks> {
    let mut offset = 0;
    let mut total = None;
    let mut tracks = Vec::new();
    let mut skipped = 0;
    loop {
        ensure!(
            !cancelled(),
            "{}",
            t!("integration.catalog.collection_cancelled")
        );
        let page = fetch(offset)?;
        ensure!(
            !cancelled(),
            "{}",
            t!("integration.catalog.collection_cancelled")
        );
        ensure!(
            page.offset == offset,
            "{}",
            t!("integration.catalog.collection_page_mismatch")
        );
        ensure!(
            total.is_none_or(|total| total == page.total),
            "{}",
            t!("integration.catalog.collection_changed")
        );
        total = Some(page.total);
        let end = offset.saturating_add(page.items.len());
        for item in page.items {
            match item {
                Item::Song(song) if !song.unavailable => tracks.push(song.track),
                _ => skipped += 1,
            }
        }
        match page.next {
            Some(next) => {
                ensure!(
                    next > offset && next == end && next < page.total,
                    "{}",
                    t!("integration.catalog.collection_invalid_next")
                );
                offset = next;
            }
            None => {
                ensure!(
                    end == page.total,
                    "{}",
                    t!("integration.catalog.collection_incomplete")
                );
                break;
            }
        }
    }
    ensure!(
        !tracks.is_empty(),
        "{}",
        t!("integration.catalog.no_playable_tracks")
    );
    Ok(CollectionTracks { tracks, skipped })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integration::catalog::Song;
    use rorotify_core::Track;

    fn song(title: &str, unavailable: bool) -> Item {
        Item::Song(Song {
            artists: Default::default(),
            track: Track {
                title: title.into(),
                ..Default::default()
            },
            number: 1,
            disc: 1,
            unavailable,
        })
    }

    #[test]
    fn collects_every_page_preserving_duplicates_and_skipping_unavailable_items() {
        let mut offsets = Vec::new();
        let result = collect_tracks(
            |offset| {
                offsets.push(offset);
                Ok(if offset == 0 {
                    Page {
                        items: vec![song("A", false), song("missing", true)],
                        total: 4,
                        next: Some(2),
                        ..Default::default()
                    }
                } else {
                    Page {
                        items: vec![song("A", false), song("B", false)],
                        offset: 2,
                        total: 4,
                        ..Default::default()
                    }
                })
            },
            || false,
        )
        .unwrap();
        assert_eq!(offsets, [0, 2]);
        assert_eq!(
            result
                .tracks
                .iter()
                .map(|track| track.title.as_str())
                .collect::<Vec<_>>(),
            ["A", "A", "B"]
        );
        assert_eq!(result.skipped, 1);
    }

    #[test]
    fn partial_failures_never_return_incomplete_batches() {
        let result = collect_tracks(
            |offset| {
                if offset == 0 {
                    Ok(Page {
                        items: vec![song("A", false)],
                        total: 2,
                        next: Some(1),
                        ..Default::default()
                    })
                } else {
                    anyhow::bail!("request failed")
                }
            },
            || false,
        );
        assert!(result.is_err());
        assert!(
            collect_tracks(
                |_| Ok(Page {
                    items: vec![song("A", false)],
                    total: 2,
                    ..Default::default()
                }),
                || false
            )
            .is_err()
        );
    }

    #[test]
    fn cancellation_and_changed_pagination_abort_collection() {
        assert!(collect_tracks(|_| panic!("cancelled requests must not fetch"), || true).is_err());
        assert!(
            collect_tracks(
                |_| Ok(Page {
                    total: 1,
                    next: Some(0),
                    ..Default::default()
                }),
                || false
            )
            .is_err()
        );
        assert!(
            collect_tracks(
                |offset| Ok(Page {
                    items: vec![song("A", false)],
                    offset,
                    total: if offset == 0 { 2 } else { 3 },
                    next: (offset == 0).then_some(1),
                    ..Default::default()
                }),
                || false
            )
            .is_err()
        );
        assert!(collect_tracks(|_| Ok(Page::default()), || false).is_err());
    }
}
