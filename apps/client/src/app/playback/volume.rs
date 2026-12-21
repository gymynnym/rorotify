use crate::app::cursor::Target;
use crate::app::motion::{fade, present_popover};
use crate::appearance::ui_size;
use gpui::{
    Anchor, AnyElement, App, Bounds, Context, DispatchPhase, Entity, HitboxBehavior, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, RenderOnce, Task,
    WeakEntity, Window, anchored, canvas, deferred, div, prelude::*, px, relative,
};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme, Sizable,
        button::*,
        label::Label,
        slider::{SliderEvent, SliderState},
        v_flex,
    },
};
use rust_i18n::t;
use std::time::Duration;

use super::Playback;
use crate::{app::Client, integration::playback::PlaybackCommand};

const OPEN_DELAY: Duration = Duration::from_millis(120);
const CLOSE_DELAY: Duration = Duration::from_millis(300);
const POPOVER_PRIORITY: usize = 100;

pub(super) struct VolumeControl {
    audible: u8,
    pending: Option<u8>,
    sent: Option<u8>,
}

impl Default for VolumeControl {
    fn default() -> Self {
        Self::new(crate::config::Playback::DEFAULT_VOLUME)
    }
}

impl VolumeControl {
    pub(super) fn new(initial: u8) -> Self {
        let clamped = initial.min(100);
        Self {
            audible: if clamped > 0 {
                clamped
            } else {
                crate::config::Playback::DEFAULT_VOLUME
            },
            pending: None,
            sent: None,
        }
    }

    pub(super) fn in_flight(&self) -> bool {
        self.sent.is_some()
    }

    pub(super) fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn observe(&mut self, volume: Option<u8>) {
        if let Some(volume) = volume.filter(|volume| *volume > 0) {
            self.audible = volume.min(100);
        }
    }

    fn toggle_target(&self, volume: Option<u8>) -> Option<u8> {
        volume.map(|volume| if volume == 0 { self.audible } else { 0 })
    }
}

impl Client {
    pub(in crate::app) fn on_volume_slider(&mut self, event: &SliderEvent, cx: &mut Context<Self>) {
        match event {
            SliderEvent::Change(value) => {
                self.queue_volume_change(value.start().round().clamp(0., 100.) as u8, cx);
            }
            SliderEvent::Release(_) => self.flush_volume_slider(cx),
        }
    }

    fn queue_volume_change(&mut self, value: u8, cx: &mut Context<Self>) {
        self.playback.queue_volume(value);
        if self.volume_timer.is_none() {
            self.volume_timer = Some(cx.spawn(async move |client, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let _ = client.update(cx, |client, cx| client.flush_volume_slider(cx));
            }));
        }
        self.notify_playback(cx);
    }

    fn commit_volume_change(&mut self, value: u8, cx: &mut Context<Self>) {
        self.playback.queue_volume(value);
        self.flush_volume_slider(cx);
    }

    fn flush_volume_slider(&mut self, cx: &mut Context<Self>) {
        self.volume_timer = None;
        self.playback.flush_volume();
        self.notify_playback(cx);
    }
}

impl Playback {
    pub(crate) fn volume(&self) -> Option<u8> {
        let confirmed = self.state.volume?;
        Some(
            self.volume_control
                .pending
                .or(self.volume_control.sent)
                .unwrap_or(confirmed),
        )
    }

    pub(super) fn queue_volume(&mut self, volume: u8) {
        if self.state.volume.is_some() {
            self.volume_control.pending = Some(volume.min(100));
        }
    }

    pub(super) fn flush_volume(&mut self) {
        if self.busy {
            return;
        }
        if let Some(volume) = self.volume_control.pending.take()
            && self.state.volume.is_some_and(|current| current != volume)
            && self.dispatch(PlaybackCommand::Volume(volume)).is_some()
        {
            self.volume_control.sent = Some(volume);
        }
    }

    pub(super) fn finish_volume(&mut self, success: bool) -> Option<u8> {
        let volume = self.volume_control.sent.take()?;
        if success && self.state.volume.is_some() {
            self.state.volume = Some(volume);
            self.volume_control.observe(Some(volume));
            return Some(volume);
        }
        None
    }

    pub(super) fn reset_volume_requests(&mut self) {
        self.volume_control.pending = None;
        self.volume_control.sent = None;
    }

    fn toggle_mute(&mut self) {
        if let Some(volume) = self.volume_control.toggle_target(self.volume()) {
            self.send(PlaybackCommand::Volume(volume));
        }
    }
}

fn volume_at(y: Pixels, bounds: Bounds<Pixels>) -> u8 {
    let height = f32::from(bounds.size.height);
    if height <= 0. {
        return 0;
    }
    let ratio = (f32::from(bounds.bottom() - y) / height).clamp(0., 1.);
    (ratio * 100.).round() as u8
}

struct VolumePopoverState {
    client: WeakEntity<Client>,
    open: bool,
    hovering_trigger: bool,
    hovering_content: bool,
    dragging: bool,
    trigger_bounds: Bounds<Pixels>,
    epoch: usize,
    timer: Option<Task<()>>,
}

impl VolumePopoverState {
    fn new(client: WeakEntity<Client>) -> Self {
        Self {
            client,
            open: false,
            hovering_trigger: false,
            hovering_content: false,
            dragging: false,
            trigger_bounds: Bounds::default(),
            epoch: 0,
            timer: None,
        }
    }

    fn cancel_timer(&mut self) {
        self.epoch += 1;
        self.timer = None;
    }

    fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.open == open {
            return;
        }
        self.open = open;
        cx.notify();
        let _ = self.client.update(cx, |client, cx| {
            client.notify_playback(cx);
        });
    }

    fn schedule_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.cancel_timer();
            return;
        }
        self.cancel_timer();
        let epoch = self.epoch;
        self.timer = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(OPEN_DELAY).await;
            let _ = this.update(cx, |state, cx| {
                if state.epoch == epoch && state.hovering_trigger {
                    state.set_open(true, cx);
                }
            });
        }));
    }

    fn schedule_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open || self.hovering_trigger || self.hovering_content || self.dragging {
            return;
        }
        self.cancel_timer();
        let epoch = self.epoch;
        self.timer = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(CLOSE_DELAY).await;
            let _ = this.update(cx, |state, cx| {
                if state.epoch == epoch
                    && !state.hovering_trigger
                    && !state.hovering_content
                    && !state.dragging
                {
                    state.set_open(false, cx);
                }
            });
        }));
    }

    fn set_trigger_hover(&mut self, hovered: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.hovering_trigger = hovered;
        if hovered {
            self.schedule_open(window, cx);
        } else {
            self.schedule_close(window, cx);
        }
    }

    fn set_content_hover(&mut self, hovered: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.hovering_content = hovered;
        if hovered {
            self.cancel_timer();
            self.set_open(true, cx);
        } else {
            self.schedule_close(window, cx);
        }
    }

    fn set_dragging(&mut self, dragging: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.dragging = dragging;
        if dragging {
            self.cancel_timer();
        } else {
            self.schedule_close(window, cx);
        }
    }
}

#[derive(IntoElement)]
struct VolumePopover {
    client: WeakEntity<Client>,
    slider: Entity<SliderState>,
    enabled: bool,
    button: AnyElement,
}

impl RenderOnce for VolumePopover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let client_for_state = self.client.clone();
        let popover = window.use_keyed_state("volume-popover-state", cx, |_, _| {
            VolumePopoverState::new(client_for_state)
        });
        popover.update(cx, |state, cx| {
            state.client = self.client.clone();
            if !self.enabled && state.dragging {
                state.set_dragging(false, window, cx);
            }
        });
        let (open, dragging, trigger_bounds) = {
            let state = popover.read(cx);
            (state.open, state.dragging, state.trigger_bounds)
        };
        let value = self.slider.read(cx).value().start().round().clamp(0., 100.) as u8;
        let fraction = f32::from(value) / 100.;

        let bar_hover = window.use_keyed_state("volume-bar-hover", cx, |_, _| false);
        if !open && *bar_hover.read(cx) {
            bar_hover.update(cx, |hovered, _| *hovered = false);
        }
        let thumb_opacity = fade(
            "volume-thumb-fade",
            open && self.enabled && (*bar_hover.read(cx) || dragging),
            window,
            cx,
        );

        let trigger = div()
            .id("volume-popover-trigger")
            .relative()
            .on_hover(window.listener_for(&popover, |state, hovered, window, cx| {
                state.set_trigger_hover(*hovered, window, cx);
            }))
            .child(self.button)
            .child(
                canvas(
                    {
                        let popover = popover.clone();
                        move |bounds, _, cx| {
                            popover.update(cx, |state, _| {
                                state.trigger_bounds = bounds;
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );

        let enabled = self.enabled;
        let owner = self.client.clone();
        let slider = self.slider.clone();
        let drag_popover = popover.clone();
        let content_popover = popover.clone();
        let bar_hover_owner = self.client.clone();
        let Some(animated_popover) = present_popover(
            "volume-popover-presence",
            open,
            |cx| {
                let colors = cx.theme();
                let interaction = canvas(
                    |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                    move |bounds, hitbox, window, _| {
                        if !enabled {
                            return;
                        }
                        let down_owner = owner.clone();
                        let down_slider = slider.clone();
                        let down_popover = drag_popover.clone();
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            if phase == DispatchPhase::Bubble
                                && event.button == MouseButton::Left
                                && hitbox.is_hovered(window)
                            {
                                let next = volume_at(event.position.y, bounds);
                                down_slider.update(cx, |slider, cx| {
                                    slider.set_value(f32::from(next), window, cx);
                                });
                                down_popover.update(cx, |state, cx| {
                                    state.set_dragging(true, window, cx);
                                });
                                let _ = down_owner.update(cx, |client, cx| {
                                    client.point(Target::Volume, window, cx);
                                    client.queue_volume_change(next, cx);
                                });
                                cx.stop_propagation();
                            }
                        });

                        let move_owner = owner.clone();
                        let move_slider = slider.clone();
                        let move_popover = drag_popover.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                            if phase != DispatchPhase::Bubble || !move_popover.read(cx).dragging {
                                return;
                            }
                            if event.pressed_button != Some(MouseButton::Left) {
                                move_popover.update(cx, |state, cx| {
                                    state.set_dragging(false, window, cx);
                                });
                                let _ = move_owner.update(cx, |client, cx| {
                                    client.flush_volume_slider(cx);
                                });
                                return;
                            }
                            let next = volume_at(event.position.y, bounds);
                            move_slider.update(cx, |slider, cx| {
                                slider.set_value(f32::from(next), window, cx);
                            });
                            let _ = move_owner.update(cx, |client, cx| {
                                client.queue_volume_change(next, cx);
                            });
                        });

                        let up_owner = owner.clone();
                        let up_slider = slider.clone();
                        let up_popover = drag_popover.clone();
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                            if phase == DispatchPhase::Bubble
                                && event.button == MouseButton::Left
                                && up_popover.read(cx).dragging
                            {
                                let next = volume_at(event.position.y, bounds);
                                up_slider.update(cx, |slider, cx| {
                                    slider.set_value(f32::from(next), window, cx);
                                });
                                up_popover.update(cx, |state, cx| {
                                    state.set_dragging(false, window, cx);
                                });
                                let _ = up_owner.update(cx, |client, cx| {
                                    client.commit_volume_change(next, cx);
                                });
                            }
                        });
                    },
                )
                .absolute()
                .inset_0();

                let track = div()
                    .id("playback-volume-bar")
                    .relative()
                    .h(ui_size(140.))
                    .w(ui_size(24.))
                    .flex_none()
                    .flex()
                    .justify_center()
                    .aria_label(t!("playback.volume_aria").into_owned())
                    .when(enabled, |bar| bar.cursor_pointer())
                    .on_hover(move |inside, _, cx| {
                        bar_hover.update(cx, |hovered, cx| {
                            if *hovered != *inside {
                                *hovered = *inside;
                                cx.notify();
                                let _ = bar_hover_owner
                                    .update(cx, |client, cx| client.notify_playback(cx));
                            }
                        });
                    })
                    .child(
                        div()
                            .relative()
                            .w(ui_size(6.))
                            .h_full()
                            .rounded_full()
                            .overflow_hidden()
                            .bg(colors.slider_bar.opacity(0.2))
                            .child(
                                div()
                                    .absolute()
                                    .bottom_0()
                                    .left_0()
                                    .right_0()
                                    .h(relative(fraction))
                                    .rounded_full()
                                    .bg(if enabled {
                                        colors.slider_bar
                                    } else {
                                        colors.muted_foreground.opacity(0.4)
                                    }),
                            ),
                    )
                    .when(enabled && thumb_opacity > 0., |bar| {
                        let diameter = 6. + 6. * thumb_opacity;
                        bar.child(
                            div()
                                .absolute()
                                .bottom(relative(fraction))
                                .mb(ui_size(-diameter / 2.))
                                .size(ui_size(diameter))
                                .rounded_full()
                                .bg(colors.slider_thumb)
                                .border_1()
                                .border_color(colors.slider_bar)
                                .when(colors.shadow, |thumb| thumb.shadow_xs())
                                .opacity(thumb_opacity),
                        )
                    })
                    .child(interaction);

                let surface = v_flex()
                    .w(ui_size(48.))
                    .px_1()
                    .py_3()
                    .items_center()
                    .gap_2()
                    .bg(colors.popover)
                    .text_color(colors.popover_foreground)
                    .border_1()
                    .border_color(colors.border)
                    .rounded(colors.radius)
                    .when(colors.shadow, |popover| popover.shadow_md())
                    .child(
                        Label::new(format!("{value}%"))
                            .text_xs()
                            .whitespace_nowrap(),
                    )
                    .child(track);

                div()
                    .id("volume-popover-content")
                    .pb_1()
                    .occlude()
                    .on_hover(move |hovered, window, cx| {
                        content_popover.update(cx, |state, cx| {
                            state.set_content_hover(*hovered, window, cx);
                        });
                    })
                    .child(surface)
            },
            window,
            cx,
        ) else {
            return trigger;
        };

        trigger.child(
            deferred(
                anchored()
                    .anchor(Anchor::BottomCenter)
                    .position(trigger_bounds.top_center())
                    .snap_to_window_with_margin(px(8.))
                    .child(animated_popover),
            )
            .with_priority(POPOVER_PRIORITY),
        )
    }
}

pub(super) fn render(
    playback: &Playback,
    volume: &Entity<SliderState>,
    cx: &mut Context<Client>,
) -> impl IntoElement + use<> {
    let muted = playback.volume() == Some(0);
    let enabled = playback.volume().is_some();
    let button = Button::new("mute-volume")
        .ghost()
        .small()
        .rounded_full()
        .size(ui_size(32.))
        .p_0()
        .accessibility_label(
            if muted {
                t!("playback.unmute")
            } else {
                t!("playback.mute")
            }
            .into_owned(),
        )
        .toggled(muted)
        .map(crate::app::motion::feedback)
        .icon(if muted {
            IconName::VolumeX
        } else {
            IconName::Volume2
        })
        .disabled(!enabled)
        .target(Target::Volume, cx)
        .on_click(cx.listener(|client, _, _, cx| {
            client.playback.toggle_mute();
            client.notify_playback(cx);
        }))
        .into_any_element();

    VolumePopover {
        client: cx.entity().downgrade(),
        slider: volume.clone(),
        enabled,
        button,
    }
}

#[cfg(test)]
mod tests {
    use super::super::shared::tests::playback;
    use super::*;
    use crate::integration::playback::PlaybackEvent;

    #[test]
    fn slider_timer_dispatches_the_latest_value_without_a_release() {
        let (mut player, commands) = playback();
        player.state.volume = Some(50);
        player.queue_volume(20);
        player.queue_volume(38);
        assert_eq!(player.volume(), Some(38));
        assert!(commands.is_empty());
        player.flush_volume();
        let request = commands.try_recv().unwrap();
        assert!(matches!(request.command, PlaybackCommand::Volume(38)));
        player.apply(PlaybackEvent::CommandFinished(request.id));
        player.flush_volume();
        assert_eq!(player.volume(), Some(38));
        assert!(commands.is_empty());
    }

    #[test]
    fn a_busy_player_keeps_the_last_slider_value_and_rolls_back_failed_requests() {
        let (mut player, commands) = playback();
        player.state.volume = Some(25);
        player.send(PlaybackCommand::Seek(1200));
        let seek = commands.try_recv().unwrap();
        player.send(PlaybackCommand::Volume(60));
        player.send(PlaybackCommand::Volume(75));
        assert!(commands.is_empty());
        player.apply(PlaybackEvent::CommandFinished(seek.id));
        let first = commands.try_recv().unwrap();
        assert!(matches!(first.command, PlaybackCommand::Volume(75)));
        player.send(PlaybackCommand::Volume(80));
        player.send(PlaybackCommand::Volume(90));
        player.apply(PlaybackEvent::CommandFinished(first.id));
        let last = commands.try_recv().unwrap();
        assert!(matches!(last.command, PlaybackCommand::Volume(90)));
        player.apply(PlaybackEvent::CommandFailed {
            id: last.id,
            message: "offline".into(),
        });
        assert_eq!(player.volume(), Some(75));
        assert!(commands.is_empty());
    }

    #[test]
    fn mute_supersedes_unflushed_drag_and_device_changes_cancel_pending_volume() {
        let (mut player, commands) = playback();
        player.state.volume = Some(50);
        player.queue_volume(70);
        player.toggle_mute();
        let mute = commands.try_recv().unwrap();
        assert!(matches!(mute.command, PlaybackCommand::Volume(0)));
        player.apply(PlaybackEvent::CommandFinished(mute.id));
        player.flush_volume();
        assert!(commands.is_empty());
        player.queue_volume(80);
        player.apply(PlaybackEvent::State(Default::default()));
        player.flush_volume();
        assert_eq!(player.volume(), None);
        assert!(commands.is_empty());
    }

    #[test]
    fn mute_restores_last_audible_volume_after_external_changes() {
        let mut memory = VolumeControl::default();
        assert_eq!(memory.toggle_target(None), None);
        memory.observe(Some(35));
        assert_eq!(memory.toggle_target(Some(35)), Some(0));
        memory.observe(Some(0));
        assert_eq!(memory.toggle_target(Some(0)), Some(35));
        memory.observe(Some(75));
        memory.observe(None);
        memory.observe(Some(0));
        assert_eq!(memory.toggle_target(Some(0)), Some(75));
    }

    #[test]
    fn vertical_volume_maps_top_to_full_and_clamps_outside_bounds() {
        let bounds = Bounds::new(gpui::point(px(10.), px(20.)), gpui::size(px(24.), px(140.)));
        assert_eq!(volume_at(px(20.), bounds), 100);
        assert_eq!(volume_at(px(90.), bounds), 50);
        assert_eq!(volume_at(px(160.), bounds), 0);
        assert_eq!(volume_at(px(0.), bounds), 100);
        assert_eq!(volume_at(px(240.), bounds), 0);
        assert_eq!(
            volume_at(
                px(50.),
                Bounds::new(gpui::point(px(0.), px(0.)), gpui::size(px(24.), px(0.))),
            ),
            0
        );
    }
}
