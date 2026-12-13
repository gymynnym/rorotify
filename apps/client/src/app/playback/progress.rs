use super::Playback;
use crate::appearance::ui_size;
use crate::{
    app::{Client, motion::fade},
    integration::playback::PlaybackCommand,
};
use gpui::{
    App, Bounds, Context, DispatchPhase, Div, Entity, HitboxBehavior, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, RenderOnce, WeakEntity, Window, canvas,
    div, prelude::*, relative,
};
use gpui_kit::component::{ActiveTheme, h_flex, label::Label, slider::SliderState};

fn ratio_at(x: Pixels, bounds: Bounds<Pixels>) -> f32 {
    let width = f32::from(bounds.size.width);
    if width <= 0. {
        return 0.;
    }
    (f32::from(x - bounds.left()) / width).clamp(0., 1.)
}

#[derive(IntoElement)]
struct SeekTrack {
    owner: WeakEntity<Client>,
    seek: Entity<SliderState>,
    fraction: f32,
    width_ratio: f32,
    enabled: bool,
    seeking: bool,
}

impl RenderOnce for SeekTrack {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hovered = window.use_keyed_state("seek-bar-hover", cx, |_, _| false);
        let thumb_opacity = fade(
            "seek-thumb-fade",
            self.enabled && (*hovered.read(cx) || self.seeking),
            window,
            cx,
        );
        let colors = cx.theme();
        let owner = self.owner.clone();
        let hover_owner = self.owner.clone();
        let seek_down = self.seek.clone();
        let seek_move = self.seek.clone();
        let seek_up = self.seek.clone();
        let enabled = self.enabled;
        let interaction = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                if !enabled {
                    return;
                }
                let down_owner = owner.clone();
                let down_seek = seek_down.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && event.button == MouseButton::Left
                        && hitbox.is_hovered(window)
                    {
                        let ratio = ratio_at(event.position.x, bounds);
                        down_seek.update(cx, |slider, cx| {
                            slider.set_value(ratio * 100., window, cx);
                        });
                        let _ = down_owner.update(cx, |client, cx| {
                            client.point(crate::app::cursor::Target::Seek, window, cx);
                            client.seeking = true;
                            client.notify_playback(cx);
                        });
                    }
                });
                let move_owner = owner.clone();
                let move_seek = seek_move.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    if !move_owner
                        .upgrade()
                        .is_some_and(|client| client.read(cx).seeking)
                    {
                        return;
                    }
                    if event.pressed_button != Some(MouseButton::Left) {
                        let _ = move_owner.update(cx, |client, cx| {
                            client.seeking = false;
                            client.notify_playback(cx);
                        });
                        return;
                    }
                    let ratio = ratio_at(event.position.x, bounds);
                    move_seek.update(cx, |slider, cx| {
                        slider.set_value(ratio * 100., window, cx);
                    });
                    let _ = move_owner.update(cx, |client, cx| {
                        client.notify_playback(cx);
                    });
                });
                let up_owner = owner.clone();
                let up_seek = seek_up.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && event.button == MouseButton::Left
                        && up_owner
                            .upgrade()
                            .is_some_and(|client| client.read(cx).seeking)
                    {
                        let ratio = ratio_at(event.position.x, bounds);
                        up_seek.update(cx, |slider, cx| {
                            slider.set_value(ratio * 100., window, cx);
                        });
                        let _ = up_owner.update(cx, |client, cx| {
                            client.seeking = false;
                            let duration = client.playback.duration();
                            if duration > 0 && client.playback.can_control() {
                                client.playback.send(PlaybackCommand::Seek(
                                    ((duration as f64 * ratio as f64) as u64)
                                        .min(duration.saturating_sub(1)),
                                ));
                            }
                            client.notify_playback(cx);
                        });
                    }
                });
            },
        )
        .absolute()
        .inset_0();

        h_flex()
            .id("playback-seek-bar")
            .relative()
            .w_0()
            .flex_grow(self.width_ratio)
            .min_w_0()
            .h(ui_size(16.))
            .mx_2()
            .items_center()
            .aria_label(rust_i18n::t!("playback.seek_aria").into_owned())
            .when(enabled, |bar| bar.cursor_pointer())
            .on_hover(move |inside, _, cx| {
                hovered.update(cx, |value, cx| {
                    if *value != *inside {
                        *value = *inside;
                        cx.notify();
                        let _ = hover_owner.update(cx, |client, cx| client.notify_playback(cx));
                    }
                });
            })
            .child(
                div()
                    .w_full()
                    .h(ui_size(4.))
                    .rounded_full()
                    .overflow_hidden()
                    .bg(colors.slider_bar.opacity(0.2))
                    .child(div().h_full().w(relative(self.fraction)).rounded_full().bg(
                        if enabled {
                            colors.slider_bar
                        } else {
                            colors.muted_foreground.opacity(0.4)
                        },
                    )),
            )
            .when(enabled && thumb_opacity > 0., |bar| {
                let diameter = 4. + 6. * thumb_opacity;
                bar.child(
                    div()
                        .absolute()
                        .top(ui_size(8. - diameter / 2.))
                        .left(relative(self.fraction))
                        .ml(ui_size(-diameter / 2.))
                        .size(ui_size(diameter))
                        .rounded_full()
                        .bg(colors.slider_thumb)
                        .border_1()
                        .border_color(colors.slider_bar)
                        .when(colors.shadow, |thumb| thumb.shadow_xs())
                        .opacity(thumb_opacity),
                )
            })
            .child(interaction)
    }
}

pub(super) fn render(
    playback: &Playback,
    seek: &Entity<SliderState>,
    seeking: bool,
    width_ratio: f32,
    cx: &mut Context<Client>,
) -> Div {
    let colors = cx.theme();
    let duration = playback.duration();
    let fraction = (seek.read(cx).value().start() / 100.).clamp(0., 1.);
    let enabled = playback.can_control()
        && duration > 0
        && playback.permits(&rorotify_gam::state::Action::Seek { position_ms: 0 });
    let displayed_ms = if seeking {
        ((duration as f64 * fraction as f64) as u64).min(duration)
    } else {
        playback.state.position()
    };
    let spacer = || div().w_0().flex_grow((1. - width_ratio) / 2.);
    let time = |ms| {
        Label::new(format_time(ms))
            .text_xs()
            .flex_shrink_0()
            .text_color(colors.muted_foreground)
    };
    h_flex()
        .w_full()
        .items_center()
        .child(spacer())
        .child(time(displayed_ms).id("elapsed-time"))
        .when(width_ratio > 0., |row| {
            row.child(SeekTrack {
                owner: cx.entity().downgrade(),
                seek: seek.clone(),
                fraction,
                width_ratio,
                enabled,
                seeking,
            })
        })
        .when(width_ratio == 0., |row| {
            row.child(
                Label::new("/")
                    .mx_2()
                    .text_xs()
                    .text_color(colors.muted_foreground),
            )
        })
        .child(time(duration).id("total-time"))
        .child(spacer())
}

pub(super) fn format_time(ms: u64) -> String {
    let seconds = ms / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl Client {
    pub(crate) fn sync_playback_sliders(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        if self.playback.busy {
            return;
        }
        if !self.seeking {
            let duration = self.playback.duration();
            let value = if duration == 0 {
                0.
            } else {
                self.playback.state.position() as f32 / duration as f32 * 100.
            };
            if (self.seek_slider.read(cx).value().start() - value).abs() > 0.01 {
                self.seek_slider
                    .update(cx, |slider, cx| slider.set_value(value, window, cx));
            }
        }
        if self.volume_timer.is_none() {
            let value = self.playback.volume().unwrap_or(0) as f32;
            if self.volume_slider.read(cx).value().start() != value {
                self.volume_slider
                    .update(cx, |slider, cx| slider.set_value(value, window, cx));
            }
        }
    }
}
