use crate::app::cursor::Target;
use gpui::{Context, Div, div, prelude::*};
use gpui_kit::{
    assets::IconName,
    component::{Icon, Selectable, Sizable, button::*, h_flex, input::Input, v_flex},
};
use rust_i18n::t;

use super::Library;
use crate::{
    app::{Client, components::icon_button},
    integration::catalog::{Location, SearchKind},
};

pub(super) fn render(library: &Library, cx: &mut Context<Client>) -> Div {
    let global = match library.navigation.location {
        Location::Search { kind, .. } => Some(kind),
        _ => None,
    };
    v_flex()
        .flex_shrink_0()
        .px_3()
        .py_2()
        .gap_2()
        .child(
            h_flex()
                .gap_2()
                .child(
                    div().flex_1().min_w_0().child(
                        Input::new(&library.search_input)
                            .small()
                            .cleanable(true)
                            .prefix(Icon::new(IconName::Search).small())
                            .aria_label(t!("library.search_query_aria").into_owned()),
                    ),
                )
                .when(global.is_none(), |row| {
                    row.child(
                        icon_button(
                            "close-search",
                            IconName::X,
                            t!("library.close_search").into_owned(),
                        )
                        .target(Target::CloseSearch, cx)
                        .on_click(cx.listener(|client, _, window, cx| {
                            client.library_history(false, window, cx)
                        })),
                    )
                }),
        )
        .when_some(global, |view, kind| {
            view.child(
                h_flex().flex_wrap().gap_1().children(
                    [
                        (SearchKind::All, t!("common.all")),
                        (SearchKind::Artists, t!("common.artists")),
                        (SearchKind::Albums, t!("common.albums")),
                        (SearchKind::Playlists, t!("common.playlists")),
                        (SearchKind::Tracks, t!("common.tracks")),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(index, (tab, label))| {
                        Button::new(("search-kind", index))
                            .label(label.into_owned())
                            .small()
                            .text_sm()
                            .selected(kind == tab)
                            .map(crate::app::motion::feedback)
                            .target(Target::SearchKind(index), cx)
                            .on_click(cx.listener(move |client, _, window, cx| {
                                if kind != tab {
                                    let query = client
                                        .library
                                        .search_input
                                        .read(cx)
                                        .value()
                                        .trim()
                                        .to_owned();
                                    client.navigate_library(
                                        Location::Search { query, kind: tab },
                                        window,
                                        cx,
                                    );
                                }
                            }))
                    }),
                ),
            )
        })
}
