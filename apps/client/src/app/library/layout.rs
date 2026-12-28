use crate::app::cursor::Target;
use crate::app::motion::{Surface, enter};
use crate::appearance::ui_size;
use crate::fonts::media_label;
use gpui::{Context, Div, FontWeight, Role, SharedString, Window, div, prelude::*, px};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::{
    Icon, Sizable,
    button::*,
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyMediaVariant, EmptyTitle},
    h_flex,
    label::Label,
    separator::Separator,
    tooltip::Tooltip,
    v_flex,
};
use rust_i18n::t;

use super::Library;
use crate::{
    app::{Client, components::icon_button},
    integration::catalog::{CollectionKind, Location},
};

pub(super) fn grid_dimensions(window: &Window, sidebar_width: f32) -> (f32, usize) {
    let width = (crate::appearance::layout_width(window) - sidebar_width - 32.).max(140.);
    (width, (width / 164.).floor().max(1.) as usize)
}

pub(crate) fn render(
    client: &Client,
    window: &Window,
    sidebar_width: f32,
    cx: &mut Context<Client>,
) -> Div {
    let library = &client.library;
    let user_id = client.playback.user_id();
    let available = client.playback.queue_available();
    let library_collapsed = client.library_collapsed;
    let queue_collapsed = client.queue_collapsed;
    library.song_menu.clear_anchor();
    let colors = cx.theme().clone();
    let (width, columns) = grid_dimensions(window, sidebar_width);
    let edge = ((width - (columns - 1) as f32 * 16.) / columns as f32).floor();
    let icon = location_icon(&library.navigation.location);
    let crumbs = breadcrumbs(&library.navigation.location);
    let list_only = library.navigation.location.is_tracks();
    let pinned_liked = library.main_has_liked_songs();
    let show_items = (pinned_liked || !library.page.items.is_empty()) && !library.pending_page();
    let divider = || {
        div()
            .w(px(1.))
            .h(ui_size(14.))
            .mx_0p5()
            .flex_shrink_0()
            .bg(colors.border)
    };
    let last_crumb = crumbs.len().saturating_sub(1);
    let mut breadcrumb = h_flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap_1p5()
        .px_1()
        .overflow_hidden()
        .child(
            div()
                .flex_shrink_0()
                .child(Icon::new(icon).small().text_color(colors.muted_foreground)),
        );
    for (index, segment) in crumbs.into_iter().enumerate() {
        if index < last_crumb {
            let item = if let Some(destination) = segment.target {
                div()
                    .id(("library-breadcrumb", index))
                    .flex_shrink_0()
                    .role(Role::Link)
                    .cursor_pointer()
                    .text_sm()
                    .text_color(colors.muted_foreground)
                    .hover(|s| s.text_color(colors.foreground).underline())
                    .whitespace_nowrap()
                    .child(segment.label)
                    .on_click(cx.listener(move |client, _, window, cx| {
                        client.navigate_library(destination.clone(), window, cx);
                    }))
                    .into_any_element()
            } else {
                div()
                    .flex_shrink_0()
                    .child(
                        Label::new(segment.label)
                            .text_sm()
                            .text_color(colors.muted_foreground)
                            .whitespace_nowrap(),
                    )
                    .into_any_element()
            };
            breadcrumb = breadcrumb.child(item).child(
                div().flex_shrink_0().child(
                    Icon::new(IconName::ChevronRight)
                        .xsmall()
                        .text_color(colors.muted_foreground),
                ),
            );
        } else {
            let tooltip_text = SharedString::from(segment.label.clone());
            breadcrumb = breadcrumb.child(
                div()
                    .id("library-breadcrumb-current")
                    .flex_1()
                    .min_w_0()
                    .tooltip(move |window, cx| Tooltip::new(tooltip_text.clone()).build(window, cx))
                    .child(
                        media_label(segment.label, cx)
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .truncate(),
                    ),
            );
        }
    }
    v_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .bg(colors.background)
        .child(
            h_flex()
                .h(ui_size(40.))
                .flex_shrink_0()
                .px_2()
                .gap_1()
                .items_center()
                .child(
                    icon_button(
                        "toggle-library",
                        if library_collapsed {
                            IconName::ChevronRight
                        } else {
                            IconName::ChevronLeft
                        },
                        if library_collapsed {
                            t!("library.expand_library")
                        } else {
                            t!("library.collapse_library")
                        }
                        .into_owned(),
                    )
                    .target(Target::FoldLibrary, cx)
                    .on_click(cx.listener(|client, _, _, cx| {
                        client.library_collapsed = !client.library_collapsed;
                        cx.notify();
                    })),
                )
                .child(divider())
                .child(
                    icon_button(
                        "library-back",
                        IconName::ArrowLeft,
                        t!("library.back").into_owned(),
                    )
                    .disabled(library.navigation.back.is_empty())
                    .target(Target::Back, cx)
                    .on_click(cx.listener(|client, _, window, cx| {
                        client.library_history(false, window, cx)
                    })),
                )
                .child(
                    icon_button(
                        "library-forward",
                        IconName::ArrowRight,
                        t!("library.forward").into_owned(),
                    )
                    .disabled(library.navigation.forward.is_empty())
                    .target(Target::Forward, cx)
                    .on_click(
                        cx.listener(|client, _, window, cx| {
                            client.library_history(true, window, cx)
                        }),
                    ),
                )
                .child(divider())
                .child(breadcrumb)
                .when(
                    library.navigation.location.source() == &Location::Playlists,
                    |row| {
                        row.child(
                            Button::new("create-playlist")
                                .small()
                                .text_sm()
                                .map(crate::app::motion::feedback)
                                .icon_with_label(
                                    IconName::Plus,
                                    t!("library.new_playlist").into_owned(),
                                    width < 480.,
                                )
                                .target(Target::CreatePlaylist, cx)
                                .on_click(cx.listener(|client, _, window, cx| {
                                    client.open_create_playlist_dialog(window, cx);
                                })),
                        )
                    },
                )
                .when(!library.navigation.location.is_search(), |row| {
                    let search_label = t!("common.search").into_owned();
                    row.child(
                        Button::new("open-library-search")
                            .small()
                            .text_sm()
                            .map(crate::app::motion::feedback)
                            .icon_with_label(IconName::Search, search_label, width < 420.)
                            .target(Target::Search, cx)
                            .on_click(cx.listener(|client, _, window, cx| {
                                client.open_library_search(window, cx)
                            })),
                    )
                })
                .child(
                    icon_button(
                        "refresh-library",
                        IconName::RefreshCw,
                        t!("common.refresh").into_owned(),
                    )
                    .disabled(library.loading.is_some() || library.refreshing())
                    .target(Target::Refresh, cx)
                    .on_click(cx.listener(|client, _, _, cx| {
                        if client.library.showing_saved()
                            && let Some(target @ Target::Item(index)) =
                                client.cursor.last(crate::app::cursor::Section::Main)
                            && client.library.visible.contains(&index)
                        {
                            client.cursor.remember(target);
                        }
                        client.library.refresh_saved();
                        if !client.library.showing_saved() {
                            client.library.request_page(0, true);
                        }
                        cx.notify();
                    })),
                )
                .when(!list_only, |row| {
                    row.child(
                        icon_button(
                            "toggle-library-view",
                            if library.table_view {
                                IconName::LayoutGrid
                            } else {
                                IconName::List
                            },
                            if library.table_view {
                                t!("library.view_grid")
                            } else {
                                t!("library.view_list")
                            }
                            .into_owned(),
                        )
                        .target(Target::ViewMode, cx)
                        .on_click(cx.listener(|client, _, _, cx| {
                            client.library.table_view = !client.library.table_view;
                            client.library.rows_scroll = Default::default();
                            cx.notify();
                        })),
                    )
                })
                .child(divider())
                .child(
                    icon_button(
                        "toggle-queue",
                        if queue_collapsed {
                            IconName::ChevronLeft
                        } else {
                            IconName::ChevronRight
                        },
                        if queue_collapsed {
                            t!("library.expand_queue")
                        } else {
                            t!("library.collapse_queue")
                        }
                        .into_owned(),
                    )
                    .target(Target::FoldQueue, cx)
                    .on_click(cx.listener(|client, _, _, cx| {
                        client.queue_collapsed = !client.queue_collapsed;
                        cx.notify();
                    })),
                ),
        )
        .child(Separator::horizontal())
        .when(library.navigation.location.is_search(), |view| {
            view.child(enter(
                "search-entry",
                Surface::Search,
                super::search::render(library, cx),
            ))
        })
        .map(|view| match library.navigation.location.source() {
            Location::Artist { artist, section } => view.child(enter(
                "artist-header",
                Surface::Page,
                super::artist::header(artist, *section, width, cx),
            )),
            _ => view,
        })
        .when_some(
            match library.navigation.location.source() {
                Location::Detail(c) => Some(c),
                _ => None,
            },
            |view, collection| {
                view.child(enter(
                    "album-header",
                    Surface::Page,
                    h_flex()
                        .flex_shrink_0()
                        .p_3()
                        .gap_3()
                        .child(crate::app::artwork::render(
                            collection.artwork_url.as_deref(),
                            72.,
                            cx,
                        ))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(media_label(collection.title.clone(), cx).truncate())
                                .child(super::artist::credits(
                                    &collection.artists,
                                    &collection.subtitle,
                                    cx,
                                ))
                                .child(
                                    Label::new(match collection.kind {
                                        CollectionKind::Album => t!("common.album").into_owned(),
                                        CollectionKind::Playlist => match collection.public {
                                            Some(true) => format!(
                                                "{} / {}",
                                                t!("common.playlist"),
                                                t!("library.playlist_visibility_public")
                                            ),
                                            Some(false) => format!(
                                                "{} / {}",
                                                t!("common.playlist"),
                                                t!("library.playlist_visibility_private")
                                            ),
                                            None => t!("common.playlist").into_owned(),
                                        },
                                    })
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground),
                                )
                                .when_some(
                                    collection.description.as_ref(),
                                    |header, description| {
                                        let full = SharedString::from(description.clone());
                                        header.child(
                                            div()
                                                .id("playlist-detail-description")
                                                .min_w_0()
                                                .tooltip(move |window, cx| {
                                                    Tooltip::new(full.clone()).build(window, cx)
                                                })
                                                .child(
                                                    media_label(description.clone(), cx)
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .truncate(),
                                                ),
                                        )
                                    },
                                )
                                .child(super::actions::collection_controls(
                                    library,
                                    collection,
                                    user_id,
                                    available && library.collection_action.is_none(),
                                    width < 340.,
                                    cx,
                                )),
                        ),
                ))
            },
        )
        .when(
            library.navigation.location.source() == &Location::LikedSongs,
            |view| {
                view.child(enter(
                    "liked-songs-header",
                    Surface::Page,
                    h_flex()
                        .flex_shrink_0()
                        .p_3()
                        .gap_3()
                        .child(
                            h_flex()
                                .size(ui_size(72.))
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
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(Label::new(t!("common.liked_songs").into_owned()).truncate())
                                .when(library.page.total > 0, |header| {
                                    header.child(
                                        Label::new(
                                            t!(
                                                "library.liked_songs_count",
                                                count = library.page.total
                                            )
                                            .into_owned(),
                                        )
                                        .text_xs()
                                        .text_color(colors.muted_foreground),
                                    )
                                })
                                .child(super::actions::liked_songs_controls(
                                    available
                                        && library.collection_action.is_none()
                                        && !library.page.items.is_empty(),
                                    width < 340.,
                                    cx,
                                )),
                        ),
                ))
            },
        )
        .when(library.loading.is_some() && !show_items, |view| {
            view.child(crate::app::components::loading::library(
                list_only || library.table_view,
                columns,
                edge,
                cx,
            ))
        })
        .when_some(library.error.as_ref(), |view, error| {
            view.child(
                v_flex()
                    .flex_shrink_0()
                    .px_3()
                    .py_2()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(colors.muted_foreground)
                            .child(error.clone()),
                    )
                    .child(
                        Button::new("retry-library")
                            .label(t!("common.retry").into_owned())
                            .small()
                            .map(crate::app::motion::feedback)
                            .target(Target::Retry, cx)
                            .on_click(cx.listener(|client, _, _, cx| {
                                client.library.request_page(
                                    client.library.requested_offset,
                                    client.library.requested_offset == 0,
                                );
                                cx.notify();
                            })),
                    ),
            )
        })
        .when(
            !pinned_liked
                && library.loading.is_none()
                && library.error.is_none()
                && library.page.items.is_empty(),
            |view| {
                if let Some(next) = library.page.next {
                    view.child(
                        h_flex().justify_center().py_3().child(
                            Button::new("more-library-results")
                                .label(t!("library.more_results").into_owned())
                                .small()
                                .map(crate::app::motion::feedback)
                                .target(Target::Retry, cx)
                                .on_click(cx.listener(move |client, _, _, cx| {
                                    client.library.load(next);
                                    cx.notify();
                                })),
                        ),
                    )
                } else {
                    view.child(empty_state(library))
                }
            },
        )
        .when(show_items, |view| {
            if list_only || library.table_view {
                view.child(enter(
                    "table-entry",
                    Surface::Page,
                    super::table::render(library, width, cx),
                ))
            } else {
                view.child(enter(
                    "grid-entry",
                    Surface::Page,
                    super::grid::render(library, columns, edge, cx),
                ))
            }
        })
}

fn empty_state(library: &Library) -> Empty {
    let (icon, title, description) = match &library.navigation.location {
        Location::Filter { query, .. } if !query.is_empty() => (
            IconName::Search,
            t!("library.empty.filter_no_results"),
            t!("library.empty.filter_no_results_description"),
        ),
        Location::Filter { .. } => (
            IconName::Search,
            t!("library.empty.filter_empty"),
            t!("library.empty.filter_empty_description"),
        ),
        Location::Artist { .. } => (
            IconName::Users,
            t!("library.empty.artist"),
            t!("library.empty.artist_description"),
        ),
        Location::Albums => (
            IconName::Image,
            t!("library.empty.albums"),
            t!("library.empty.albums_description"),
        ),
        Location::Playlists => (
            IconName::ListMusic,
            t!("library.empty.playlists"),
            t!("library.empty.playlists_description"),
        ),
        Location::LikedSongs => (
            IconName::Heart,
            t!("library.empty.liked_songs"),
            t!("library.empty.liked_songs_description"),
        ),
        Location::Detail(_) => (
            IconName::ListMusic,
            t!("library.empty.detail"),
            t!("library.empty.detail_description"),
        ),
        Location::Search { query, .. } if query.is_empty() => (
            IconName::Compass,
            t!("library.empty.search_prompt_title"),
            t!("library.empty.search_prompt"),
        ),
        Location::Search { .. } => (
            IconName::Search,
            t!("library.empty.search_no_results"),
            t!("library.empty.search_no_results_description"),
        ),
    };
    Empty::new().header(
        EmptyHeader::new()
            .media(
                EmptyMedia::new()
                    .with_variant(EmptyMediaVariant::Icon)
                    .child(Icon::new(icon)),
            )
            .title(EmptyTitle::new().child(title.into_owned()))
            .description(EmptyDescription::new().child(description.into_owned())),
    )
}

#[derive(Clone, Debug, PartialEq)]
struct BreadcrumbSegment {
    label: String,
    target: Option<Location>,
}

fn location_icon(location: &Location) -> IconName {
    match location.source() {
        Location::Artist { .. } => IconName::Users,
        Location::Albums => IconName::Image,
        Location::Playlists => IconName::ListMusic,
        Location::LikedSongs => IconName::Heart,
        Location::Detail(collection) => match collection.kind {
            CollectionKind::Album => IconName::Image,
            CollectionKind::Playlist => IconName::ListMusic,
        },
        Location::Search { .. } => IconName::Compass,
        Location::Filter { .. } => unreachable!(),
    }
}

fn breadcrumbs(location: &Location) -> Vec<BreadcrumbSegment> {
    match location.source() {
        Location::Artist { artist, .. } => vec![
            BreadcrumbSegment {
                label: t!("common.artists").into_owned(),
                target: Some(Location::Search {
                    query: artist.name.clone(),
                    kind: crate::integration::catalog::SearchKind::Artists,
                }),
            },
            BreadcrumbSegment {
                label: artist.name.clone(),
                target: None,
            },
        ],
        Location::Albums => vec![
            BreadcrumbSegment {
                label: t!("common.library").into_owned(),
                target: None,
            },
            BreadcrumbSegment {
                label: t!("common.albums").into_owned(),
                target: None,
            },
        ],
        Location::Playlists => vec![
            BreadcrumbSegment {
                label: t!("common.library").into_owned(),
                target: None,
            },
            BreadcrumbSegment {
                label: t!("common.playlists").into_owned(),
                target: None,
            },
        ],
        Location::LikedSongs => vec![
            BreadcrumbSegment {
                label: t!("common.library").into_owned(),
                target: None,
            },
            BreadcrumbSegment {
                label: t!("common.playlists").into_owned(),
                target: Some(Location::Playlists),
            },
            BreadcrumbSegment {
                label: t!("common.liked_songs").into_owned(),
                target: None,
            },
        ],
        Location::Detail(collection) => {
            let (parent_label, parent_target) = match collection.kind {
                CollectionKind::Album => (t!("common.albums").into_owned(), Location::Albums),
                CollectionKind::Playlist => {
                    (t!("common.playlists").into_owned(), Location::Playlists)
                }
            };
            vec![
                BreadcrumbSegment {
                    label: t!("common.library").into_owned(),
                    target: None,
                },
                BreadcrumbSegment {
                    label: parent_label,
                    target: Some(parent_target),
                },
                BreadcrumbSegment {
                    label: collection.title.clone(),
                    target: None,
                },
            ]
        }
        Location::Search { .. } => vec![BreadcrumbSegment {
            label: t!("common.explore").into_owned(),
            target: None,
        }],
        Location::Filter { .. } => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integration::catalog::{Collection, SearchKind};

    fn collection(kind: CollectionKind, title: &str) -> Collection {
        Collection {
            kind,
            id: "col-1".into(),
            title: title.into(),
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
        }
    }

    #[test]
    fn builds_hierarchical_clickable_breadcrumbs_for_details() {
        let album = collection(CollectionKind::Album, "Kind of Blue");
        let crumbs = breadcrumbs(&Location::Detail(album));
        assert_eq!(crumbs.len(), 3);
        assert_eq!(crumbs[0].target, None);
        assert_eq!(crumbs[1].target, Some(Location::Albums));
        assert_eq!(crumbs[2].label, "Kind of Blue");
        assert_eq!(crumbs[2].target, None);

        let playlist = collection(CollectionKind::Playlist, "Late Night");
        let crumbs = breadcrumbs(&Location::Detail(playlist));
        assert_eq!(crumbs[1].target, Some(Location::Playlists));
        assert_eq!(crumbs[2].label, "Late Night");
    }

    #[test]
    fn builds_top_level_and_filtered_breadcrumbs() {
        let explore = Location::Search {
            query: "jazz".into(),
            kind: SearchKind::All,
        };
        assert_eq!(breadcrumbs(&explore).len(), 1);
        assert_eq!(location_icon(&explore), IconName::Compass);

        let filtered_album = Location::Filter {
            source: Box::new(Location::Detail(collection(
                CollectionKind::Album,
                "Time Out",
            ))),
            query: "take".into(),
        };
        let crumbs = breadcrumbs(&filtered_album);
        assert_eq!(crumbs.len(), 3);
        assert_eq!(crumbs[1].target, Some(Location::Albums));
        assert_eq!(crumbs[2].label, "Time Out");
        assert_eq!(location_icon(&filtered_album), IconName::Image);

        let liked = breadcrumbs(&Location::LikedSongs);
        assert_eq!(liked.len(), 3);
        assert_eq!(liked[0].target, None);
        assert_eq!(liked[1].target, Some(Location::Playlists));
        assert_eq!(liked[2].target, None);
        assert_eq!(location_icon(&Location::LikedSongs), IconName::Heart);
    }
}
