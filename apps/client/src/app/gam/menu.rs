use super::Gam;
use crate::app::cursor::{Cursor, Target};
use crate::app::{Client, Overlay};
use gpui::{Anchor, Context, IntoElement, prelude::*};
use gpui_kit::{
    assets::IconName,
    component::{
        Sizable,
        button::*,
        menu::{DropdownMenu, PopupMenuItem},
    },
};
use rust_i18n::t;
impl Gam {
    pub(crate) fn menu(
        &self,
        cursor: &Cursor,
        cx: &mut Context<Client>,
    ) -> impl IntoElement + use<> {
        let client = cx.entity().downgrade();
        let active = self.active();
        Button::new("gam-menu")
            .ghost()
            .small()
            .label("Gam")
            .icon(IconName::Users)
            .dropdown_caret(true)
            .track_focus(&cursor.gam)
            .map(|button| cursor.mark(Target::Gam, button, cx))
            .capture_any_mouse_down(cx.listener(
                |client, event: &gpui::MouseDownEvent, window, cx| {
                    if event.button == gpui::MouseButton::Left {
                        client.point(Target::Gam, window, cx);
                    }
                },
            ))
            .when(active, |button| button.child(self.participants()))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                let profile = client.clone();
                menu = menu
                    .item(
                        PopupMenuItem::new(t!("gam.menu.edit_profile"))
                            .icon(IconName::Users)
                            .on_click(move |_, window, cx| {
                                let _ = profile
                                    .update(cx, |client, cx| client.open_gam_profile(window, cx));
                            }),
                    )
                    .separator();
                if !active {
                    let create = client.clone();
                    let join = client.clone();
                    menu = menu
                        .item(
                            PopupMenuItem::new(t!("gam.menu.start"))
                                .icon(IconName::Plus)
                                .on_click(move |_, _, cx| {
                                    let _ = create.update(cx, |client, cx| {
                                        client.start_gam(None, Overlay::GamInvite, cx)
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(t!("gam.menu.join_by_url"))
                                .icon(IconName::Link)
                                .on_click(move |_, _, cx| {
                                    let _ = join.update(cx, |client, cx| {
                                        client.overlay = Overlay::GamJoin;
                                        client.gam.error = None;
                                        cx.notify();
                                    });
                                }),
                        );
                } else {
                    for (title, icon, overlay) in [
                        (t!("gam.menu.invite"), IconName::QrCode, Overlay::GamInvite),
                        (
                            t!("gam.menu.participants"),
                            IconName::Users,
                            Overlay::GamParticipants,
                        ),
                    ] {
                        let target = client.clone();
                        menu = menu.item(PopupMenuItem::new(title).icon(icon).on_click(
                            move |_, _, cx| {
                                let _ = target.update(cx, |client, cx| {
                                    client.overlay = overlay;
                                    cx.notify();
                                });
                            },
                        ));
                    }
                    let retry = client.clone();
                    let leave = client.clone();
                    menu = menu
                        .separator()
                        .item(
                            PopupMenuItem::new(t!("gam.menu.reconnect_playback")).on_click(
                                move |_, _, cx| {
                                    let _ = retry.update(cx, |client, cx| {
                                        client.playback.retry_gam_playback();
                                        cx.notify();
                                    });
                                },
                            ),
                        )
                        .item(PopupMenuItem::new(t!("gam.menu.leave")).danger().on_click(
                            move |_, _, cx| {
                                let _ = leave.update(cx, |client, cx| client.leave_gam(cx));
                            },
                        ));
                }
                menu
            })
            .on_open_change(cx.listener(|client, open: &bool, window, cx| {
                if !open && client.overlay == Overlay::None {
                    client.focus.focus(window, cx);
                }
            }))
    }
}
