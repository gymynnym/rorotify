use super::{
    controller::Settings,
    controls::{row, section, slider_row},
};
use crate::app::{Client, components::leading_icon, motion::feedback};
use crate::config::AudioQuality;
use crate::integration::playback::PlaybackCommand;
use gpui::{Anchor, Context, Div, div, prelude::*};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme, Disableable, Selectable, Sizable,
        button::*,
        h_flex,
        label::Label,
        menu::{DropdownMenu, PopupMenuItem},
        switch::Switch,
        v_flex,
    },
};
use rust_i18n::t;

pub(super) fn render(client: &Client, settings: &Settings, cx: &mut Context<Client>) -> Div {
    v_flex()
        .w_full()
        .gap_4()
        .child(section(
            "playback",
            t!("settings.playback.section").into_owned(),
        ))
        .child(row(
            "playback-device",
            t!("settings.playback.device").into_owned(),
            device_selector(client, cx),
        ))
        .child(row(
            "playback-audio-quality",
            t!("settings.playback.audio_quality").into_owned(),
            v_flex()
                .w_full()
                .items_start()
                .gap_1()
                .child(audio_quality_selector(
                    settings.draft.playback.audio_quality,
                    cx,
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(t!("settings.playback.quality_hint").into_owned()),
                ),
        ))
        .child(row(
            "playback-external-device-queue",
            t!("settings.playback.external_device_queue").into_owned(),
            Switch::new("external-device-queue")
                .checked(settings.draft.playback.external_device_queue)
                .accessibility_label(t!("settings.playback.external_device_queue").into_owned())
                .on_change(cx.listener(|client, checked: &bool, _, cx| {
                    if let Some(settings) = &mut client.settings {
                        settings.draft.playback.external_device_queue = *checked;
                    }
                    cx.notify();
                })),
        ))
        .child(slider_row(
            "playback-progress-width",
            t!("settings.playback.progress_width").into_owned(),
            &settings.progress_width,
            format!(
                "{:.0}%",
                settings.progress_width.read(cx).value().start() * 100.
            ),
        ))
        .child(super::soloist::render(client, cx))
}

fn audio_quality_selector(
    current: AudioQuality,
    cx: &mut Context<Client>,
) -> impl IntoElement + use<> {
    let client = cx.entity().downgrade();
    let label = |quality| {
        match quality {
            AudioQuality::SpotifyDefault => t!("settings.playback.quality_default"),
            AudioQuality::Normal => t!("settings.playback.quality_normal"),
            AudioQuality::High => t!("settings.playback.quality_high"),
            AudioQuality::VeryHigh => t!("settings.playback.quality_very_high"),
            AudioQuality::Lossless => t!("settings.playback.quality_lossless"),
        }
        .into_owned()
    };
    Button::new("settings-audio-quality")
        .small()
        .label(label(current))
        .dropdown_caret(true)
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |mut menu, _, _| {
            for quality in [
                AudioQuality::SpotifyDefault,
                AudioQuality::Normal,
                AudioQuality::High,
                AudioQuality::VeryHigh,
                AudioQuality::Lossless,
            ] {
                let target = client.clone();
                menu = menu.item(
                    PopupMenuItem::new(label(quality))
                        .checked(current == quality)
                        .on_click(move |_, _, cx| {
                            let _ = target.update(cx, |client, cx| {
                                if let Some(settings) = &mut client.settings {
                                    settings.draft.playback.audio_quality = quality;
                                }
                                cx.notify();
                            });
                        }),
                );
            }
            menu
        })
}

fn device_selector(client: &Client, cx: &mut Context<Client>) -> Div {
    let colors = cx.theme();
    let muted_fg = colors.muted_foreground;
    let danger = colors.danger;
    let gam_active = client.playback.gam_active();
    let owned = client.playback.local_session_active();
    let loading = client.playback.devices_loading();
    let error = client.playback.devices_error().map(str::to_owned);
    let active_id = client
        .playback
        .active_device()
        .map(|device| device.id.clone());
    let devices = client.playback.devices().to_vec();

    let refresh_button = Button::new("settings-playback-devices-refresh")
        .small()
        .icon(leading_icon(IconName::RefreshCw))
        .label(t!("common.refresh").into_owned())
        .disabled(gam_active)
        .map(feedback)
        .on_click(cx.listener(|client, _, _, cx| {
            client.playback.refresh_devices();
            cx.notify();
        }));

    let mut container = v_flex().w_full().gap_2();

    if gam_active {
        return container.child(
            Label::new(t!("gam.error.device_locked").into_owned())
                .text_xs()
                .text_color(muted_fg),
        );
    }

    if loading && devices.is_empty() {
        container = container.child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .gap_2()
                .child(
                    gpui_kit::component::shimmer::ShimmerText::new(
                        t!("playback.devices.loading").into_owned(),
                    )
                    .id("settings-devices-loading-shimmer")
                    .text_sm()
                    .text_color(muted_fg),
                )
                .child(refresh_button),
        );
        return container;
    }

    if devices.is_empty() {
        let (message, color) = match error {
            Some(message) => (message, danger),
            None => (t!("playback.devices.none_available").into_owned(), muted_fg),
        };
        return container.child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Label::new(message).text_xs().text_color(color)),
                )
                .child(refresh_button),
        );
    }

    let mut list = h_flex().w_full().flex_wrap().gap_1();
    for (index, device) in devices.into_iter().enumerate() {
        let selected = device.active || active_id.as_deref() == Some(device.id.as_str());
        let disabled = device.restricted || (owned && device.id == "@soloist");
        let device_id = device.id;
        list = list.child(
            Button::new(("settings-playback-device", index))
                .small()
                .icon(leading_icon(IconName::Speaker))
                .label(device.name)
                .when(selected, |button| button.primary())
                .selected(selected)
                .toggled(selected)
                .disabled(disabled)
                .map(feedback)
                .on_click(cx.listener(move |client, _, _, cx| {
                    client
                        .playback
                        .send(PlaybackCommand::Transfer(device_id.clone()));
                    client.notify_playback(cx);
                    cx.notify();
                })),
        );
    }
    list = list.child(refresh_button);

    container = container.child(list);
    if let Some(message) = error {
        container = container.child(Label::new(message).text_xs().text_color(danger));
    }
    container
}
