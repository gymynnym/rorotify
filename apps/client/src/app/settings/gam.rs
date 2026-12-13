use super::{
    controller::Settings,
    controls::{row, section},
};
use crate::app::{Client, Overlay, components::icon_button, motion::feedback};
use gpui::{Context, Div, div, prelude::*, px};
use gpui_kit::component::{
    ActiveTheme, Sizable, avatar::Avatar, button::*, h_flex, input::Input, label::Label, v_flex,
};
use rust_i18n::t;

pub(super) fn render(client: &Client, settings: &Settings, cx: &mut Context<Client>) -> Div {
    v_flex()
        .w_full()
        .gap_4()
        .child(section("gam", t!("settings.tabs.gam").into_owned()))
        .child(row(
            "gam-server",
            t!("settings.gam.server_url").into_owned(),
            Input::new(&settings.gam_server)
                .small()
                .aria_label(t!("settings.gam.server_url_aria").into_owned()),
        ))
        .child(row(
            "gam-username",
            t!("settings.gam.username").into_owned(),
            Input::new(&settings.gam_username)
                .small()
                .aria_label(t!("settings.gam.username_aria").into_owned()),
        ))
        .child(row(
            "gam-avatar",
            t!("settings.gam.avatar").into_owned(),
            avatar_picker(client, settings, "settings-gam-avatar", cx),
        ))
        .child(row(
            "gam-permissions",
            t!("settings.gam.default_permissions").into_owned(),
            crate::app::gam::permissions::render_combobox(&settings.gam_permissions, false),
        ))
        .child(
            Label::new(t!("settings.gam.tab_hint").into_owned())
                .text_xs()
                .text_color(cx.theme().muted_foreground),
        )
}

fn avatar_picker(
    client: &Client,
    settings: &Settings,
    id_prefix: &'static str,
    cx: &mut Context<Client>,
) -> Div {
    let use_spotify_avatar = !settings.draft.gam.profile.avatar.trim().is_empty();
    let spotify_url = settings.spotify_avatar_url.clone();
    let spotify_image = spotify_url
        .as_deref()
        .and_then(|url| client.gam.cached_avatar(url));
    let typed_name = settings.gam_username.read(cx).value();
    let effective_name = if typed_name.trim().is_empty() {
        settings.default_username.as_str()
    } else {
        typed_name.trim()
    };

    let mut spotify_avatar = if spotify_url.is_some() {
        Avatar::new().name(settings.default_username.clone())
    } else {
        Avatar::new()
    };
    if let Some(image) = spotify_image {
        spotify_avatar = spotify_avatar.src(image);
    }
    let spotify_option = div()
        .id((id_prefix, 0usize))
        .rounded_full()
        .p(px(2.))
        .border_2()
        .border_color(if use_spotify_avatar {
            cx.theme().ring
        } else {
            gpui::transparent_black()
        })
        .when(!use_spotify_avatar, |el| el.opacity(0.5))
        .when_some(spotify_url, |el, url| {
            el.cursor_pointer()
                .when(!use_spotify_avatar, |el| {
                    el.hover(|style| style.opacity(0.8))
                })
                .on_click(cx.listener(move |client, _, _, cx| {
                    if let Some(settings) = &mut client.settings {
                        settings.draft.gam.profile.avatar = url.clone();
                    }
                    cx.notify();
                }))
        })
        .child(spotify_avatar);

    let initial_option = div()
        .id((id_prefix, 1usize))
        .rounded_full()
        .p(px(2.))
        .border_2()
        .border_color(if !use_spotify_avatar {
            cx.theme().ring
        } else {
            gpui::transparent_black()
        })
        .cursor_pointer()
        .when(use_spotify_avatar, |el| {
            el.opacity(0.5).hover(|style| style.opacity(0.8))
        })
        .on_click(cx.listener(|client, _, _, cx| {
            if let Some(settings) = &mut client.settings {
                settings.draft.gam.profile.avatar.clear();
            }
            cx.notify();
        }))
        .child(Avatar::new().name(effective_name.to_owned()));

    h_flex()
        .gap_3()
        .items_center()
        .child(spotify_option)
        .child(initial_option)
}

pub(in crate::app) fn profile_overlay(client: &Client, cx: &mut Context<Client>) -> Div {
    let settings = client
        .settings
        .as_ref()
        .expect("profile settings are initialized before opening");
    let close = icon_button(
        "close-gam-profile",
        gpui_kit::assets::IconName::X,
        t!("common.close").into_owned(),
    )
    .on_click(cx.listener(|client, _, window, cx| {
        client.overlay = Overlay::None;
        client.settings = None;
        client.focus.focus(window, cx);
        cx.notify();
    }));
    let content = v_flex()
        .w_full()
        .gap_4()
        .child(row(
            "profile-gam-username",
            t!("settings.gam.username").into_owned(),
            Input::new(&settings.gam_username)
                .aria_label(t!("settings.gam.username_aria").into_owned()),
        ))
        .child(row(
            "profile-gam-avatar",
            t!("settings.gam.avatar").into_owned(),
            avatar_picker(client, settings, "profile-gam-avatar", cx),
        ))
        .child(
            Label::new(t!("settings.gam.profile_hint").into_owned())
                .text_sm()
                .text_color(cx.theme().muted_foreground),
        )
        .when_some(settings.error.as_ref(), |view, error| {
            view.child(
                Label::new(error.clone())
                    .text_sm()
                    .text_color(cx.theme().danger),
            )
        })
        .child(
            h_flex().justify_end().child(
                Button::new("save-gam-profile")
                    .primary()
                    .label(t!("settings.gam.save_profile").into_owned())
                    .map(feedback)
                    .disabled(client.config.is_blocked())
                    .on_click(
                        cx.listener(|client, _, window, cx| client.apply_settings(window, cx)),
                    ),
            ),
        );
    crate::app::components::dialog(t!("gam.profile_title").into_owned(), content, close, cx)
}
