use super::{
    controller::Settings,
    controls::{row, section},
};
use crate::{
    app::{Client, motion::feedback, update::UpdatePhase},
    integration::update,
};
use gpui::{Context, Div, div, prelude::*};
use gpui_kit::component::{
    ActiveTheme, Disableable, Sizable, button::*, h_flex, label::Label, shimmer::ShimmerText,
    switch::Switch, v_flex,
};
use rust_i18n::t;

pub(super) fn render(client: &Client, settings: &Settings, cx: &mut Context<Client>) -> Div {
    let updater = &client.updater;
    let muted = cx.theme().muted_foreground;
    let danger = cx.theme().danger;
    let current = update::current_version();
    let busy = updater.busy();
    let can_install = updater.can_install_in_app();
    let release_url = updater
        .available()
        .map(|info| info.html_url.clone())
        .unwrap_or_else(|| update::RELEASES_PAGE_URL.to_owned());

    let status_text = match &updater.phase {
        UpdatePhase::Idle => t!("settings.updates.idle").into_owned(),
        UpdatePhase::Checking { .. } => t!("update.status.checking").into_owned(),
        UpdatePhase::UpToDate => t!("settings.updates.up_to_date").into_owned(),
        UpdatePhase::Available(info) => t!(
            "update.status.available",
            version = info.version.to_string()
        )
        .into_owned(),
        UpdatePhase::Downloading(info) => t!(
            "update.status.downloading",
            version = info.version.to_string()
        )
        .into_owned(),
        UpdatePhase::Applying(info) => {
            t!("update.status.applying", version = info.version.to_string()).into_owned()
        }
        UpdatePhase::RestartRequired(_) => t!("update.status.restart_required").into_owned(),
        UpdatePhase::Error(_) => t!("settings.updates.check_error").into_owned(),
    };

    let status_element = if busy {
        ShimmerText::new(status_text)
            .id("updates-status-shimmer")
            .text_sm()
            .flex_1()
            .into_any_element()
    } else {
        div()
            .text_sm()
            .flex_1()
            .child(status_text)
            .into_any_element()
    };

    v_flex()
        .w_full()
        .gap_4()
        .child(section(
            "updates",
            t!("settings.updates.section").into_owned(),
        ))
        .child(row(
            "updates-current-version",
            t!("settings.updates.current_version").into_owned(),
            Label::new(format!("v{current}")).text_sm(),
        ))
        .child(row(
            "updates-check-on-startup",
            t!("settings.updates.check_on_startup").into_owned(),
            Switch::new("updates-check-on-startup")
                .checked(settings.draft.updates.check_on_startup)
                .accessibility_label(t!("settings.updates.check_on_startup").into_owned())
                .on_change(cx.listener(|client, checked: &bool, _, cx| {
                    if let Some(settings) = &mut client.settings {
                        settings.draft.updates.check_on_startup = *checked;
                    }
                    cx.notify();
                })),
        ))
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(status_element)
                .when(can_install, |row| {
                    row.child(
                        Button::new("settings-update-install")
                            .small()
                            .primary()
                            .label(t!("update.dialog.install_and_restart").into_owned())
                            .disabled(busy)
                            .map(feedback)
                            .on_click(cx.listener(|client, _, _, cx| {
                                client.open_update_dialog(cx);
                            })),
                    )
                })
                .when(!can_install, |row| {
                    row.child(
                        Button::new("settings-update-check")
                            .small()
                            .primary()
                            .label(t!("settings.updates.check_now").into_owned())
                            .disabled(busy || updater.restart_required())
                            .map(feedback)
                            .on_click(cx.listener(|client, _, _, cx| {
                                client.check_for_updates(true, cx);
                            })),
                    )
                })
                .child(
                    Button::new("settings-update-releases")
                        .small()
                        .label(t!("settings.updates.release_notes").into_owned())
                        .map(feedback)
                        .on_click(move |_, _, cx| cx.open_url(&release_url)),
                ),
        )
        .when_some(updater.manual_hint(), |panel, hint| {
            panel.child(div().text_xs().text_color(muted).child(hint))
        })
        .when_some(updater.error(), |panel, error| {
            panel.child(div().text_xs().text_color(danger).child(error.to_owned()))
        })
}
