use super::{appearance, controller::SettingsTab, gam, performance, playback, updates, window};
use crate::app::{
    Client, Overlay,
    components::icon_button,
    motion::{Surface, enter, feedback},
};
use crate::appearance::ui_size;
use gpui::{Context, Div, Window, div, prelude::*, px};
use gpui_kit::component::{
    ActiveTheme,
    button::*,
    h_flex,
    label::Label,
    tab::{Tab, TabBar},
    v_flex,
};
use rust_i18n::t;

pub(in crate::app) fn overlay(client: &Client, window: &Window, cx: &mut Context<Client>) -> Div {
    let settings = client
        .settings
        .as_ref()
        .expect("settings are initialized before opening");
    let close = icon_button(
        "close-settings",
        gpui_kit::assets::IconName::X,
        t!("common.close").into_owned(),
    )
    .on_click(cx.listener(|client, _, window, cx| {
        client.overlay = Overlay::None;
        client.settings = None;
        client.focus.focus(window, cx);
        cx.notify();
    }));
    let active_tab = settings.tab;
    let body = match active_tab {
        SettingsTab::Appearance => appearance::render(client, settings, cx),
        SettingsTab::Window => window::render(settings, cx),
        SettingsTab::Playback => playback::render(client, settings, cx),
        SettingsTab::Performance => performance::render(settings, cx),
        SettingsTab::Gam => gam::render(client, settings, cx),
        SettingsTab::Updates => updates::render(client, settings, cx),
    };
    let popup = v_flex()
        .id("settings-dialog")
        .w(ui_size(620.))
        .max_w(gpui::relative(0.96))
        .h(px(
            (f32::from(window.viewport_size().height) - 80.).clamp(300., 760.)
        ))
        .rounded(cx.theme().radius_lg)
        .overflow_hidden()
        .when(cx.theme().shadow, |dialog| dialog.shadow_lg())
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            h_flex()
                .h(ui_size(48.))
                .px_4()
                .flex_shrink_0()
                .justify_between()
                .child(Label::new(t!("common.settings").into_owned()))
                .child(close),
        )
        .child(
            div()
                .px_4()
                .flex_shrink_0()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(
                    TabBar::new("settings-tabs")
                        .underline()
                        .selected_index(active_tab.index())
                        .on_click(cx.listener(|client, index: &usize, _, cx| {
                            let tab = SettingsTab::from_index(*index);
                            if let Some(settings) = &mut client.settings {
                                settings.tab = tab;
                            }
                            if tab == SettingsTab::Playback {
                                client.playback.refresh_devices();
                                client.check_soloist(cx);
                            }
                            cx.notify();
                        }))
                        .children(
                            SettingsTab::ALL
                                .into_iter()
                                .map(|tab| Tab::new().label(tab.label())),
                        ),
                ),
        )
        .child(
            v_flex()
                .id(("settings-content", active_tab.index()))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_4()
                .gap_5()
                .when_some(client.config.error.as_ref(), |form, error| {
                    form.child(
                        Label::new(error.clone())
                            .text_sm()
                            .text_color(cx.theme().danger),
                    )
                })
                .child(body)
                .when_some(settings.error.as_ref(), |form, error| {
                    form.child(
                        Label::new(error.clone())
                            .text_sm()
                            .text_color(cx.theme().danger),
                    )
                }),
        )
        .child(
            h_flex()
                .h(ui_size(56.))
                .flex_shrink_0()
                .px_4()
                .gap_2()
                .justify_end()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(
                    Button::new("cancel-settings")
                        .label(t!("common.cancel").into_owned())
                        .map(feedback)
                        .on_click(cx.listener(|client, _, window, cx| {
                            client.overlay = Overlay::None;
                            client.settings = None;
                            client.focus.focus(window, cx);
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("save-settings")
                        .primary()
                        .label(t!("common.save").into_owned())
                        .map(feedback)
                        .disabled(client.config.is_blocked())
                        .on_click(
                            cx.listener(|client, _, window, cx| client.apply_settings(window, cx)),
                        ),
                ),
        );
    let dismiss = cx.listener(|client, _: &gpui::ClickEvent, window, cx| {
        client.overlay = Overlay::None;
        client.settings = None;
        client.focus.focus(window, cx);
        cx.notify();
    });
    div().absolute().inset_0().occlude().child(
        gpui_kit::base::Dialog::new(cx)
            .focus_handle(settings.focus.clone())
            .accessibility_label(t!("common.settings").into_owned())
            .close_on_backdrop_press(false)
            .backdrop(div().absolute().inset_0().occlude().child(enter(
                "settings-backdrop",
                Surface::Backdrop,
                div().absolute().inset_0().bg(gpui::rgba(0x00000080)),
            )))
            .popup(enter("settings-surface", Surface::Dialog, popup.occlude()))
            .on_ok(|_, _, _| false)
            .on_cancel(move |event, window, cx| {
                dismiss(event, window, cx);
                true
            }),
    )
}
