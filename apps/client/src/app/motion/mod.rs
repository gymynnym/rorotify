mod button;
mod highlight;
mod offset;

use gpui::{App, ElementId, IntoElement, RenderOnce, Styled, Window, point, px};
use gpui_kit::{
    base::{Presence, Transition, transition},
    component::ActiveTheme,
};

pub(super) use button::{Action, feedback};
pub(super) use highlight::highlight;

pub(in crate::app) fn fade(
    id: impl Into<ElementId>,
    visible: bool,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let policy = smooth(cx.theme().motion_tokens().duration_normal, window, cx);
    transition(id.into(), f32::from(visible), policy, window, cx)
}

#[derive(Clone, Copy)]
pub(in crate::app) enum PopoverOrigin {
    Below,
    Above,
}

pub(in crate::app) fn present_popover<E: IntoElement + Styled + 'static>(
    id: impl Into<ElementId>,
    open: bool,
    child: impl FnOnce(&App) -> E,
    window: &mut Window,
    cx: &mut App,
) -> Option<impl IntoElement> {
    present_popover_from(id, open, PopoverOrigin::Below, child, window, cx)
}

pub(in crate::app) fn present_popover_from<E: IntoElement + Styled + 'static>(
    id: impl Into<ElementId>,
    open: bool,
    origin: PopoverOrigin,
    child: impl FnOnce(&App) -> E,
    window: &mut Window,
    cx: &mut App,
) -> Option<impl IntoElement> {
    let (duration, travel) = {
        let tokens = cx.theme().motion_tokens();
        let duration = if open {
            tokens.duration_slow
        } else {
            tokens.duration_normal
        };
        (
            duration,
            tokens.distance_medium.to_pixels(window.rem_size()),
        )
    };
    let policy = smooth(duration, window, cx);
    let sample = Presence::new(id.into(), open)
        .transition(policy)
        .sample(window, cx);
    if !sample.should_render() {
        return None;
    }
    let remaining = 1. - sample.progress;
    let content = if remaining > 0. {
        child(cx).opacity(sample.progress)
    } else {
        child(cx)
    };
    let delta = match origin {
        PopoverOrigin::Below => point(px(0.), travel * remaining),
        PopoverOrigin::Above => point(px(0.), -travel * remaining),
    };
    Some(offset::Offset::new(content, delta))
}

fn smooth(duration: std::time::Duration, window: &Window, cx: &App) -> Transition {
    let duration = if window.last_input_was_keyboard() {
        std::time::Duration::ZERO
    } else {
        duration
    };
    Transition::new(duration).easing(cx.theme().motion_tokens().easing_move.clone())
}

fn timing(duration: std::time::Duration, window: &Window, cx: &App) -> Transition {
    let duration = if window.last_input_was_keyboard() {
        std::time::Duration::ZERO
    } else {
        duration
    };
    Transition::new(duration).easing(cx.theme().motion_tokens().easing_enter.clone())
}

#[derive(Clone, Copy)]
pub(super) enum Surface {
    Page,
    Search,
    Sidebar { right: bool },
    Dialog,
    Backdrop,
    Notice,
}

pub(super) fn enter<E: IntoElement + Styled + 'static>(
    id: impl Into<ElementId>,
    surface: Surface,
    child: E,
) -> impl IntoElement {
    Entrance {
        id: id.into(),
        surface,
        child,
    }
}

#[derive(IntoElement)]
struct Entrance<E: IntoElement + Styled + 'static> {
    id: ElementId,
    surface: Surface,
    child: E,
}

impl<E: IntoElement + Styled + 'static> RenderOnce for Entrance<E> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().motion_tokens();
        let duration = match self.surface {
            Surface::Dialog | Surface::Backdrop | Surface::Sidebar { .. } => tokens.duration_slow,
            Surface::Search => tokens.duration_fast,
            _ => tokens.duration_normal,
        };
        let short = tokens.distance_short.to_pixels(window.rem_size());
        let medium = tokens.distance_medium.to_pixels(window.rem_size());
        let (x, y, initial_opacity) = match self.surface {
            Surface::Sidebar { right } => (if right { medium } else { -medium }, px(0.), 0.45),
            Surface::Page => (px(0.), short, 0.55),
            Surface::Dialog => (px(0.), medium, 0.),
            Surface::Search => (px(0.), -short, 0.),
            Surface::Notice => (px(0.), short, 0.),
            Surface::Backdrop => (px(0.), px(0.), 0.),
        };
        let transition = match self.surface {
            Surface::Sidebar { .. } => {
                Transition::new(duration).easing(tokens.easing_enter.clone())
            }
            _ => timing(duration, window, cx),
        };
        let phase = Presence::new(self.id, true)
            .transition(transition)
            .sample(window, cx);
        let remaining = 1. - phase.progress;
        let child = if remaining > 0. {
            self.child.opacity(1. - remaining * (1. - initial_opacity))
        } else {
            self.child
        };
        offset::Offset::new(child, point(x * remaining, y * remaining))
    }
}
