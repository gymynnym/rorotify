use crate::app::motion::{Surface, enter};
use crate::appearance::ui_size;
use gpui::{App, Div, prelude::*};
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::{h_flex, label::Label, v_flex};

pub(crate) fn dialog(
    title: impl Into<gpui::SharedString>,
    content: Div,
    close: impl IntoElement,
    cx: &App,
) -> Div {
    let title = title.into();
    let colors = cx.theme();
    h_flex()
        .absolute()
        .inset_0()
        .occlude()
        .justify_center()
        .child(enter(
            "gam-backdrop",
            Surface::Backdrop,
            gpui::div().absolute().inset_0().bg(gpui::rgba(0x00000080)),
        ))
        .child(enter(
            title.clone(),
            Surface::Dialog,
            v_flex()
                .w(ui_size(520.))
                .max_w(gpui::relative(0.96))
                .max_h(gpui::relative(0.85))
                .rounded(colors.radius_lg)
                .min_w_0()
                .occlude()
                .when(colors.shadow, |dialog| dialog.shadow_lg())
                .bg(colors.popover)
                .border_1()
                .border_color(colors.border)
                .child(
                    h_flex()
                        .h(ui_size(36.))
                        .px_3()
                        .justify_between()
                        .border_b_1()
                        .border_color(colors.border)
                        .child(Label::new(title))
                        .child(close),
                )
                .child(
                    v_flex()
                        .id("gam-dialog-content")
                        .min_h_0()
                        .overflow_y_scroll()
                        .items_center()
                        .p_4()
                        .gap_4()
                        .child(content),
                ),
        ))
}
