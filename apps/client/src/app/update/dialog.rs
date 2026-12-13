use super::UpdatePhase;
use crate::{
    app::{Client, components, motion::feedback},
    integration::update,
};
use gpui::{Context, Div, div, prelude::*};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme, Disableable, Sizable, button::*, h_flex, shimmer::ShimmerText, v_flex,
    },
};
use rust_i18n::t;

pub(in crate::app) fn overlay(client: &Client, cx: &mut Context<Client>) -> Div {
    let close = components::icon_button("close-update-dialog", IconName::X, t!("common.close"))
        .on_click(cx.listener(|view, _, window, cx| {
            view.close_overlay(cx);
            view.focus.focus(window, cx);
        }));

    let colors = cx.theme();
    let muted = colors.muted_foreground;
    let danger = colors.danger;
    let warning = colors.warning;
    let border = colors.border;
    let current = update::current_version();
    let available = client.updater.available().cloned();
    let busy = client.updater.busy();
    let can_install = client.updater.can_install_in_app();
    let manual_hint = client.updater.manual_hint();
    let release_url = available
        .as_ref()
        .map(|info| info.html_url.clone())
        .unwrap_or_else(|| update::RELEASES_PAGE_URL.to_owned());

    let mut content = v_flex().w_full().gap_3();

    if let Some(info) = &available {
        content = content.child(
            div().text_sm().child(
                t!(
                    "update.dialog.version_summary",
                    current = current.to_string(),
                    latest = info.version.to_string()
                )
                .into_owned(),
            ),
        );
        if !info.notes.is_empty() {
            content = content.child(
                v_flex()
                    .id("update-release-notes")
                    .w_full()
                    .max_h(gpui::px(220.))
                    .overflow_y_scroll()
                    .p_3()
                    .rounded(colors.radius)
                    .border_1()
                    .border_color(border)
                    .child(div().text_xs().text_color(muted).child(info.notes.clone())),
            );
        }
    }

    if client.gam.active() && can_install {
        content = content.child(
            div()
                .text_xs()
                .text_color(warning)
                .child(t!("update.dialog.gam_warning").into_owned()),
        );
    }

    if let Some(progress) = client.updater.progress_message() {
        content = content.child(
            ShimmerText::new(progress)
                .id("update-dialog-progress-shimmer")
                .text_xs(),
        );
    }

    if let Some(hint) = manual_hint {
        content = content.child(div().text_xs().text_color(muted).child(hint));
    }

    if let Some(error) = client.updater.error() {
        content = content.child(div().text_xs().text_color(danger).child(error.to_owned()));
    }

    let is_available = matches!(client.updater.phase, UpdatePhase::Available(_));
    let mut actions = h_flex().w_full().justify_end().flex_wrap().gap_2();

    if is_available {
        actions = actions.child(
            Button::new("update-skip-version")
                .small()
                .ghost()
                .label(t!("update.dialog.skip").into_owned())
                .disabled(busy)
                .map(feedback)
                .on_click(cx.listener(|client, _, window, cx| {
                    client.skip_available_update(cx);
                    client.focus.focus(window, cx);
                })),
        );
    }

    actions = actions.child(
        Button::new("update-later")
            .small()
            .label(t!("update.dialog.later").into_owned())
            .disabled(busy)
            .map(feedback)
            .on_click(cx.listener(|client, _, window, cx| {
                client.close_overlay(cx);
                client.focus.focus(window, cx);
            })),
    );

    let url_for_button = release_url.clone();
    if can_install {
        actions = actions
            .child(
                Button::new("update-open-release")
                    .small()
                    .label(t!("settings.updates.release_notes").into_owned())
                    .map(feedback)
                    .on_click(move |_, _, cx| cx.open_url(&url_for_button)),
            )
            .child(
                Button::new("update-install-now")
                    .small()
                    .primary()
                    .label(t!("update.dialog.install_and_restart").into_owned())
                    .disabled(busy)
                    .map(feedback)
                    .on_click(cx.listener(|client, _, _, cx| {
                        client.install_available_update(cx);
                    })),
            );
    } else {
        actions = actions.child(
            Button::new("update-open-release-primary")
                .small()
                .primary()
                .label(t!("update.dialog.open_release").into_owned())
                .map(feedback)
                .on_click(move |_, _, cx| cx.open_url(&url_for_button)),
        );
    }

    content = content.child(actions);
    components::dialog(t!("update.dialog.title"), content, close, cx)
}
