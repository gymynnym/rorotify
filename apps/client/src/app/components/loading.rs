use crate::appearance::{small_radius, ui_size};
use gpui::{App, Div, div, prelude::*};
use gpui_kit::component::{ActiveTheme, h_flex, skeleton::Skeleton, v_flex};

pub(in crate::app) fn rows(collapsed: bool, count: usize, cx: &App) -> Div {
    let radius = small_radius(cx.theme().radius);
    v_flex()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .gap_2()
        .children((0..count).map(move |_| {
            h_flex()
                .h(ui_size(52.))
                .px_3()
                .gap_3()
                .when(collapsed, |row| row.px_1().justify_center())
                .child(
                    Skeleton::new()
                        .size(ui_size(36.))
                        .flex_shrink_0()
                        .rounded(radius),
                )
                .when(!collapsed, |row| {
                    row.child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_2()
                            .child(Skeleton::new().w_full().h(ui_size(12.)).rounded(radius))
                            .child(
                                Skeleton::new()
                                    .w(gpui::relative(0.65))
                                    .h(ui_size(10.))
                                    .rounded(radius),
                            ),
                    )
                })
        }))
}
pub(in crate::app) fn library(list: bool, columns: usize, edge: f32, cx: &App) -> Div {
    if list {
        return div()
            .flex_1()
            .min_h_0()
            .px_4()
            .overflow_hidden()
            .child(rows(false, 8, cx));
    }
    let radius = small_radius(cx.theme().radius);
    div().flex_1().min_h_0().px_4().overflow_hidden().child(
        div()
            .grid()
            .grid_cols(columns as u16)
            .gap_4()
            .children((0..columns * 2).map(move |_| {
                v_flex()
                    .w(ui_size(edge))
                    .gap_2()
                    .child(Skeleton::new().size(ui_size(edge)).rounded(radius))
                    .child(Skeleton::new().w_full().h(ui_size(14.)).rounded(radius))
                    .child(
                        Skeleton::new()
                            .w(gpui::relative(0.7))
                            .h(ui_size(12.))
                            .rounded(radius),
                    )
            })),
    )
}
