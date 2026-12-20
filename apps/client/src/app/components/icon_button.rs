use crate::app::motion::{Action, feedback};
use crate::appearance::ui_size;
use gpui::{ElementId, SharedString, Styled};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    Icon, Sizable,
    button::{Button, ButtonVariants},
};

pub(in crate::app) fn leading_icon(icon: impl Into<Icon>) -> Icon {
    Icon::new(icon).mr_0p5()
}

pub(crate) fn icon_button(
    id: impl Into<ElementId>,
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

pub(crate) fn toggle_icon_button(
    id: impl Into<ElementId>,
    active: bool,
    outline_icon: IconName,
    filled_path: &'static str,
    off_icon: IconName,
    label: impl Into<SharedString>,
) -> Action {
    let label = label.into();
    let action = feedback(
        Button::new(id)
            .ghost()
            .small()
            .size(ui_size(28.))
            .p_0()
            .accessibility_label(label.clone()),
    )
    .tooltip(label);
    if active {
        action.icon_path(filled_path).hover_icon(off_icon)
    } else {
        action.icon(outline_icon).hover_icon_path(filled_path)
    }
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
