use crate::appearance::ui_size;
use crate::fonts::media_label;
use gpui::{Context, Div, SharedString, div, prelude::*, uniform_list};
use gpui_kit::{
    assets::IconName,
    component::{ActiveTheme, Icon, Sizable, h_flex, label::Label, v_flex},
};
use rust_i18n::t;

use super::{Library, discs, playlist::PlaylistDrag, scrolling::Viewport, song};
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
    let artists = matches!(
        library.navigation.location,
        Location::Search {
            kind: crate::integration::catalog::SearchKind::Artists,
            ..
        }
    );
    let columns = Columns {
        artist: !artists && width >= 400.,
        metadata: !artists && width >= 285.,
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
                    header.child(div().w(ui_size(song::ACTION_WIDTH)).flex_shrink_0())
                }),
        )
        .child(div().flex_1().min_h_0().child(if library.page.multi_disc {
            disc_tracks(library, columns, cx).into_any_element()
        } else {
            uniform_list(
                "library-table",
                library.row_count(crate::app::cursor::Section::Main, 1),
                cx.processor(move |client, range: std::ops::Range<usize>, _, cx| {
                    let library = &client.library;
                    let pinned = library.main_has_liked_songs();
                    let reorderable_playlist = library
                        .editable_playlist(client.playback.user_id())
                        .is_some_and(|playlist| !library.playlist_busy(&playlist.id));
                    range
                        .filter_map(|index| {
                            if pinned && index == 0 {
                                return Some(
                                    liked_songs_row(
                                        &client.cursor,
                                        &client.playback.user_name(),
                                        columns,
                                        cx,
                                    )
                                    .into_any_element(),
                                );
                            }
                            let item = library.page.items.get(index - usize::from(pinned))?;
                            Some(
                                row(client, item, index, reorderable_playlist, columns, cx)
                                    .into_any_element(),
                            )
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .with_decoration(Viewport::main(cx, 1))
            .track_scroll(&library.rows_scroll)
            .w_full()
            .h_full()
            .into_any_element()
        }))
}

fn disc_tracks(
    library: &Library,
    columns: Columns,
    cx: &mut Context<Client>,
) -> impl IntoElement + use<> {
    let rem = cx.theme().font_size;
    let sizes = (0..library.page.items.len())
        .map(|index| {
            let height = ui_size(discs::row_height(&library.page, index)).to_pixels(rem);
            gpui::size(gpui::px(0.), height)
        })
        .collect();
    gpui_kit::component::v_virtual_list(
        cx.entity(),
        "album-disc-tracks",
        std::rc::Rc::new(sizes),
        move |client, range, _, cx| {
            range
                .clone()
                .map(|index| {
                    let page = &client.library.page;
                    v_flex()
                        .w_full()
                        .relative()
                        .when_some(discs::heading(page, index), |group, disc| {
                            group.child(disc_heading(index, disc))
                        })
                        .child(row(client, &page.items[index], index, false, columns, cx))
                        .when(index == range.start, |group| {
                            let viewport = Viewport::main(cx, 1);
                            let visible = range.clone();
                            group.child(
                                gpui::canvas(
                                    move |_, _, cx| viewport.observe(visible, cx),
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .inset_0(),
                            )
                        })
                })
                .collect()
        },
    )
    .track_scroll(&library.disc_scroll)
}

fn disc_heading(position: usize, disc: usize) -> Div {
    h_flex()
        .w_full()
        .h(ui_size(discs::HEADING_HEIGHT))
        .pt(ui_size(discs::TRACK_HEIGHT - discs::HEADING_HEIGHT))
        .px_3()
        .child(
            Label::new(t!("library.table.disc", number = disc).into_owned())
                .id(("disc-heading", position))
                .text_base()
                .font_weight(gpui::FontWeight::MEDIUM),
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
    client: &Client,
    item: &Item,
    index: usize,
    reorderable: bool,
    columns: Columns,
    cx: &mut Context<Client>,
) -> impl IntoElement + use<> {
    let library = &client.library;
    let owner = cx.entity().entity_id();
    let drag_title = item.title().to_owned();
    let move_indicator = library
        .playlist_edit
        .moving
        .as_ref()
        .and_then(|edit| edit.indicator(index, library.page.items.len()));
    let target = item.destination();
    let (detail, length, color) = match item {
        Item::Artist(_) => (String::new(), String::new(), cx.theme().foreground),
        Item::Collection(c) => (
            if matches!(
                library.navigation.location.source(),
                Location::Artist { .. }
            ) {
                c.release_year
                    .map(|year| year.to_string())
                    .unwrap_or_default()
            } else {
                String::new()
            },
            c.total.map(|n| n.to_string()).unwrap_or_else(|| "—".into()),
            cx.theme().foreground,
        ),
        Item::Song(s) => {
            let detail = if s.unavailable {
                t!("common.unavailable").into_owned()
            } else {
                format!("{} / {}", s.number, s.track.album)
            };
            (
                detail,
                song::duration(s),
                if s.unavailable {
                    cx.theme().muted_foreground
                } else {
                    cx.theme().foreground
                },
            )
        }
    };
    let detail = if !columns.artist
        && !item.subtitle().is_empty()
        && !matches!(item, Item::Song(song) if song.unavailable)
    {
        item.subtitle().to_owned()
    } else {
        detail
    };
    h_flex()
        .id(SharedString::from(format!("library-row-{index}")))
        .relative()
        .border_t_2()
        .border_b_2()
        .border_color(gpui::transparent_black())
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
        .h(ui_size(discs::TRACK_HEIGHT))
        .gap_2()
        .child(super::artwork::thumbnail(item, 30., cx))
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
                .child(match item {
                    Item::Song(song) if !song.unavailable => {
                        super::artist::credits(&song.artists, item.subtitle(), cx)
                    }
                    _ => media_label(item.subtitle().to_owned(), cx)
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .truncate()
                        .into_any_element(),
                }),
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
        .map(|row| match item {
            Item::Song(track) => {
                song::interactive(row, index, cx).child(song::controls(client, track, index, cx))
            }
            Item::Artist(_) | Item::Collection(_) if library.navigation.location.is_overview() => {
                row.child(div().w(ui_size(song::ACTION_WIDTH)).flex_shrink_0())
            }
            _ => row,
        })
        .when_some(move_indicator, |row, bottom| {
            row.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .h(ui_size(3.))
                    .bg(cx.theme().ring)
                    .when(bottom, |line| line.bottom_0())
                    .when(!bottom, |line| line.top_0()),
            )
        })
        .when(reorderable && matches!(item, Item::Song(_)), |row| {
            let drag = PlaylistDrag {
                index,
                owner,
                title: drag_title.into(),
                position: Default::default(),
            };
            row.cursor_move()
                .on_drag(drag, |drag, position, _, cx| {
                    cx.new(|_| PlaylistDrag {
                        position,
                        ..drag.clone()
                    })
                })
                .drag_over::<PlaylistDrag>(move |style, drag, _, cx| {
                    if drag.owner == owner && drag.index != index {
                        if drag.index > index {
                            style.border_t_2().border_color(cx.theme().ring)
                        } else {
                            style.border_b_2().border_color(cx.theme().ring)
                        }
                    } else {
                        style
                    }
                })
                .on_drop(cx.listener(move |client, drag: &PlaylistDrag, _, cx| {
                    if drag.owner == owner && drag.index != index {
                        client.reorder_playlist_track(drag.index, index, cx);
                    }
                }))
        })
        .when_some(target, |row, target| {
            row.cursor_pointer()
                .on_click(cx.listener(move |client, _, window, cx| {
                    client.navigate_library(target.clone(), window, cx)
                }))
        })
        .when(
            matches!(item, Item::Song(song) if !song.unavailable)
                && client
                    .cursor
                    .song_span()
                    .is_some_and(|range| range.contains(&index)),
            |row| row.bg(cx.theme().ring.opacity(0.20)),
        )
        .map(|row| {
            client
                .cursor
                .mark(crate::app::cursor::Target::Item(index), row, cx)
        })
        .capture_any_mouse_down(cx.listener(
            move |client, event: &gpui::MouseDownEvent, window, cx| {
                if event.button == gpui::MouseButton::Left {
                    client.point(crate::app::cursor::Target::Item(index), window, cx);
                }
            },
        ))
        .map(crate::app::motion::highlight)
}
