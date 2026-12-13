use crate::app::motion::{Action, feedback};
use crate::appearance::ui_size;
use gpui::{SharedString, Styled};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    Sizable,
    button::{Button, ButtonVariants},
};

pub(crate) fn icon_button(
    id: &'static str,
    icon: IconName,
    label: impl Into<SharedString>,
) -> Action {
    let label = label.into();
    feedback(
        Button::new(id)
            .ghost()
            .small()
            .size(ui_size(28.))
            .p_0()
            .accessibility_label(label.clone()),
    )
    .tooltip(label)
    .icon(icon)
}

pub(crate) fn sidebar_logo_button(
    id: &'static str,
    path: &'static str,
    label: impl Into<SharedString>,
) -> Action {
    let label = label.into();
    feedback(
        Button::new(id)
            .ghost()
            .size(ui_size(40.))
            .min_w(ui_size(40.))
            .min_h(ui_size(40.))
            .max_w(ui_size(40.))
            .max_h(ui_size(40.))
            .flex_none()
            .p(ui_size(10.))
            .accessibility_label(label.clone()),
    )
    .tooltip(label)
    .icon_path(path)
    .large_icon()
}
