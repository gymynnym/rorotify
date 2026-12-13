use crate::appearance::{small_radius, ui_size};
use gpui::{App, Div, prelude::*};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::{Icon, Sizable, h_flex};

pub(crate) fn artwork(edge: f32, cx: &App) -> Div {
    h_flex()
        .size(ui_size(edge))
        .flex_shrink_0()
        .justify_center()
        .rounded(small_radius(cx.theme().radius))
        .bg(cx.theme().muted)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            Icon::new(IconName::Image)
                .with_size(gpui_kit::component::Size::Medium)
                .text_color(cx.theme().muted_foreground),
        )
}
