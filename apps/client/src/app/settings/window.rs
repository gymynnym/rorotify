use super::{
    controller::Settings,
    controls::{row, section, slider_row},
};
use crate::app::Client;
use gpui::{Context, Div, prelude::*};
use gpui_kit::component::{Sizable, h_flex, input::Input, label::Label, switch::Switch, v_flex};
use rust_i18n::t;

pub(super) fn render(settings: &Settings, cx: &mut Context<Client>) -> Div {
    v_flex()
        .w_full()
        .gap_4()
        .map(|form| window_section(form, settings, cx))
        .map(|form| sidebar_section(form, settings, cx))
}

fn window_section(form: Div, settings: &Settings, cx: &mut Context<Client>) -> Div {
    form.child(section(
        "window",
        t!("settings.window.section").into_owned(),
    ))
    .child(slider_row(
        "window-zoom",
        t!("settings.window.zoom").into_owned(),
        &settings.window_zoom,
        format!("{:.0}%", settings.window_zoom.read(cx).value().start()),
    ))
    .child(row(
        "restore-bounds",
        t!("settings.window.restore_bounds").into_owned(),
        Switch::new("restore-window")
            .checked(settings.draft.window.restore_bounds)
            .accessibility_label(t!("settings.window.restore_bounds_aria").into_owned())
            .on_change(cx.listener(|client, checked: &bool, _, cx| {
                if let Some(settings) = &mut client.settings {
                    settings.draft.window.restore_bounds = *checked;
                }
                cx.notify();
            })),
    ))
    .child(row(
        "window-size",
        t!("settings.window.size").into_owned(),
        h_flex()
            .gap_3()
            .child(
                Input::new(&settings.window_width)
                    .small()
                    .aria_label(t!("settings.window.width_aria").into_owned()),
            )
            .child(Label::new("×"))
            .child(
                Input::new(&settings.window_height)
                    .small()
                    .aria_label(t!("settings.window.height_aria").into_owned()),
            ),
    ))
    .child(row(
        "window-position",
        t!("settings.window.position").into_owned(),
        h_flex()
            .gap_3()
            .child(
                Input::new(&settings.window_x)
                    .small()
                    .aria_label(t!("settings.window.x_aria").into_owned()),
            )
            .child(Label::new(","))
            .child(
                Input::new(&settings.window_y)
                    .small()
                    .aria_label(t!("settings.window.y_aria").into_owned()),
            ),
    ))
    .child(row(
        "window-maximized",
        t!("settings.window.maximized").into_owned(),
        Switch::new("window-maximized")
            .checked(settings.draft.window.maximized)
            .accessibility_label(t!("settings.window.maximized_aria").into_owned())
            .on_change(cx.listener(|client, checked: &bool, _, cx| {
                if let Some(settings) = &mut client.settings {
                    settings.draft.window.maximized = *checked;
                }
                cx.notify();
            })),
    ))
}

fn sidebar_section(form: Div, settings: &Settings, cx: &mut Context<Client>) -> Div {
    form.child(section(
        "sidebars",
        t!("settings.sidebars.section").into_owned(),
    ))
    .child(row(
        "sidebar-collapse-library",
        t!("settings.sidebars.collapse_library").into_owned(),
        Switch::new("collapse-library")
            .checked(settings.draft.sidebars.library.collapsed)
            .accessibility_label(t!("settings.sidebars.collapse_library").into_owned())
            .on_change(cx.listener(|client, checked: &bool, _, cx| {
                if let Some(settings) = &mut client.settings {
                    settings.draft.sidebars.library.collapsed = *checked;
                }
                cx.notify();
            })),
    ))
    .child(slider_row(
        "sidebar-library-width",
        t!("settings.sidebars.library_width").into_owned(),
        &settings.library_width,
        format!("{:.0}px", settings.library_width.read(cx).value().start()),
    ))
    .child(row(
        "sidebar-collapse-queue",
        t!("settings.sidebars.collapse_queue").into_owned(),
        Switch::new("collapse-queue")
            .checked(settings.draft.sidebars.queue.collapsed)
            .accessibility_label(t!("settings.sidebars.collapse_queue").into_owned())
            .on_change(cx.listener(|client, checked: &bool, _, cx| {
                if let Some(settings) = &mut client.settings {
                    settings.draft.sidebars.queue.collapsed = *checked;
                }
                cx.notify();
            })),
    ))
    .child(slider_row(
        "sidebar-queue-width",
        t!("settings.sidebars.queue_width").into_owned(),
        &settings.queue_width,
        format!("{:.0}px", settings.queue_width.read(cx).value().start()),
    ))
}
