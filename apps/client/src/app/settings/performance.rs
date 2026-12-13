use super::{
    controller::Settings,
    controls::{row, section},
};
use crate::app::{Client, motion::feedback};
use gpui::{Context, Div, div, prelude::*};
use gpui_kit::component::{
    Sizable, button::*, h_flex, input::Input, label::Label, switch::Switch, v_flex,
};
use rust_i18n::t;

pub(super) fn render(settings: &Settings, cx: &mut Context<Client>) -> Div {
    let (usage, clearing) = crate::app::artwork::usage(cx);
    v_flex()
        .w_full()
        .gap_4()
        .child(section("cache", t!("settings.cache.section").into_owned()))
        .child(row(
            "cache-enabled",
            t!("settings.cache.enabled").into_owned(),
            Switch::new("artwork-cache-enabled")
                .checked(settings.draft.cache.artwork.enabled)
                .accessibility_label(t!("settings.cache.enabled").into_owned())
                .on_change(cx.listener(|client, checked: &bool, _, cx| {
                    if let Some(settings) = &mut client.settings {
                        settings.draft.cache.artwork.enabled = *checked;
                    }
                    cx.notify();
                })),
        ))
        .child(row(
            "cache-memory",
            t!("settings.cache.memory_limit").into_owned(),
            Input::new(&settings.memory_size)
                .small()
                .aria_label(t!("settings.cache.memory_limit_aria").into_owned()),
        ))
        .child(row(
            "cache-disk",
            t!("settings.cache.disk_limit").into_owned(),
            Input::new(&settings.disk_size)
                .small()
                .aria_label(t!("settings.cache.disk_limit_aria").into_owned()),
        ))
        .child(row(
            "cache-usage",
            t!("settings.cache.current_usage").into_owned(),
            h_flex()
                .gap_2()
                .justify_between()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Label::new(usage).text_sm().truncate()),
                )
                .child(
                    Button::new("clear-artwork-cache")
                        .small()
                        .label(
                            if clearing {
                                t!("settings.cache.clearing")
                            } else {
                                t!("settings.cache.clear")
                            }
                            .into_owned(),
                        )
                        .map(feedback)
                        .disabled(clearing)
                        .on_click(cx.listener(|_, _, _, cx| {
                            crate::app::artwork::clear(cx);
                            cx.notify();
                        })),
                ),
        ))
}
