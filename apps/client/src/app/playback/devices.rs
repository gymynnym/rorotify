use super::Playback;
use crate::app::{
    Client,
    components::leading_icon,
    cursor::{Cursor, Target},
    motion::present_popover,
};
use crate::appearance::ui_size;
use crate::integration::playback::PlaybackCommand;
use gpui::{
    Anchor, AnyElement, App, Bounds, Context, DispatchPhase, IntoElement, MouseDownEvent, Pixels,
    RenderOnce, WeakEntity, Window, anchored, canvas, deferred, div, prelude::*, px,
};
use gpui_kit::{
    assets::IconName,
    component::{ActiveTheme, Disableable, Sizable, button::*, h_flex, label::Label, v_flex},
};
use rust_i18n::t;

const POPOVER_PRIORITY: usize = 100;

#[derive(Default)]
struct DevicePopoverState {
    open: bool,
    trigger_bounds: Bounds<Pixels>,
    popover_bounds: Bounds<Pixels>,
}

#[derive(IntoElement)]
struct DevicePopover {
    client: WeakEntity<Client>,
    enabled: bool,
    label: String,
    focus: gpui::FocusHandle,
    cursor_mark_active: bool,
}

impl RenderOnce for DevicePopover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state("playback-devices-popover", cx, |_, _| {
            DevicePopoverState::default()
        });
        if !self.enabled && state.read(cx).open {
            state.update(cx, |popover, _| popover.open = false);
        }
        let open = self.enabled && state.read(cx).open;
        let trigger_bounds = state.read(cx).trigger_bounds;

        let toggle_state = state.clone();
        let toggle_client = self.client.clone();
        let toggle = move |window: &mut Window, cx: &mut App| {
            let next = !toggle_state.read(cx).open;
            toggle_state.update(cx, |popover, cx| {
                popover.open = next;
                cx.notify();
            });
            let _ = toggle_client.update(cx, |client, cx| {
                if next {
                    client.playback.refresh_devices();
                } else {
                    client.focus.focus(window, cx);
                }
                client.notify_playback(cx);
            });
        };

        let click_toggle = toggle.clone();
        let confirm_toggle = toggle;
        let point_client = self.client.clone();
        let trigger_button = Button::new("playback-devices")
            .label(self.label)
            .icon(leading_icon(IconName::Speaker))
            .ghost()
            .xsmall()
            .dropdown_caret(true)
            .disabled(!self.enabled)
            .when(self.cursor_mark_active, |button| {
                button.shadow(vec![Cursor::ring_shadow(cx)])
            })
            .capture_any_mouse_down(move |event: &MouseDownEvent, window, cx| {
                if event.button == gpui::MouseButton::Left {
                    let _ = point_client.update(cx, |client, cx| {
                        client.point(Target::Devices, window, cx);
                    });
                }
            })
            .on_click(move |_, window, cx| click_toggle(window, cx));

        let bounds_state = state.clone();
        let dismiss_state = state.clone();
        let dismiss_client = self.client.clone();
        let trigger_tracker = canvas(
            move |bounds, _, cx| {
                bounds_state.update(cx, |popover, _| popover.trigger_bounds = bounds);
            },
            move |_, _, window, _| {
                if !open {
                    return;
                }
                let popover_state = dismiss_state.clone();
                let owner = dismiss_client.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let current = popover_state.read(cx);
                    if current.open
                        && !current.trigger_bounds.contains(&event.position)
                        && !current.popover_bounds.contains(&event.position)
                    {
                        popover_state.update(cx, |popover, cx| {
                            popover.open = false;
                            cx.notify();
                        });
                        let _ = owner.update(cx, |client, cx| {
                            client.focus.focus(window, cx);
                            client.notify_playback(cx);
                        });
                    }
                });
            },
        )
        .absolute()
        .inset_0();

        let trigger = div()
            .id("playback-devices-trigger")
            .relative()
            .track_focus(&self.focus)
            .on_action(move |_: &gpui_kit::base::actions::Confirm, window, cx| {
                confirm_toggle(window, cx);
            })
            .child(trigger_tracker)
            .child(trigger_button);

        let content_client = self.client.clone();
        let content_state = state.clone();
        let Some(animated_popover) = present_popover(
            "playback-devices-popover",
            open,
            move |cx| {
                let colors = cx.theme();
                let popover_bg = colors.popover;
                let popover_fg = colors.popover_foreground;
                let border = colors.border;
                let muted_fg = colors.muted_foreground;
                let danger = colors.danger;
                let primary = colors.primary;
                let radius = colors.radius;
                let shadow = colors.shadow;

                let snapshot = content_client.upgrade().map(|client| {
                    let playback = &client.read(cx).playback;
                    (
                        playback.devices().to_vec(),
                        playback.devices_loading(),
                        playback.devices_error().map(str::to_owned),
                        playback.local_session_active(),
                        playback.active_device().map(|device| device.id.clone()),
                    )
                });
                let (devices, loading, error, owned, active_id) =
                    snapshot.unwrap_or((Vec::new(), false, None, false, None));

                let refresh_client = content_client.clone();
                let header = h_flex()
                    .w_full()
                    .px_2()
                    .py_1()
                    .justify_between()
                    .items_center()
                    .child(
                        Label::new(t!("playback.devices.heading").into_owned())
                            .text_xs()
                            .text_color(muted_fg),
                    )
                    .child(
                        Button::new("playback-devices-refresh")
                            .ghost()
                            .xsmall()
                            .icon(IconName::RefreshCw)
                            .accessibility_label(t!("common.refresh").into_owned())
                            .on_click(move |_, _, cx| {
                                let _ = refresh_client.update(cx, |client, cx| {
                                    client.playback.refresh_devices();
                                    client.notify_playback(cx);
                                });
                            }),
                    );

                let mut body = v_flex().w_full().gap_1().child(header);

                if loading && devices.is_empty() {
                    body = body.child(
                        div().px_2().py_1().child(
                            gpui_kit::component::shimmer::ShimmerText::new(
                                t!("playback.devices.loading").into_owned(),
                            )
                            .id("playback-devices-loading-shimmer")
                            .text_xs()
                            .text_color(muted_fg),
                        ),
                    );
                } else if devices.is_empty() {
                    let (message, color) = match error.as_ref() {
                        Some(message) => (message.clone(), danger),
                        None => (t!("playback.devices.none_available").into_owned(), muted_fg),
                    };
                    body = body.child(
                        div()
                            .px_2()
                            .py_1()
                            .child(Label::new(message).text_xs().text_color(color)),
                    );
                } else {
                    for (index, device) in devices.into_iter().enumerate() {
                        let select_client = content_client.clone();
                        let select_state = content_state.clone();
                        let is_active =
                            device.active || active_id.as_deref() == Some(device.id.as_str());
                        let disabled = device.restricted || (owned && device.id == "@soloist");
                        let device_id = device.id;
                        body =
                            body.child(
                                Button::new(("playback-device-item", index))
                                    .ghost()
                                    .small()
                                    .w_full()
                                    .justify_start()
                                    .disabled(disabled)
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .min_w_0()
                                            .gap_2()
                                            .items_center()
                                            .child(
                                                div()
                                                    .size(ui_size(6.))
                                                    .flex_shrink_0()
                                                    .rounded_full()
                                                    .when(is_active, |dot| dot.bg(primary)),
                                            )
                                            .child(div().flex_1().min_w_0().child(
                                                Label::new(device.name).text_sm().truncate(),
                                            )),
                                    )
                                    .on_click(move |_, window, cx| {
                                        let id = device_id.clone();
                                        select_state.update(cx, |popover, cx| {
                                            popover.open = false;
                                            cx.notify();
                                        });
                                        let _ = select_client.update(cx, |client, cx| {
                                            client.playback.send(PlaybackCommand::Transfer(id));
                                            client.focus.focus(window, cx);
                                            client.notify_playback(cx);
                                        });
                                    }),
                            );
                    }
                    if let Some(message) = error {
                        body = body.child(
                            div()
                                .px_2()
                                .py_1()
                                .child(Label::new(message).text_xs().text_color(danger)),
                        );
                    }
                }

                let popover_bounds_state = content_state.clone();
                let bounds_tracker = canvas(
                    move |bounds, _, cx| {
                        popover_bounds_state
                            .update(cx, |popover, _| popover.popover_bounds = bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0();

                let surface = div()
                    .relative()
                    .w(ui_size(240.))
                    .p_1()
                    .bg(popover_bg)
                    .text_color(popover_fg)
                    .border_1()
                    .border_color(border)
                    .rounded(radius)
                    .when(shadow, |surface| surface.shadow_md())
                    .child(bounds_tracker)
                    .child(body);

                div()
                    .id("playback-devices-popover-content")
                    .pb_1()
                    .occlude()
                    .child(surface)
            },
            window,
            cx,
        ) else {
            return trigger.into_any_element();
        };

        trigger
            .child(
                deferred(
                    anchored()
                        .anchor(Anchor::BottomRight)
                        .position(trigger_bounds.top_right())
                        .snap_to_window_with_margin(px(8.))
                        .child(animated_popover),
                )
                .with_priority(POPOVER_PRIORITY),
            )
            .into_any_element()
    }
}

pub(crate) fn render(playback: &Playback, cursor: &Cursor, cx: &mut Context<Client>) -> AnyElement {
    let label = playback
        .active_device()
        .map(|device| device.name.clone())
        .unwrap_or_else(|| t!("playback.devices.select").into_owned());
    DevicePopover {
        client: cx.entity().downgrade(),
        enabled: playback.device_enabled(),
        label,
        focus: cursor.devices.clone(),
        cursor_mark_active: cursor.current() == Some(Target::Devices),
    }
    .into_any_element()
}
