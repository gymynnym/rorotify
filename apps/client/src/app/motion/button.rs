use crate::app::{
    Client,
    cursor::{Click, Target},
};
use crate::appearance::ui_size;
use gpui::{
    App, ClickEvent, ElementId, MouseButton, RenderOnce, Transformation, Window, point, prelude::*,
    px, radians, size,
};
use gpui_kit::{
    assets::IconName,
    base::transition,
    component::{
        ActiveTheme, Disableable, Icon, Selectable,
        button::{Button, ButtonVariants},
    },
};
use std::rc::Rc;

#[derive(Clone, Copy, Default, PartialEq)]
enum Pointer {
    #[default]
    Rest,
    Hover,
    Pressed,
}

enum ButtonIcon {
    Named(IconName),
    Custom(gpui::SharedString),
}

#[derive(IntoElement)]
pub(in crate::app) struct Action {
    button: Button,
    target: Option<(Target, gpui::WeakEntity<Client>)>,
    click: Option<Rc<Click>>,
    icon: Option<ButtonIcon>,
    has_label: bool,
    hover_icon: Option<ButtonIcon>,
    icon_color: Option<gpui::Hsla>,
    icon_offset_x: gpui::Pixels,
    disabled: bool,
    large: bool,
    tooltip: Option<gpui::SharedString>,
}

pub(in crate::app) fn feedback(button: Button) -> Action {
    Action {
        button,
        target: None,
        click: None,
        icon: None,
        has_label: false,
        hover_icon: None,
        icon_color: None,
        icon_offset_x: px(0.),
        disabled: false,
        large: false,
        tooltip: None,
    }
}

impl Action {
    pub(in crate::app) fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(ButtonIcon::Named(icon));
        self
    }

    pub(in crate::app) fn icon_with_label(
        mut self,
        icon: IconName,
        label: impl Into<gpui::SharedString>,
        compact: bool,
    ) -> Self {
        let label = label.into();
        if compact {
            self.button = self.button.accessibility_label(label.clone());
            return self.icon(icon).tooltip(label);
        }
        self.button = self.button.label(label);
        self.has_label = true;
        self.icon(icon)
    }

    pub(in crate::app) fn icon_path(mut self, path: impl Into<gpui::SharedString>) -> Self {
        self.icon = Some(ButtonIcon::Custom(path.into()));
        self
    }

    pub(in crate::app) fn hover_icon(mut self, icon: IconName) -> Self {
        self.hover_icon = Some(ButtonIcon::Named(icon));
        self
    }

    pub(in crate::app) fn hover_icon_path(mut self, path: impl Into<gpui::SharedString>) -> Self {
        self.hover_icon = Some(ButtonIcon::Custom(path.into()));
        self
    }

    pub(in crate::app) fn icon_color(mut self, color: gpui::Hsla) -> Self {
        self.icon_color = Some(color);
        self
    }

    pub(in crate::app) fn icon_offset_x(mut self, offset: gpui::Pixels) -> Self {
        self.icon_offset_x = offset;
        self
    }

    pub(in crate::app) fn style(mut self, apply: impl FnOnce(Button) -> Button) -> Self {
        self.button = apply(self.button);
        self
    }

    pub(in crate::app) fn tooltip(mut self, label: impl Into<gpui::SharedString>) -> Self {
        self.tooltip = Some(label.into());
        self
    }

    pub(in crate::app) fn large_icon(mut self) -> Self {
        self.large = true;
        self
    }

    pub(in crate::app) fn disabled(mut self, disabled: bool) -> Self {
        self.button = self.button.disabled(disabled);
        self.disabled = disabled;
        self
    }

    pub(in crate::app) fn primary(mut self) -> Self {
        self.button = self.button.primary();
        self
    }

    pub(in crate::app) fn target(mut self, target: Target, cx: &gpui::Context<Client>) -> Self {
        self.target = Some((target, cx.entity().downgrade()));
        self
    }

    pub(in crate::app) fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Action {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let playback_toggle = matches!(self.target, Some((Target::Play, _)));
        let mut button = self
            .button
            .when_some(self.tooltip.clone(), |button, label| button.tooltip(label));
        if let Some(click) = self.click {
            if !self.disabled
                && let Some((target, owner)) = self.target
                && let Some(client) = owner.upgrade()
            {
                let cursor = &client.read(cx).cursor;
                cursor.register(target, &click);
                button = cursor.mark(target, button, cx).capture_any_mouse_down(
                    move |event, window, cx| {
                        if event.button == MouseButton::Left {
                            let _ = owner.update(cx, |client, cx| client.point(target, window, cx));
                        }
                    },
                );
            }
            button = button.on_click(move |event, window, cx| click(event, window, cx));
        }
        let mut wrapper = None;
        let mut hover = 0.;
        let mut press = 0.;
        let mut pulse = 0.;
        let mut pointer_state = Pointer::Rest;
        let reduce_motion = cx.reduce_motion();
        let needs_pointer = !reduce_motion || self.hover_icon.is_some();
        if needs_pointer && let Some(id) = button.interactivity().element_id.clone() {
            let pointer = window.use_keyed_state(
                ElementId::NamedChild(id.clone().into(), "motion-pointer".into()),
                cx,
                |_, _| Pointer::Rest,
            );
            let state = if self.disabled || window.last_input_was_keyboard() {
                Pointer::Rest
            } else {
                *pointer.read(cx)
            };
            pointer_state = state;
            if !reduce_motion {
                let tokens = cx.theme().motion_tokens();
                let timing = super::timing(tokens.duration_fast, window, cx);
                let selected = button.is_selected()
                    || matches!(
                        self.icon,
                        Some(ButtonIcon::Named(IconName::Pause | IconName::VolumeX))
                            | Some(ButtonIcon::Custom(_))
                    );
                let selection = transition(
                    (id.clone(), "selection"),
                    f32::from(selected),
                    timing.clone(),
                    window,
                    cx,
                );
                pulse = 4. * selection * (1. - selection);
                if self.icon.is_some() {
                    hover = transition(
                        (id.clone(), "hover"),
                        f32::from(state != Pointer::Rest),
                        timing.clone(),
                        window,
                        cx,
                    );
                }
                press = transition(
                    (id.clone(), "press"),
                    f32::from(state == Pointer::Pressed),
                    timing,
                    window,
                    cx,
                );
            }

            let hover_pointer = pointer.clone();
            let on_hover = move |inside: &bool, window: &mut Window, cx: &mut App| {
                let next = if *inside && !window.last_input_was_touch() {
                    Pointer::Hover
                } else {
                    Pointer::Rest
                };
                set_pointer(&hover_pointer, next, cx);
            };
            // Managed tooltips own the button's single GPUI hover listener.
            if self.tooltip.is_some() {
                wrapper = Some(
                    gpui::div()
                        .id((id, "hover-area"))
                        .flex_none()
                        .on_hover(on_hover),
                );
            } else if self.icon.is_some() {
                button = button.on_hover(on_hover);
            }
            if !self.disabled {
                let down = pointer.clone();
                let cancel = pointer.clone();
                button = button
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        set_pointer(&down, Pointer::Pressed, cx)
                    })
                    .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                        set_pointer(&cancel, Pointer::Rest, cx)
                    })
                    .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                        let next = if window.last_input_was_touch() {
                            Pointer::Rest
                        } else {
                            Pointer::Hover
                        };
                        set_pointer(&pointer, next, cx);
                    });
            }
        }
        let active_icon = if !self.disabled && pointer_state != Pointer::Rest {
            self.hover_icon.or(self.icon)
        } else {
            self.icon
        };
        let button = if let Some(icon) = active_icon {
            let transform = icon_transform(&icon, hover, press, pulse);
            let icon = match icon {
                ButtonIcon::Named(IconName::Play) if playback_toggle => {
                    Icon::empty().path(crate::assets::PLAY_FILLED_PATH)
                }
                ButtonIcon::Named(IconName::Pause) if playback_toggle => {
                    Icon::empty().path(crate::assets::PAUSE_FILLED_PATH)
                }
                ButtonIcon::Named(name) => Icon::new(name),
                ButtonIcon::Custom(path) => Icon::empty().path(path),
            }
            .transform(transform);
            let icon = if let Some(color) = self.icon_color {
                let color = if self.disabled {
                    color.opacity(0.45)
                } else {
                    color
                };
                icon.text_color(color)
            } else {
                icon
            };
            if self.has_label {
                button.icon(crate::app::components::leading_icon(icon))
            } else if self.large {
                button.child(icon.size(ui_size(20.)).flex_shrink_0())
            } else if self.icon_offset_x != px(0.) {
                button.child(
                    gpui::div()
                        .pl(self.icon_offset_x)
                        .child(icon.size(ui_size(16.)).flex_shrink_0()),
                )
            } else if self.icon_color.is_some() {
                button.child(icon.size(ui_size(16.)).flex_shrink_0())
            } else {
                button.icon(icon)
            }
        } else {
            button.opacity(1. - 0.22 * press - 0.12 * pulse)
        };
        match wrapper {
            Some(area) => area.child(button).into_any_element(),
            None => button.into_any_element(),
        }
    }
}

fn set_pointer(pointer: &gpui::Entity<Pointer>, next: Pointer, cx: &mut App) {
    if *pointer.read(cx) != next {
        pointer.update(cx, |value, cx| {
            *value = next;
            cx.notify();
        });
    }
}

fn icon_transform(icon: &ButtonIcon, hover: f32, press: f32, pulse: f32) -> Transformation {
    let direction = match icon {
        ButtonIcon::Named(IconName::ChevronRight | IconName::ArrowRight) => 1.,
        ButtonIcon::Named(IconName::ChevronLeft | IconName::ArrowLeft) => -1.,
        _ => 0.,
    };
    let rotation = match icon {
        ButtonIcon::Named(IconName::Settings | IconName::RefreshCw) => 0.45,
        ButtonIcon::Named(IconName::Sparkles | IconName::Compass) => -0.16,
        _ => 0.,
    };
    let scale = 1. + 0.05 * hover - 0.15 * press - 0.12 * pulse;
    Transformation::scale(size(scale, scale))
        .with_translation(point(px(direction * hover * 1.5), px(0.)))
        .with_rotation(radians(rotation * hover))
        .with_alpha(1. - press * 0.16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_buttons_move_the_label_to_a_tooltip_without_icon_spacing() {
        let action = |compact| {
            feedback(Button::new("search")).icon_with_label(IconName::Search, "Search", compact)
        };
        let expanded = action(false);
        assert!(expanded.has_label);
        assert!(expanded.tooltip.is_none());

        let compact = action(true);
        assert!(!compact.has_label);
        assert_eq!(compact.tooltip.as_deref(), Some("Search"));
        assert!(matches!(
            compact.icon,
            Some(ButtonIcon::Named(IconName::Search))
        ));
    }
}
