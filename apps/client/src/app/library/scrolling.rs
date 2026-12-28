use super::LibraryTab;
use crate::{app::Client, integration::catalog::Page};
use gpui::{
    AnyElement, App, Bounds, Context, IntoElement, Pixels, Point, UniformListDecoration,
    WeakEntity, Window,
};
use rust_i18n::t;
use std::ops::Range;

pub(super) fn validate_page(expected: Option<usize>, page: &Page) -> Result<(), String> {
    if expected != Some(page.offset) || page.next.is_some_and(|next| next <= page.offset) {
        return Err(t!("library.error.order_changed").into_owned());
    }
    Ok(())
}

pub(super) fn append(current: &mut Page, page: Page, requested: usize) -> Result<(), String> {
    validate_page(current.next, &page)?;
    if page.offset != requested {
        return Err(t!("library.error.page_mismatch").into_owned());
    }
    current.multi_disc |= page.multi_disc;
    current.items.extend(page.items);
    current.total = page.total;
    current.next = page.next;
    Ok(())
}

fn near_end(visible: &Range<usize>, count: usize, columns: usize) -> bool {
    !visible.is_empty() && visible.end.saturating_add(2 * columns) >= count
}

pub(super) struct Viewport {
    client: WeakEntity<Client>,
    shelf: Option<LibraryTab>,
    columns: usize,
}

impl Viewport {
    pub(super) fn main(cx: &Context<Client>, columns: usize) -> Self {
        Self {
            client: cx.entity().downgrade(),
            shelf: None,
            columns,
        }
    }
    pub(super) fn shelf(cx: &Context<Client>, tab: LibraryTab) -> Self {
        Self {
            client: cx.entity().downgrade(),
            shelf: Some(tab),
            columns: 1,
        }
    }
}

// The row renderer also measures invisible rows. Only this callback sees the actual viewport.
impl UniformListDecoration for Viewport {
    fn compute(
        &self,
        rows: Range<usize>,
        _: Bounds<Pixels>,
        _: Point<Pixels>,
        _: Pixels,
        _: usize,
        _: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        self.observe(rows, cx);
        gpui::Empty.into_any_element()
    }
}

impl Viewport {
    pub(super) fn observe(&self, rows: Range<usize>, cx: &mut App) {
        let raw_visible = rows.start * self.columns..rows.end * self.columns;
        let _ = self.client.update(cx, |client, cx| {
            let library = &mut client.library;
            let (pinned_offset, previous, count, ready) = if let Some(tab) = self.shelf {
                let offset = usize::from(tab == LibraryTab::Playlists);
                let shelf = &mut library.shelves[tab.index()];
                (
                    offset,
                    &mut shelf.visible,
                    shelf.page.items.len(),
                    shelf.page.next.is_some() && shelf.loading.is_none() && shelf.error.is_none(),
                )
            } else {
                let offset = usize::from(library.main_has_liked_songs());
                (
                    offset,
                    &mut library.visible,
                    library.page.items.len(),
                    library.page.next.is_some()
                        && library.loading.is_none()
                        && library.error.is_none(),
                )
            };
            let visible = raw_visible.start.saturating_sub(pinned_offset).min(count)
                ..raw_visible.end.saturating_sub(pinned_offset).min(count);
            let changed = *previous != visible;
            let load = ready && near_end(&visible, count, self.columns);
            if !changed && !load {
                return;
            }
            *previous = visible;
            if load {
                if let Some(tab) = self.shelf {
                    library.load_shelf(tab);
                } else if let Some(offset) = library.page.next {
                    library.load(offset);
                }
            }
            let owner = cx.entity().downgrade();
            cx.defer(move |cx| {
                let _ = owner.update(cx, |client, cx| {
                    client.library.request_artwork(cx);
                    if load {
                        cx.notify();
                    }
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integration::catalog::{Collection, CollectionKind, Item};

    fn item(id: &str) -> Item {
        Item::Collection(Collection {
            id: id.into(),
            kind: CollectionKind::Album,
            title: id.into(),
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
    }

    #[test]
    fn loads_before_the_last_two_rows_for_both_layouts() {
        assert!(!near_end(&(0..0), 0, 1));
        assert!(!near_end(&(0..20), 30, 4));
        assert!(near_end(&(8..24), 30, 4));
        assert!(!near_end(&(7..27), 30, 1));
        assert!(near_end(&(8..28), 30, 1));
    }

    #[test]
    fn preserves_order_and_duplicates_and_rejects_stale_pages() {
        let mut current = Page {
            items: vec![item("a")],
            next: Some(1),
            ..Default::default()
        };
        let next = Page {
            items: vec![item("b"), item("a")],
            offset: 1,
            total: 3,
            ..Default::default()
        };
        assert!(append(&mut current, next.clone(), 2).is_err());
        append(&mut current, next.clone(), 1).unwrap();
        assert!(append(&mut current, next, 1).is_err());
        assert_eq!(
            current.items.iter().map(Item::title).collect::<Vec<_>>(),
            ["a", "b", "a"]
        );
        assert_eq!(current.next, None);
        assert_eq!(current.total, 3);
    }
}
