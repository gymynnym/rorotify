use super::Gam;
use crate::app::{
    Client, Overlay,
    components::leading_icon,
    cursor::{Cursor, Target},
    motion::{PopoverOrigin, feedback, present_popover_from},
};
use crate::appearance::ui_size;
use gpui::{
    Anchor, AnyElement, App, Bounds, ClipboardItem, Context, DispatchPhase, ElementId, FocusHandle,
    Image, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, Pixels, RenderOnce,
    SharedString, Task, WeakEntity, Window, anchored, canvas, deferred, div, point, prelude::*, px,
};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme, Disableable, Icon, Selectable, Sizable, ThemeStyled, button::*, h_flex,
        label::Label, shimmer::ShimmerText, spinner::Spinner, v_flex,
    },
};
use rust_i18n::t;
use std::{sync::Arc, time::Duration};

const POPOVER_PRIORITY: usize = 100;
const COPIED_RESET_DELAY: Duration = Duration::from_millis(1600);

struct GamMenuState {
    client: WeakEntity<Client>,
    open: bool,
    url_copied: bool,
    qr_copied: bool,
    url_copy_epoch: usize,
    qr_copy_epoch: usize,
    url_copy_timer: Option<Task<()>>,
    qr_copy_timer: Option<Task<()>>,
    trigger_bounds: Bounds<Pixels>,
    menu_bounds: Bounds<Pixels>,
}

impl GamMenuState {
    fn new(client: WeakEntity<Client>) -> Self {
        Self {
            client,
            open: false,
            url_copied: false,
            qr_copied: false,
            url_copy_epoch: 0,
            qr_copy_epoch: 0,
            url_copy_timer: None,
            qr_copy_timer: None,
            trigger_bounds: Bounds::default(),
            menu_bounds: Bounds::default(),
        }
    }

    fn notify_client(&self, cx: &mut App) {
        let _ = self.client.update(cx, |_, cx| cx.notify());
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        self.url_copied = false;
        self.qr_copied = false;
        self.url_copy_timer = None;
        self.qr_copy_timer = None;
        cx.notify();
        self.notify_client(cx);
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.close(cx);
        } else {
            self.open = true;
            cx.notify();
            self.notify_client(cx);
        }
    }

    fn mark_url_copied(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.url_copied = true;
        self.url_copy_epoch += 1;
        let epoch = self.url_copy_epoch;
        self.url_copy_timer = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(COPIED_RESET_DELAY).await;
            let _ = this.update(cx, |state, cx| {
                if state.url_copy_epoch == epoch && state.url_copied {
                    state.url_copied = false;
                    cx.notify();
                    state.notify_client(cx);
                }
            });
        }));
        cx.notify();
        self.notify_client(cx);
    }

    fn mark_qr_copied(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.qr_copied = true;
        self.qr_copy_epoch += 1;
        let epoch = self.qr_copy_epoch;
        self.qr_copy_timer = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(COPIED_RESET_DELAY).await;
            let _ = this.update(cx, |state, cx| {
                if state.qr_copy_epoch == epoch && state.qr_copied {
                    state.qr_copied = false;
                    cx.notify();
                    state.notify_client(cx);
                }
            });
        }));
        cx.notify();
        self.notify_client(cx);
    }
}

fn shows_inline_invite(active: bool, host: bool, has_invitation: bool, has_qr: bool) -> bool {
    active && host && has_invitation && has_qr
}

fn menu_item(
    id: impl Into<ElementId>,
    icon: Icon,
    label: impl Into<SharedString>,
    disabled: bool,
) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .w_full()
        .h(ui_size(28.))
        .px_2()
        .justify_start()
        .disabled(disabled)
        .when(!disabled, |button| button.cursor_pointer())
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .items_center()
                .gap_2p5()
                .child(icon.xsmall().flex_shrink_0())
                .child(div().flex_1().min_w_0().truncate().child(label.into())),
        )
}

#[derive(IntoElement)]
struct GamMenu {
    client: WeakEntity<Client>,
    active: bool,
    host: bool,
    connecting: bool,
    status: String,
    invitation: Option<String>,
    invitation_qr: Option<Arc<Image>>,
    participants: Option<AnyElement>,
    overlay_open: bool,
    focus: FocusHandle,
    cursor_mark_active: bool,
}

impl RenderOnce for GamMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let client_for_state = self.client.clone();
        let state = window.use_keyed_state("gam-menu-popover", cx, |_, _| {
            GamMenuState::new(client_for_state)
        });
        state.update(cx, |popover, _| {
            popover.client = self.client.clone();
            if self.overlay_open {
                popover.open = false;
            }
            if !self.active || !self.host {
                popover.url_copied = false;
                popover.qr_copied = false;
            }
        });

        let (open, url_copied, qr_copied, trigger_bounds) = {
            let popover = state.read(cx);
            (
                popover.open,
                popover.url_copied,
                popover.qr_copied,
                popover.trigger_bounds,
            )
        };

        let toggle_state = state.clone();
        let toggle_client = self.client.clone();
        let toggle = move |window: &mut Window, cx: &mut App| {
            let was_open = toggle_state.read(cx).open;
            toggle_state.update(cx, |popover, cx| popover.toggle(cx));
            if was_open {
                let _ = toggle_client.update(cx, |client, cx| {
                    if client.overlay == Overlay::None {
                        client.focus.focus(window, cx);
                    }
                });
            }
        };

        let click_toggle = toggle.clone();
        let confirm_toggle = toggle;
        let point_client = self.client.clone();
        let trigger_button = Button::new("gam-menu")
            .ghost()
            .small()
            .label("Gam")
            .icon(leading_icon(IconName::Users))
            .dropdown_caret(true)
            .open(open)
            .when(self.cursor_mark_active, |button| {
                button.shadow(vec![Cursor::ring_shadow(cx)])
            })
            .when_some(self.participants, |button, participants| {
                button.child(participants)
            })
            .capture_any_mouse_down(move |event: &MouseDownEvent, window, cx| {
                if event.button == MouseButton::Left {
                    let _ = point_client.update(cx, |client, cx| {
                        client.point(Target::Gam, window, cx);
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
                let mouse_state = dismiss_state.clone();
                let mouse_client = dismiss_client.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let current = mouse_state.read(cx);
                    let in_trigger = current.trigger_bounds.contains(&event.position);
                    let in_menu = current.menu_bounds.contains(&event.position);
                    if current.open && !in_trigger && !in_menu {
                        mouse_state.update(cx, |popover, cx| popover.close(cx));
                        let _ = mouse_client.update(cx, |client, cx| {
                            if client.overlay == Overlay::None {
                                client.focus.focus(window, cx);
                            }
                        });
                    }
                });

                let key_state = dismiss_state.clone();
                let key_client = dismiss_client.clone();
                window.on_key_event(move |event: &KeyDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture
                        || event.is_held
                        || event.keystroke.key != "escape"
                        || event.keystroke.modifiers != Default::default()
                    {
                        return;
                    }
                    if !key_state.read(cx).open {
                        return;
                    }
                    cx.stop_propagation();
                    key_state.update(cx, |popover, cx| popover.close(cx));
                    let _ = key_client.update(cx, |client, cx| {
                        if client.overlay == Overlay::None {
                            client.focus.focus(window, cx);
                        }
                    });
                });
            },
        )
        .absolute()
        .inset_0();

        let mut trigger = div()
            .id("gam-menu-trigger")
            .relative()
            .track_focus(&self.focus)
            .on_action(move |_: &gpui_kit::base::actions::Confirm, window, cx| {
                confirm_toggle(window, cx);
            })
            .child(trigger_tracker)
            .child(trigger_button);

        let active = self.active;
        let host = self.host;
        let connecting = self.connecting;
        let status = self.status;
        let invitation = self.invitation;
        let invitation_qr = self.invitation_qr;
        let menu_client = self.client.clone();
        let menu_state = state.clone();

        if let Some(animated_menu) = present_popover_from(
            "gam-menu-popover-presence",
            open,
            PopoverOrigin::Above,
            move |cx| {
                let colors = cx.theme();
                let border = colors.border;
                let radius = colors.radius;
                let muted_fg = colors.muted_foreground;
                let success = colors.success;
                let danger = colors.danger;
                let separator = || div().h(px(1.)).my_1().mx_neg_1().bg(border);

                let mut body = v_flex().w_full().gap_0p5();

                if !active {
                    let profile_client = menu_client.clone();
                    let profile_state = menu_state.clone();
                    let start_client = menu_client.clone();
                    let join_client = menu_client.clone();
                    let join_state = menu_state.clone();

                    body = body
                        .child(
                            menu_item(
                                "gam-menu-edit-profile",
                                Icon::new(IconName::UserPen),
                                t!("gam.menu.edit_profile"),
                                false,
                            )
                            .on_click(move |_, window, cx| {
                                profile_state.update(cx, |popover, cx| popover.close(cx));
                                let _ = profile_client.update(cx, |client, cx| {
                                    client.open_gam_profile(window, cx);
                                });
                            }),
                        )
                        .child(separator())
                        .child(
                            menu_item(
                                "gam-menu-start",
                                Icon::new(IconName::Plus),
                                t!("gam.menu.start"),
                                false,
                            )
                            .on_click(move |_, _, cx| {
                                let _ = start_client.update(cx, |client, cx| {
                                    client.start_gam(None, Overlay::None, cx);
                                });
                            }),
                        )
                        .child(
                            menu_item(
                                "gam-menu-join",
                                Icon::new(IconName::Link),
                                t!("gam.menu.join_by_url"),
                                false,
                            )
                            .on_click(move |_, _, cx| {
                                join_state.update(cx, |popover, cx| popover.close(cx));
                                let _ = join_client.update(cx, |client, cx| {
                                    client.overlay = Overlay::GamJoin;
                                    client.gam.error = None;
                                    cx.notify();
                                });
                            }),
                        );
                } else {
                    let status_row = h_flex()
                        .w_full()
                        .min_w_0()
                        .px_2()
                        .py_1()
                        .items_center()
                        .gap_2()
                        .child(if connecting {
                            Spinner::new().xsmall().color(muted_fg).into_any_element()
                        } else {
                            div()
                                .size(ui_size(6.))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(success)
                                .into_any_element()
                        })
                        .child(div().flex_1().min_w_0().child(if connecting {
                            ShimmerText::new(status)
                                .id("gam-menu-status-shimmer")
                                .text_xs()
                                .text_color(muted_fg)
                                .truncate()
                                .into_any_element()
                        } else {
                            Label::new(status)
                                .text_xs()
                                .text_color(muted_fg)
                                .truncate()
                                .into_any_element()
                        }));

                    body = body.child(status_row).child(separator());

                    if shows_inline_invite(
                        active,
                        host,
                        invitation.is_some(),
                        invitation_qr.is_some(),
                    ) && let (Some(url), Some(qr_image)) = (invitation, invitation_qr)
                    {
                        let click_image = qr_image.clone();
                        let qr_copy_state = menu_state.clone();
                        let qr_button = Button::new("gam-invite-qr-copy")
                            .ghost()
                            .size(ui_size(184.))
                            .p_2()
                            .cursor_pointer()
                            .group("gam-qr-button")
                            .accessibility_label(t!("gam.copy_invite_qr").into_owned())
                            .child(
                                div()
                                    .relative()
                                    .size(ui_size(168.))
                                    .rounded(radius)
                                    .overflow_hidden()
                                    .child(gpui::img(qr_image).size(ui_size(168.)).rounded(radius))
                                    .child(
                                        div()
                                            .absolute()
                                            .inset_0()
                                            .rounded(radius)
                                            .bg(gpui::transparent_black())
                                            .group_hover("gam-qr-button", |style| {
                                                style.bg(gpui::black().opacity(0.08))
                                            }),
                                    ),
                            )
                            .map(feedback)
                            .on_click(move |_, window, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_image(
                                    click_image.as_ref(),
                                ));
                                qr_copy_state.update(cx, |popover, cx| {
                                    popover.mark_qr_copied(window, cx);
                                });
                            });

                        let qr_caption =
                            h_flex()
                                .items_center()
                                .justify_center()
                                .gap_1()
                                .child(
                                    Icon::new(if qr_copied {
                                        IconName::Check
                                    } else {
                                        IconName::Copy
                                    })
                                    .xsmall()
                                    .text_color(if qr_copied { success } else { muted_fg }),
                                )
                                .child(
                                    Label::new(if qr_copied {
                                        t!("gam.qr_copied")
                                    } else {
                                        t!("gam.click_to_copy_qr")
                                    })
                                    .text_xs()
                                    .text_color(if qr_copied { success } else { muted_fg }),
                                );

                        let copy_url_state = menu_state.clone();
                        let copy_url_icon = if url_copied {
                            Icon::new(IconName::Check).text_color(success)
                        } else {
                            Icon::new(IconName::Copy)
                        };
                        let copy_url_label = if url_copied {
                            t!("gam.menu.copied")
                        } else {
                            t!("gam.copy_invite_url")
                        };
                        let copy_url_button = Button::new("gam-menu-copy-url")
                            .small()
                            .w_full()
                            .h(ui_size(28.))
                            .cursor_pointer()
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_center()
                                    .gap_1p5()
                                    .child(copy_url_icon.xsmall().flex_shrink_0())
                                    .child(copy_url_label.into_owned()),
                            )
                            .map(feedback)
                            .on_click(move |_, window, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
                                copy_url_state.update(cx, |popover, cx| {
                                    popover.mark_url_copied(window, cx);
                                });
                            });

                        body = body
                            .child(
                                v_flex()
                                    .w_full()
                                    .px_1()
                                    .py_1()
                                    .gap_1p5()
                                    .items_center()
                                    .child(qr_button)
                                    .child(qr_caption)
                                    .child(div().w_full().pt_0p5().child(copy_url_button)),
                            )
                            .child(separator());
                    }

                    let participants_client = menu_client.clone();
                    let participants_state = menu_state.clone();
                    let profile_client = menu_client.clone();
                    let profile_state = menu_state.clone();
                    let retry_client = menu_client.clone();
                    let retry_state = menu_state.clone();
                    let leave_client = menu_client.clone();
                    let leave_state = menu_state.clone();

                    let danger_variant = ButtonCustomVariant::new(cx)
                        .color(colors.transparent)
                        .foreground(danger)
                        .hover_foreground(danger)
                        .hover(danger.opacity(0.12))
                        .active(danger.opacity(0.18));

                    body = body
                        .child(
                            menu_item(
                                "gam-menu-participants",
                                Icon::new(IconName::Users),
                                t!("gam.menu.participants"),
                                false,
                            )
                            .on_click(move |_, _, cx| {
                                participants_state.update(cx, |popover, cx| popover.close(cx));
                                let _ = participants_client.update(cx, |client, cx| {
                                    client.overlay = Overlay::GamParticipants;
                                    cx.notify();
                                });
                            }),
                        )
                        .child(
                            menu_item(
                                "gam-menu-edit-profile",
                                Icon::new(IconName::UserPen),
                                t!("gam.menu.edit_profile"),
                                false,
                            )
                            .on_click(move |_, window, cx| {
                                profile_state.update(cx, |popover, cx| popover.close(cx));
                                let _ = profile_client.update(cx, |client, cx| {
                                    client.open_gam_profile(window, cx);
                                });
                            }),
                        )
                        .child(separator())
                        .child(
                            menu_item(
                                "gam-menu-reconnect",
                                Icon::new(IconName::RefreshCw),
                                t!("gam.menu.reconnect_playback"),
                                false,
                            )
                            .on_click(move |_, _, cx| {
                                retry_state.update(cx, |popover, cx| popover.close(cx));
                                let _ = retry_client.update(cx, |client, cx| {
                                    client.playback.retry_gam_playback();
                                    cx.notify();
                                });
                            }),
                        )
                        .child(
                            menu_item(
                                "gam-menu-leave",
                                Icon::new(IconName::LogOut).text_color(danger),
                                t!("gam.menu.leave"),
                                false,
                            )
                            .custom(danger_variant)
                            .on_click(move |_, _, cx| {
                                leave_state.update(cx, |popover, cx| popover.close(cx));
                                let _ = leave_client.update(cx, |client, cx| {
                                    client.leave_gam(cx);
                                });
                            }),
                        );
                }

                let menu_bounds_state = menu_state.clone();
                let bounds_tracker = canvas(
                    move |bounds, _, cx| {
                        menu_bounds_state.update(cx, |popover, _| popover.menu_bounds = bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0();

                div()
                    .id("gam-menu-popover-content")
                    .relative()
                    .min_w(ui_size(216.))
                    .p_1()
                    .popover_style(cx)
                    .occlude()
                    .child(bounds_tracker)
                    .child(body)
            },
            window,
            cx,
        ) {
            trigger = trigger.child(
                deferred(
                    anchored()
                        .anchor(Anchor::TopRight)
                        .position(point(
                            trigger_bounds.right(),
                            trigger_bounds.bottom() + px(6.),
                        ))
                        .snap_to_window_with_margin(px(8.))
                        .child(animated_menu),
                )
                .with_priority(POPOVER_PRIORITY),
            );
        }

        trigger
    }
}

impl Gam {
    pub(crate) fn menu(
        &self,
        cursor: &Cursor,
        overlay_open: bool,
        cx: &mut Context<Client>,
    ) -> impl IntoElement + use<> {
        let active = self.active();
        let connecting = self.joining() || self.invitation.is_none();
        GamMenu {
            client: cx.entity().downgrade(),
            active,
            host: self.host(),
            connecting,
            status: self.status.clone(),
            invitation: self.invitation.clone(),
            invitation_qr: self.invitation_qr.clone(),
            participants: active.then(|| self.participants(cx)),
            overlay_open,
            focus: cursor.gam.clone(),
            cursor_mark_active: cursor.current() == Some(Target::Gam),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_inline_invite_only_for_active_hosts_with_ready_qr_and_url() {
        assert!(shows_inline_invite(true, true, true, true));
        assert!(!shows_inline_invite(false, true, true, true));
        assert!(!shows_inline_invite(true, false, true, true));
        assert!(!shows_inline_invite(true, true, false, true));
        assert!(!shows_inline_invite(true, true, true, false));
    }
}
