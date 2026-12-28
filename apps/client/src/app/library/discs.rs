use crate::integration::catalog::{Item, Page};

pub(super) const TRACK_HEIGHT: f32 = 52.;
pub(super) const HEADING_HEIGHT: f32 = 36.;

pub(super) fn heading(page: &Page, index: usize) -> Option<usize> {
    let Item::Song(song) = page.items.get(index)? else {
        return None;
    };
    if !page.multi_disc
        || (index > 0
            && matches!(&page.items[index - 1], Item::Song(prev) if prev.disc == song.disc))
    {
        return None;
    }
    Some(song.disc)
}

pub(super) fn row_height(page: &Page, index: usize) -> f32 {
    if heading(page, index).is_some() {
        TRACK_HEIGHT + HEADING_HEIGHT
    } else {
        TRACK_HEIGHT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integration::catalog::Song;

    fn tracks(discs: &[usize], multi_disc: bool) -> Page {
        Page {
            multi_disc,
            items: discs
                .iter()
                .map(|&disc| {
                    Item::Song(Song {
                        number: 1,
                        disc,
                        ..Default::default()
                    })
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn single_disc_albums_and_mixed_lists_keep_original_indices() {
        for page in [
            tracks(&[1, 1], false),
            tracks(&[2, 1, 3], false),
            tracks(&[], true),
        ] {
            for index in 0..page.items.len() {
                assert_eq!(heading(&page, index), None);
                assert_eq!(row_height(&page, index), TRACK_HEIGHT);
            }
        }
    }

    #[test]
    fn only_the_first_track_of_each_disc_reserves_space_for_a_short_heading() {
        let page = tracks(&[1, 1, 2, 2, 3], true);
        for (index, disc) in [Some(1), None, Some(2), None, Some(3)]
            .into_iter()
            .enumerate()
        {
            assert_eq!(heading(&page, index), disc);
            let extra = row_height(&page, index) - TRACK_HEIGHT;
            if disc.is_some() {
                assert!(extra > 0. && extra < TRACK_HEIGHT);
            } else {
                assert_eq!(extra, 0.);
            }
        }
    }

    #[test]
    fn filtered_albums_only_label_discs_with_matches() {
        let page = tracks(&[2, 2], true);
        assert_eq!(heading(&page, 0), Some(2));
        assert_eq!(heading(&page, 1), None);
    }

    #[test]
    #[ignore = "Requires Spotify credentials and network access"]
    fn live_album_track_pages_distinguish_single_and_multiple_discs() {
        use crate::integration::catalog::{CatalogConnection, CatalogEvent, Location, SearchKind};

        let (mut connection, events) = CatalogConnection::start();
        let mut load = |location| {
            assert!(connection.load(1, location, 0, false));
            let CatalogEvent::Loaded { result, .. } = events.recv_blocking().unwrap() else {
                panic!("expected a catalog page")
            };
            result.unwrap()
        };
        for (title, multiple) in [("The Wall", true), ("The Dark Side of the Moon", false)] {
            let results = load(Location::Search {
                kind: SearchKind::Albums,
                query: format!("artist:\"Pink Floyd\" album:\"{title}\""),
            });
            let album = results
                .items
                .into_iter()
                .find_map(|item| match item {
                    Item::Collection(album) if album.title.eq_ignore_ascii_case(title) => {
                        Some(Location::Detail(album))
                    }
                    _ => None,
                })
                .expect("matching album");
            let page = load(album);
            assert!(!page.items.is_empty());
            let headings: Vec<_> = (0..page.items.len())
                .filter_map(|i| heading(&page, i))
                .collect();
            assert_eq!(headings, if multiple { vec![1, 2] } else { vec![] });
        }
    }
}
