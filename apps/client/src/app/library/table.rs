use crate::appearance::ui_size;
use crate::fonts::media_label;
use gpui::{Context, Div, SharedString, div, prelude::*, uniform_list};
use gpui_kit::{
    assets::IconName,
    component::{ActiveTheme, Icon, Sizable, h_flex, label::Label, v_flex},
};
use rust_i18n::t;

use super::Library;
use crate::{
    app::Client,
    integration::catalog::{Item, Location},
};

#[derive(Clone, Copy)]
struct Columns {
    artist: bool,
    metadata: bool,
}

pub(super) fn render(library: &Library, width: f32, cx: &mut Context<Client>) -> Div {
    let columns = Columns {
        artist: width >= 400.,
        metadata: width >= 285.,
    };
    let tracks = library.navigation.location.is_tracks();
    let overview = library.navigation.location.is_overview();
    v_flex()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .px_4()
        .child(
            h_flex()
                .h(ui_size(28.))
                .px_3()
                .w_full()
                .gap_2()
                .flex_shrink_0()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(div().w(ui_size(30.)))
                .child(
                    div().flex_1().child(
                        Label::new(
                            if tracks {
                                t!("library.table.track_title")
                            } else {
                                t!("library.table.name")
                            }
                            .into_owned(),
                        )
                        .text_sm()
                        .text_color(cx.theme().muted_foreground),
                    ),
                )
                .child(
                    div()
                        .w(ui_size(110.))
                        .when(!columns.artist, |column| column.hidden())
                        .child(
                            Label::new(
                                if overview {
                                    t!("library.table.artist_owner")
                                } else if matches!(
                                    library.navigation.location.source(),
                                    Location::Playlists
                                        | Location::Search {
                                            kind:
                                                crate::integration::catalog::SearchKind::Playlists,
                                            ..
                                        }
                                ) {
                                    t!("library.table.owner")
                                } else {
                                    t!("library.table.artist")
                                }
                                .into_owned(),
                            )
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                        ),
                )
                .child(
                    div()
                        .w(ui_size(70.))
                        .when(!columns.metadata, |column| column.hidden())
                        .child(
                            Label::new(
                                if overview {
                                    t!("library.table.kind")
                                } else if tracks {
                                    t!("library.table.duration")
                                } else {
                                    t!("library.table.track_count")
                                }
                                .into_owned(),
                            )
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                        ),
                )
                .when(tracks || overview, |header| {
                    header.child(div().w(ui_size(92.)))
                }),
        )
        .child(
            div().flex_1().min_h_0().child(
                uniform_list(
                    "library-table",
                    usize::from(library.main_has_liked_songs()) + library.page.items.len(),
                    cx.processor(move |client, range: std::ops::Range<usize>, _, cx| {
                        let pinned = client.library.main_has_liked_songs();
                        let offset = usize::from(pinned);
                        let rows: Vec<_> = range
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
                        let owner = client.playback.user_name();
                        rows.iter()
                            .map(|entry| match entry {
                                None => liked_songs_row(&client.cursor, &owner, columns, cx)
                                    .into_any_element(),
                                Some((index, item)) => row(
                                    &client.library,
                                    &client.cursor,
                                    item,
                                    *index,
                                    client.playback.queue_available(),
                                    columns,
                                    cx,
                                )
                                .into_any_element(),
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .with_decoration(super::scrolling::Viewport::main(cx, 1))
                .track_scroll(&library.rows_scroll)
                .w_full()
                .h_full(),
            ),
        )
}

fn liked_songs_row(
    cursor: &crate::app::cursor::Cursor,
    owner: &str,
    columns: Columns,
    cx: &mut Context<Client>,
) -> impl IntoElement + use<> {
    let title = t!("common.liked_songs").into_owned();
    let colors = cx.theme();
    let compact_owner = (!columns.artist && !owner.is_empty()).then(|| owner.to_owned());
    h_flex()
        .id("library-row-liked-songs")
        .role(gpui::Role::Button)
        .aria_label(title.clone())
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .px_3()
        .h(ui_size(52.))
        .gap_2()
        .cursor_pointer()
        .child(
            h_flex()
                .size(ui_size(30.))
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
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    media_label(title, cx)
                        .text_color(colors.foreground)
                        .truncate(),
                )
                .when_some(compact_owner, |row, owner| {
                    row.child(
                        media_label(owner, cx)
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .truncate(),
                    )
                }),
        )
        .child(
            div()
                .w(ui_size(110.))
                .when(!columns.artist, |column| column.hidden())
                .min_w_0()
                .child(
                    media_label(owner.to_owned(), cx)
                        .text_sm()
                        .text_color(colors.muted_foreground)
                        .truncate(),
                ),
        )
        .child(
            div()
                .w(ui_size(70.))
                .when(!columns.metadata, |column| column.hidden())
                .child(
                    Label::new("—")
                        .text_sm()
                        .text_color(colors.muted_foreground),
                ),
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

fn row(
    library: &Library,
    cursor: &crate::app::cursor::Cursor,
    item: &Item,
    index: usize,
    available: bool,
    columns: Columns,
    cx: &mut Context<Client>,
) -> impl IntoElement + use<> {
    let target = match item {
        Item::Collection(c) if !c.id.is_empty() => Some(c.clone()),
        _ => None,
    };
    let (detail, length, color) = match item {
        Item::Collection(c) => (
            String::new(),
            c.total.map(|n| n.to_string()).unwrap_or_else(|| "—".into()),
            cx.theme().foreground,
        ),
        Item::Song(s) => {
            let duration = s.track.duration_ms / 1000;
            let detail = if s.unavailable {
                t!("common.unavailable").into_owned()
            } else {
                format!("{}:{} / {}", s.disc, s.number, s.track.album)
            };
            (
                detail,
                format!("{}:{:02}", duration / 60, duration % 60),
                if s.unavailable {
                    cx.theme().muted_foreground
                } else {
                    cx.theme().foreground
                },
            )
        }
    };
    let detail = if !columns.artist && !item.subtitle().is_empty() {
        item.subtitle().to_owned()
    } else {
        detail
    };
    h_flex()
        .id(SharedString::from(format!("library-row-{index}")))
        .role(if target.is_some() {
            gpui::Role::Button
        } else {
            gpui::Role::Group
        })
        .aria_label(item.title().to_owned())
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .px_3()
        .h(ui_size(52.))
        .gap_2()
        .child(crate::app::artwork::render(item.artwork_url(), 30., cx))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    media_label(item.title().to_owned(), cx)
                        .text_color(color)
                        .truncate(),
                )
                .when(!detail.is_empty(), |row| {
                    row.child(
                        media_label(detail, cx)
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .truncate(),
                    )
                }),
        )
        .child(
            div()
                .w(ui_size(110.))
                .when(!columns.artist, |column| column.hidden())
                .min_w_0()
                .child(
                    media_label(item.subtitle().to_owned(), cx)
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .truncate(),
                ),
        )
        .child(
            div()
                .w(ui_size(70.))
                .when(!columns.metadata, |column| column.hidden())
                .child(
                    Label::new(if library.navigation.location.is_overview() {
                        item.kind_label()
                    } else {
                        length
                    })
                    .text_sm()
                    .text_color(cx.theme().muted_foreground),
                ),
        )
        .when_some(
            match item {
                Item::Song(song) => Some(song),
                _ => None,
            },
            |row, song| {
                let play = song.clone();
                let enabled = available && library.collection_action.is_none() && !song.unavailable;
                row.child(
                    super::actions::song_controls(library, song, index, enabled, cx)
                        .w(ui_size(92.)),
                )
                .on_click(cx.listener(
                    move |client, event: &gpui::ClickEvent, _, cx| {
                        if enabled && event.click_count() == 2 {
                            client.library_song(&play, super::actions::QueueAction::Play, cx);
                        }
                    },
                ))
            },
        )
        .when(
            library.navigation.location.is_overview() && matches!(item, Item::Collection(_)),
            |row| row.child(div().w(ui_size(92.))),
        )
        .when_some(target, |row, target| {
            row.cursor_pointer()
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
