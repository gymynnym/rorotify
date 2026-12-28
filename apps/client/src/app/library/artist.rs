use crate::{
    app::{Client, cursor::Target},
    appearance::ui_size,
    fonts::media_label,
    integration::catalog::{Artist, ArtistSection, Location},
};
use gpui::{App, Context, Div, FontWeight, SharedString, div, prelude::*};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme, Icon, Selectable, Sizable, button::Button, h_flex, label::Label,
        tooltip::Tooltip, v_flex,
    },
};
use rust_i18n::t;

pub(super) fn portrait(artist: &Artist, edge: f32, cx: &App) -> gpui::AnyElement {
    if artist.artwork_url.is_some() {
        return crate::app::artwork::render(artist.artwork_url.as_deref(), edge, cx);
    }
    h_flex()
        .size(ui_size(edge))
        .flex_shrink_0()
        .justify_center()
        .rounded_full()
        .bg(cx.theme().muted)
        .child(
            Icon::new(IconName::Users)
                .size(ui_size(edge * 0.4))
                .text_color(cx.theme().muted_foreground),
        )
        .into_any_element()
}

pub(super) fn header(
    artist: &Artist,
    section: ArtistSection,
    width: f32,
    cx: &mut Context<Client>,
) -> Div {
    let name = SharedString::from(format!("{} / {}", artist.name, t!("library.open_spotify")));
    let url = format!("https://open.spotify.com/artist/{}", artist.id);
    let compact = width < 320.;
    v_flex()
        .flex_shrink_0()
        .min_w_0()
        .px_4()
        .py_3()
        .gap_3()
        .child(
            h_flex()
                .gap_3()
                .min_w_0()
                .child(portrait(artist, if compact { 48. } else { 84. }, cx))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            Label::new(t!("common.artist").into_owned())
                                .text_xs()
                                .text_color(cx.theme().muted_foreground),
                        )
                        .child(
                            div()
                                .id("artist-name")
                                .role(gpui::Role::Link)
                                .aria_label(name.clone())
                                .cursor_pointer()
                                .self_start()
                                .max_w_full()
                                .hover(|style| style.underline())
                                .on_click(move |_, _, cx| cx.open_url(&url))
                                .min_w_0()
                                .tooltip(move |window, cx| {
                                    Tooltip::new(name.clone()).build(window, cx)
                                })
                                .child(
                                    media_label(artist.name.clone(), cx)
                                        .text_size(ui_size(if compact { 18. } else { 24. }))
                                        .line_height(ui_size(if compact { 24. } else { 32. }))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .truncate(),
                                ),
                        ),
                ),
        )
        .child(
            h_flex().flex_wrap().gap_1().children(
                [
                    (ArtistSection::Discography, t!("library.discography")),
                    (ArtistSection::Albums, t!("common.albums")),
                    (ArtistSection::Singles, t!("library.singles")),
                    (ArtistSection::AppearsOn, t!("library.appears_on")),
                    (ArtistSection::Tracks, t!("common.tracks")),
                ]
                .into_iter()
                .enumerate()
                .map(|(index, (tab, label))| {
                    let artist = artist.clone();
                    Button::new(("artist-section", index))
                        .small()
                        .text_sm()
                        .label(label.into_owned())
                        .selected(section == tab)
                        .map(crate::app::motion::feedback)
                        .target(Target::ArtistSection(index), cx)
                        .on_click(cx.listener(move |client, _, window, cx| {
                            if section != tab {
                                client.navigate_library(
                                    Location::Artist {
                                        artist: artist.clone(),
                                        section: tab,
                                    },
                                    window,
                                    cx,
                                );
                            }
                        }))
                }),
            ),
        )
}

pub(super) fn credits(
    artists: &[Artist],
    label: &str,
    cx: &mut Context<Client>,
) -> gpui::AnyElement {
    if artists.is_empty()
        || artists
            .iter()
            .map(|artist| artist.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
            != label
    {
        return media_label(label.to_owned(), cx)
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .truncate()
            .into_any_element();
    }
    let foreground = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;
    let full = SharedString::from(label.to_owned());
    h_flex()
        .id("artist-credits")
        .min_w_0()
        .overflow_hidden()
        .text_sm()
        .text_color(muted)
        .tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx))
        .children(artists.iter().enumerate().map(|(index, artist)| {
            let id = artist.id.clone();
            div()
                .id(("credit", index))
                .min_w_0()
                .role(gpui::Role::Link)
                .aria_label(t!("library.open_artist", name = &artist.name).into_owned())
                .cursor_pointer()
                .child(
                    media_label(
                        if index == 0 {
                            artist.name.clone()
                        } else {
                            format!(", {}", artist.name)
                        },
                        cx,
                    )
                    .text_color(muted)
                    .hover(|style| style.underline().text_color(foreground))
                    .truncate(),
                )
                .on_click(cx.listener(move |client, _, window, cx| {
                    cx.stop_propagation();
                    client.lookup_library(
                        crate::integration::catalog::Lookup::Artist(id.clone()),
                        window,
                        cx,
                    );
                }))
        }))
        .into_any_element()
}
