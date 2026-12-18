use crate::appearance::ui_size;
use crate::fonts::media_label;
use gpui::{
    Context, Div, Pixels, SharedString, UniformListScrollHandle, Window, div, prelude::*, px,
    uniform_list,
};
use gpui_kit::{
    assets::IconName,
    component::{ActiveTheme, Icon, Sizable, h_flex, label::Label, v_flex},
};

use super::Library;
use crate::{
    app::Client,
    integration::catalog::{Item, Location},
};

const CARD_PADDING: f32 = 8.;
const ROW_GAP: f32 = 16.;

pub(super) struct GridLayout {
    columns: usize,
    row_height: Pixels,
    scroll: UniformListScrollHandle,
}

impl GridLayout {
    fn reflow(&self, previous: &Self, anchor: usize) {
        if !std::rc::Rc::ptr_eq(&self.scroll.0, &previous.scroll.0)
            || (self.columns == previous.columns && self.row_height == previous.row_height)
        {
            return;
        }
        let state = self.scroll.0.borrow();
        if state.last_item_size.is_none() || state.deferred_scroll_to_item.is_some() {
            return;
        }
        let mut offset = state.base_handle.offset();
        offset.y = (offset.y + previous.row_height * (anchor / previous.columns)
            - self.row_height * (anchor / self.columns))
            .min(px(0.));
        state.base_handle.set_offset(offset);
    }
}

impl Library {
    pub(in crate::app) fn reflow_grid(
        &mut self,
        window: &Window,
        sidebar_width: f32,
        cursor: Option<crate::app::cursor::Target>,
    ) {
        if self.table_view || self.navigation.location.is_tracks() || self.pending_page() {
            self.grid_layout = None;
            return;
        }
        let (width, columns) = super::layout::grid_dimensions(window, sidebar_width);
        let edge = ((width - (columns - 1) as f32 * 16.) / columns as f32).floor();
        let layout = GridLayout {
            columns,
            row_height: px(
                (self.card_height(edge) + ROW_GAP) * crate::appearance::layout_scale(window)
            ),
            scroll: self.rows_scroll.clone(),
        };
        if let Some(previous) = &self.grid_layout {
            let offset = usize::from(self.main_has_liked_songs());
            let anchor = match cursor {
                Some(crate::app::cursor::Target::Item(0))
                    if offset == 1 && self.visible.start == 0 =>
                {
                    0
                }
                Some(crate::app::cursor::Target::Item(index))
                    if index
                        .checked_sub(offset)
                        .is_some_and(|item| self.visible.contains(&item)) =>
                {
                    index
                }
                _ => self.visible.start + offset,
            };
            layout.reflow(previous, anchor);
        }
        self.grid_layout = Some(layout);
    }

    fn card_height(&self, edge: f32) -> f32 {
        (edge - CARD_PADDING * 2.).max(64.)
            + if self
                .page
                .items
                .iter()
                .any(|item| matches!(item, Item::Song(_)))
            {
                104.
            } else {
                68.
            }
    }
}

pub(super) fn render(
    library: &Library,
    columns: usize,
    edge: f32,
    cx: &mut Context<Client>,
) -> Div {
    let pinned = library.main_has_liked_songs();
    let offset = usize::from(pinned);
    let total_items = offset + library.page.items.len();
    let count = total_items.div_ceil(columns);
    let artwork_edge = (edge - CARD_PADDING * 2.).max(64.);
    let card_height = library.card_height(edge);
    let row_height = card_height + ROW_GAP;
    div().flex_1().min_h_0().px_4().pt_2().child(
        uniform_list(
            "library-grid",
            count,
            cx.processor(move |client, range: std::ops::Range<usize>, _, cx| {
                let pinned = client.library.main_has_liked_songs();
                let offset = usize::from(pinned);
                let total_items = offset + client.library.page.items.len();
                let owner = client.playback.user_name();
                range
                    .map(|row| {
                        let start = row * columns;
                        let end = (start + columns).min(total_items);
                        let cells: Vec<_> = (start..end)
                            .filter_map(|index| {
                                if pinned && index == 0 {
                                    Some(None)
                                } else {
                                    client
                                        .library
                                        .page
                                        .items
                                        .get(index - offset)
                                        .cloned()
                                        .map(|item| Some((index, item)))
                                }
                            })
                            .collect();
                        div()
                            .w_full()
                            .grid()
                            .grid_cols(columns as u16)
                            .gap_4()
                            .h(ui_size(row_height))
                            .pb_4()
                            .children(cells.iter().map(|cell| {
                                match cell {
                                    None => liked_songs_card(
                                        &client.cursor,
                                        &owner,
                                        edge,
                                        artwork_edge,
                                        card_height,
                                        cx,
                                    )
                                    .into_any_element(),
                                    Some((index, item)) => card(
                                        &client.library,
                                        &client.cursor,
                                        item,
                                        *index,
                                        edge,
                                        artwork_edge,
                                        card_height,
                                        client.playback.queue_available(),
                                        cx,
                                    )
                                    .into_any_element(),
                                }
                            }))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .with_decoration(super::scrolling::Viewport::main(cx, columns))
        .track_scroll(&library.rows_scroll)
        .w_full()
        .h_full(),
    )
}

fn liked_songs_card(
    cursor: &crate::app::cursor::Cursor,
    owner: &str,
    edge: f32,
    artwork_edge: f32,
    height: f32,
    cx: &mut Context<Client>,
) -> impl IntoElement + use<> {
    let title = rust_i18n::t!("common.liked_songs").into_owned();
    let colors = cx.theme();
    v_flex()
        .id("library-card-liked-songs")
        .role(gpui::Role::Button)
        .aria_label(title.clone())
        .w(ui_size(edge))
        .h(ui_size(height))
        .p_2()
        .rounded(colors.radius)
        .overflow_hidden()
        .min_w_0()
        .gap_1()
        .cursor_pointer()
        .child(
            h_flex()
                .size(ui_size(artwork_edge))
                .flex_shrink_0()
                .justify_center()
                .rounded(crate::appearance::small_radius(colors.radius))
                .bg(colors.muted)
                .border_1()
                .border_color(colors.border)
                .child(
                    Icon::new(IconName::Heart)
                        .with_size(gpui_kit::component::Size::Large)
                        .text_color(colors.foreground),
                ),
        )
        .child(media_label(title, cx).truncate())
        .child(
            media_label(owner.to_owned(), cx)
                .text_sm()
                .text_color(colors.muted_foreground)
                .truncate(),
        )
        .on_click(cx.listener(|client, _, window, cx| {
            client.navigate_library(Location::LikedSongs, window, cx)
        }))
        .map(|row| cursor.mark(crate::app::cursor::Target::Item(0), row, cx))
        .capture_any_mouse_down(
            cx.listener(|client, event: &gpui::MouseDownEvent, window, cx| {
                if event.button == gpui::MouseButton::Left {
                    client.point(crate::app::cursor::Target::Item(0), window, cx);
                }
            }),
        )
        .map(crate::app::motion::highlight)
}

#[allow(clippy::too_many_arguments)]
fn card(
    library: &Library,
    cursor: &crate::app::cursor::Cursor,
    item: &Item,
    index: usize,
    edge: f32,
    artwork_edge: f32,
    height: f32,
    available: bool,
    cx: &mut Context<Client>,
) -> impl IntoElement + use<> {
    let target = match item {
        Item::Collection(c) if !c.id.is_empty() => Some(c.clone()),
        _ => None,
    };
    v_flex()
        .id(SharedString::from(format!("library-card-{index}")))
        .role(if target.is_some() {
            gpui::Role::Button
        } else {
            gpui::Role::Group
        })
        .aria_label(item.title().to_owned())
        .w(ui_size(edge))
        .h(ui_size(height))
        .p_2()
        .rounded(cx.theme().radius)
        .overflow_hidden()
        .min_w_0()
        .gap_1()
        .child(crate::app::artwork::render(
            item.artwork_url(),
            artwork_edge,
            cx,
        ))
        .child(media_label(item.title().to_owned(), cx).truncate())
        .child(
            media_label(
                if library.navigation.location.is_overview() {
                    format!("{} / {}", item.kind_label(), item.subtitle())
                } else {
                    item.subtitle().to_owned()
                },
                cx,
            )
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .truncate(),
        )
        .when(
            matches!(item, Item::Song(song) if song.unavailable),
            |card| {
                card.child(
                    Label::new(rust_i18n::t!("common.unavailable").into_owned())
                        .text_xs()
                        .text_color(cx.theme().muted_foreground),
                )
            },
        )
        .when_some(
            match item {
                Item::Song(song) => Some(song),
                _ => None,
            },
            |card, song| {
                let play = song.clone();
                let enabled = available && library.collection_action.is_none() && !song.unavailable;
                card.child(super::actions::song_controls(
                    library, song, index, enabled, None, cx,
                ))
                .on_click(cx.listener(
                    move |client, event: &gpui::ClickEvent, _, cx| {
                        if enabled && event.click_count() == 2 {
                            client.library_song(&play, super::actions::QueueAction::Play, cx);
                        }
                    },
                ))
            },
        )
        .when_some(target, |card, target| {
            card.cursor_pointer()
                .on_click(cx.listener(move |client, _, window, cx| {
                    client.navigate_library(Location::Detail(target.clone()), window, cx)
                }))
        })
        .map(|row| cursor.mark(crate::app::cursor::Target::Item(index), row, cx))
        .capture_any_mouse_down(cx.listener(
            move |client, event: &gpui::MouseDownEvent, window, cx| {
                if event.button == gpui::MouseButton::Left {
                    client.point(crate::app::cursor::Target::Item(index), window, cx);
                }
            },
        ))
        .map(crate::app::motion::highlight)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{ScrollStrategy, point};

    fn layout(columns: usize, height: f32, scroll: &UniformListScrollHandle) -> GridLayout {
        GridLayout {
            columns,
            row_height: px(height),
            scroll: scroll.clone(),
        }
    }

    #[test]
    fn resizing_preserves_the_anchor_position_and_round_trips() {
        let scroll = UniformListScrollHandle::new();
        scroll.0.borrow_mut().last_item_size = Some(Default::default());
        let anchor = 103;
        let narrow = layout(4, 240., &scroll);
        let wide = layout(6, 260., &scroll);
        let initial_offset = px(120.) - narrow.row_height * (anchor / narrow.columns);
        scroll
            .0
            .borrow()
            .base_handle
            .set_offset(point(px(0.), initial_offset));

        wide.reflow(&narrow, anchor);
        assert_eq!(
            scroll.0.borrow().base_handle.offset().y + wide.row_height * (anchor / wide.columns),
            px(120.)
        );
        narrow.reflow(&wide, anchor);
        assert_eq!(scroll.0.borrow().base_handle.offset().y, initial_offset);

        let resized = layout(4, 270., &scroll);
        resized.reflow(&narrow, anchor);
        assert_eq!(
            scroll.0.borrow().base_handle.offset().y
                + resized.row_height * (anchor / resized.columns),
            px(120.)
        );
    }

    #[test]
    fn resizing_respects_pending_navigation_and_replaced_lists() {
        let scroll = UniformListScrollHandle::new();
        scroll.0.borrow_mut().last_item_size = Some(Default::default());
        scroll
            .0
            .borrow()
            .base_handle
            .set_offset(point(px(0.), px(-500.)));
        let narrow = layout(4, 240., &scroll);
        let wide = layout(6, 260., &scroll);
        scroll.scroll_to_item(30, ScrollStrategy::Nearest);
        wide.reflow(&narrow, 103);
        assert_eq!(scroll.0.borrow().base_handle.offset().y, px(-500.));
        assert_eq!(
            scroll
                .0
                .borrow()
                .deferred_scroll_to_item
                .as_ref()
                .unwrap()
                .item_index,
            30
        );

        let replacement = UniformListScrollHandle::new();
        replacement.0.borrow_mut().last_item_size = Some(Default::default());
        layout(6, 260., &replacement).reflow(&narrow, 103);
        assert_eq!(replacement.0.borrow().base_handle.offset().y, px(0.));
    }
}
