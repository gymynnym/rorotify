use super::{Library, LibraryTab};
use crate::app::cursor::Target;
use crate::appearance::ui_size;
use crate::fonts::media_label;
use crate::{
    app::{Client, components::sidebar_logo_button},
    config::HomeDestination,
    integration::catalog::{Collection, Item, Location},
};
use gpui::{Context, Div, div, prelude::*};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme, Icon, Selectable, Sizable, avatar::Avatar, button::*, h_flex, label::Label,
        list::ListItem, scroll::ScrollableElement, separator::Separator, v_flex,
    },
};
use rust_i18n::t;

pub(super) fn row_height(collapsed: bool) -> f32 {
    if collapsed { 48. } else { 52. }
}

impl LibraryTab {
    pub(super) fn index(self) -> usize {
        match self {
            Self::Albums => 0,
            Self::Playlists => 1,
        }
    }
}

pub(crate) fn render(
    library: &Library,
    collapsed: bool,
    user_name: &str,
    user_avatar: Option<std::sync::Arc<gpui::Image>>,
    cx: &mut Context<Client>,
) -> Div {
    let tab = library.sidebar_tab;
    let exploring = matches!(library.navigation.location, Location::Search { .. });
    let shelf = &library.shelves[tab.index()];
    v_flex()
        .w_full()
        .h_full()
        .flex_shrink_0()
        .overflow_hidden()
        .bg(cx.theme().sidebar)
        .border_r_1()
        .border_color(cx.theme().border)
        .child(
            h_flex()
                .h(ui_size(64.))
                .p_3()
                .justify_center()
                .when(!collapsed, |row| row.justify_start())
                .flex_shrink_0()
                .child(
                    sidebar_logo_button(
                        "rorotify-logo",
                        crate::assets::BRAND_MARK_PATH,
                        t!("library.home").into_owned(),
                    )
                    .target(Target::Home, cx)
                    .on_click(cx.listener(|client, _, window, cx| {
                        match client.config.value.library.home_destination {
                            HomeDestination::Explore => client.explore(window, cx),
                            HomeDestination::Albums => {
                                client.navigate_library(Location::Albums, window, cx)
                            }
                            HomeDestination::Playlists => {
                                client.navigate_library(Location::Playlists, window, cx)
                            }
                            HomeDestination::LikedSongs => {
                                client.navigate_library(Location::LikedSongs, window, cx)
                            }
                        }
                    })),
                )
                .when(!collapsed, |row| {
                    row.child(
                        Label::new("Rorotify")
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .truncate(),
                    )
                }),
        )
        .child(Separator::horizontal())
        .child(
            v_flex()
                .p_2()
                .gap_1()
                .flex_shrink_0()
                .when(collapsed, |section| section.items_center())
                .child({
                    let explore = t!("common.explore").into_owned();
                    Button::new("explore")
                        .ghost()
                        .selected(exploring)
                        .accessibility_label(explore.clone())
                        .when(collapsed, |button| button.size(ui_size(40.)).p_0())
                        .when(!collapsed, |button| {
                            button.w_full().h_9().justify_start().label(explore.clone())
                        })
                        .map(crate::app::motion::feedback)
                        .when(collapsed, |action| action.tooltip(explore))
                        .icon(IconName::Compass)
                        .target(Target::Explore, cx)
                        .on_click(cx.listener(|client, _, window, cx| client.explore(window, cx)))
                })
                .children(
                    [LibraryTab::Albums, LibraryTab::Playlists]
                        .into_iter()
                        .enumerate()
                        .map(|(index, item)| {
                            let label = item.label();
                            Button::new(("library-navigation", index))
                                .ghost()
                                .selected(!exploring && tab == item)
                                .accessibility_label(label.clone())
                                .when(collapsed, |button| button.size(ui_size(40.)).p_0())
                                .when(!collapsed, |button| {
                                    button.w_full().h_9().justify_start().label(label.clone())
                                })
                                .map(crate::app::motion::feedback)
                                .when(collapsed, |action| action.tooltip(label))
                                .icon(item.icon())
                                .target(
                                    match item {
                                        LibraryTab::Albums => Target::Albums,
                                        LibraryTab::Playlists => Target::Playlists,
                                    },
                                    cx,
                                )
                                .on_click(cx.listener(move |client, _, window, cx| {
                                    client.navigate_library(item.location(), window, cx);
                                }))
                        }),
                ),
        )
        .child(Separator::horizontal())
        .child(
            v_flex()
                .id("saved-collections")
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .p_2()
                .when(collapsed, |list| list.items_center())
                .child(
                    div()
                        .w_full()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .vertical_scrollbar(&shelf.scroll)
                        .child(
                            if !library.sidebar_has_liked_songs()
                                && shelf.loading.is_some()
                                && shelf.page.items.is_empty()
                            {
                                crate::app::components::loading::rows(collapsed, 6, cx)
                                    .into_any_element()
                            } else {
                                let pinned_offset = usize::from(library.sidebar_has_liked_songs());
                                let row_count = pinned_offset + shelf.page.items.len();
                                gpui::uniform_list(
                                    "saved-collection-list",
                                    row_count,
                                    cx.processor(|client, range: std::ops::Range<usize>, _, cx| {
                                        let library = &client.library;
                                        let tab = library.sidebar_tab;
                                        let shelf = &library.shelves[tab.index()];
                                        let pinned = library.sidebar_has_liked_songs();
                                        let offset = usize::from(pinned);
                                        let rows: Vec<_> = range
                                            .map(|index| {
                                                if pinned && index == 0 {
                                                    None
                                                } else {
                                                    shelf
                                                        .page
                                                        .items
                                                        .get(index - offset)
                                                        .cloned()
                                                        .map(|item| (index, item))
                                                }
                                            })
                                            .collect();
                                        let owner = client.playback.user_name();
                                        rows.iter()
                                            .filter_map(|entry| match entry {
                                                None => Some(liked_songs_row(
                                                    &client.library,
                                                    &client.cursor,
                                                    &owner,
                                                    client.library_collapsed,
                                                    cx,
                                                )),
                                                Some((index, Item::Collection(collection))) => {
                                                    Some(collection_row(
                                                        &client.library,
                                                        &client.cursor,
                                                        collection,
                                                        *index,
                                                        client.library_collapsed,
                                                        cx,
                                                    ))
                                                }
                                                Some((_, Item::Song(_))) => None,
                                            })
                                            .collect::<Vec<_>>()
                                    }),
                                )
                                .with_decoration(super::scrolling::Viewport::shelf(cx, tab))
                                .track_scroll(&shelf.scroll)
                                .w_full()
                                .h_full()
                                .into_any_element()
                            },
                        ),
                )
                .when(
                    shelf.loading.is_some()
                        && shelf.refresh.is_none()
                        && (!shelf.page.items.is_empty() || library.sidebar_has_liked_songs()),
                    |list| {
                        list.child(
                            gpui_kit::component::skeleton::Skeleton::new()
                                .w_full()
                                .h(ui_size(32.))
                                .mt_2()
                                .rounded(crate::appearance::small_radius(cx.theme().radius)),
                        )
                    },
                )
                .when_some(shelf.error.as_ref(), |list, error| {
                    list.child(
                        Label::new(error.clone())
                            .text_xs()
                            .text_color(cx.theme().danger),
                    )
                })
                .when(
                    !library.sidebar_has_liked_songs()
                        && shelf.page.items.is_empty()
                        && shelf.loading.is_none()
                        && shelf.error.is_none(),
                    |list| {
                        list.child(
                            Label::new(if collapsed {
                                "—".to_owned()
                            } else {
                                t!("library.no_saved_items").into_owned()
                            })
                            .text_xs(),
                        )
                    },
                )
                .when(shelf.error.is_some() && shelf.loading.is_none(), |list| {
                    list.child(
                        Button::new("retry-saved-collections")
                            .mt_2()
                            .flex_shrink_0()
                            .ghost()
                            .small()
                            .when(collapsed, |button| button.size(ui_size(40.)).p_0())
                            .when(!collapsed, |button| {
                                button.w_full().label(t!("common.retry").into_owned())
                            })
                            .accessibility_label(t!("library.retry_saved_aria").into_owned())
                            .map(crate::app::motion::feedback)
                            .icon(IconName::RefreshCw)
                            .target(Target::RetryShelf, cx)
                            .on_click(cx.listener(move |client, _, _, cx| {
                                client.library.refresh_saved();
                                cx.notify();
                            })),
                    )
                }),
        )
        .child(Separator::horizontal())
        .child(
            h_flex()
                .flex_shrink_0()
                .p_3()
                .gap_2()
                .when(collapsed, |row| row.justify_center())
                .child({
                    let mut avatar = Avatar::new().name(user_name.to_owned()).small();
                    if let Some(image) = user_avatar {
                        avatar = avatar.src(image);
                    }
                    h_flex()
                        .size(ui_size(40.))
                        .flex_shrink_0()
                        .justify_center()
                        .child(avatar)
                })
                .when(!collapsed, |row| {
                    row.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(media_label(user_name.to_owned(), cx).text_sm().truncate()),
                    )
                }),
        )
}

fn collection_row(
    library: &Library,
    cursor: &crate::app::cursor::Cursor,
    collection: &Collection,
    index: usize,
    collapsed: bool,
    cx: &mut Context<Client>,
) -> ListItem {
    let target = collection.clone();
    ListItem::new(("saved-collection", index))
        .w_full()
        .min_w_0()
        .h(ui_size(row_height(collapsed)))
        .px_1()
        .when(collapsed, |row| row.size(ui_size(row_height(true))).p_0())
        .overflow_hidden()
        .accessibility_label(collection.title.clone())
        .map(|row|cursor.mark(Target::Saved(index),row,cx))
        .selected(matches!(library.navigation.location.source(),Location::Detail(c) if c.kind == collection.kind && c.id == collection.id))
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .when(collapsed, |row| row.justify_center())
                .child(
                    crate::app::artwork::render(collection.artwork_url.as_deref(), 36., cx),
                )
                .when(!collapsed, |row| {
                    row.child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(media_label(collection.title.clone(), cx).text_sm().truncate())
                            .child(
                                media_label(collection.subtitle.clone(), cx)
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .truncate(),
                            ),
                    )
                }),
        )
        .on_click(cx.listener(move |client, _, window, cx| {
            client.point(Target::Saved(index),window,cx);
            client.navigate_library(Location::Detail(target.clone()), window, cx)
        }))
}

fn liked_songs_row(
    library: &Library,
    cursor: &crate::app::cursor::Cursor,
    owner: &str,
    collapsed: bool,
    cx: &mut Context<Client>,
) -> ListItem {
    let title = t!("common.liked_songs").into_owned();
    let colors = cx.theme();
    ListItem::new("saved-liked-songs")
        .w_full()
        .min_w_0()
        .h(ui_size(row_height(collapsed)))
        .px_1()
        .when(collapsed, |row| row.size(ui_size(row_height(true))).p_0())
        .overflow_hidden()
        .accessibility_label(title.clone())
        .map(|row| cursor.mark(Target::Saved(0), row, cx))
        .selected(library.navigation.location.source() == &Location::LikedSongs)
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .when(collapsed, |row| row.justify_center())
                .child(
                    h_flex()
                        .size(ui_size(36.))
                        .flex_shrink_0()
                        .justify_center()
                        .rounded(crate::appearance::small_radius(colors.radius))
                        .bg(colors.muted)
                        .border_1()
                        .border_color(colors.border)
                        .child(
                            Icon::new(IconName::Heart)
                                .small()
                                .text_color(colors.foreground),
                        ),
                )
                .when(!collapsed, |row| {
                    row.child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(media_label(title.clone(), cx).text_sm().truncate())
                            .child(
                                media_label(owner.to_owned(), cx)
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .truncate(),
                            ),
                    )
                }),
        )
        .on_click(cx.listener(move |client, _, window, cx| {
            client.point(Target::Saved(0), window, cx);
            client.navigate_library(Location::LikedSongs, window, cx)
        }))
}
