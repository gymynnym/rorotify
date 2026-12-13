use crate::appearance::ui_size;
use gpui::{Div, Entity, SharedString, div, prelude::*};
use gpui_kit::component::{
    h_flex,
    label::Label,
    slider::{Slider, SliderState},
};

pub(super) fn section(id: &'static str, label: impl Into<SharedString>) -> Div {
    div().flex_shrink_0().pt_2().child(
        Label::new(label)
            .id(id)
            .font_weight(gpui::FontWeight::SEMIBOLD),
    )
}

pub(super) fn row(
    id: &'static str,
    label: impl Into<SharedString>,
    control: impl IntoElement,
) -> Div {
    h_flex()
        .w_full()
        .min_h(ui_size(32.))
        .flex_shrink_0()
        .gap_4()
        .child(
            div()
                .w(ui_size(148.))
                .flex_shrink_0()
                .child(Label::new(label).id(id).text_sm()),
        )
        .child(div().id(id).flex_1().min_w_0().child(control))
}

pub(super) fn slider_row(
    id: &'static str,
    label: impl Into<SharedString>,
    slider: &Entity<SliderState>,
    value: String,
) -> Div {
    let label: SharedString = label.into();
    row(
        id,
        label.clone(),
        h_flex()
            .gap_3()
            .child(Slider::new(slider).accessibility_label(label))
            .child(
                div()
                    .w(ui_size(56.))
                    .flex_shrink_0()
                    .child(Label::new(value).text_sm()),
            ),
    )
}
