use super::{
    Gam,
    permissions::{self, PermissionsCombobox},
};
use crate::app::Client;
use gpui::{
    AnyElement, App, Context, Div, Entity, SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_kit::component::{
    ActiveTheme, Sizable, ThemeStyled, button::*, combobox::ComboboxEvent, h_flex, label::Label,
    shimmer::ShimmerText, spinner::Spinner, tag::Tag, v_flex,
};
use rorotify_gam::{
    session::GamCommand,
    state::{Action, Permissions},
};
use rust_i18n::t;

pub(super) struct PermissionControl {
    state: Entity<PermissionsCombobox>,
    last_snapshot: Permissions,
    pending: Option<Permissions>,
    _subscription: Subscription,
}

impl Gam {
    pub(super) fn clear_pending_permissions(&mut self) {
        for control in self.permission_controls.values_mut() {
            control.pending = None;
        }
    }

    pub fn participants(&self, cx: &App) -> AnyElement {
        const MAX_VISIBLE: usize = 3;
        const OVERLAP: gpui::Pixels = px(-7.2);

        let members = self
            .view
            .as_ref()
            .map(|view| view.members.as_slice())
            .unwrap_or(&[]);
        if members.is_empty() {
            return Self::connecting_avatar(cx).into_any_element();
        }

        let overflow = members.len().saturating_sub(MAX_VISIBLE);
        let colors = cx.theme();
        h_flex()
            .flex_row_reverse()
            .items_center()
            .when(overflow > 0, |row| {
                row.child(
                    div()
                        .ml(OVERLAP)
                        .size(px(24.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full_style(cx)
                        .bg(colors.secondary)
                        .border_1()
                        .border_color(colors.border)
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(format!("+{overflow}")),
                )
            })
            .children(
                members
                    .iter()
                    .take(MAX_VISIBLE)
                    .enumerate()
                    .rev()
                    .map(|(ix, peer)| {
                        div()
                            .flex_shrink_0()
                            .when(ix > 0, |slot| slot.ml(OVERLAP))
                            .child(self.peer_avatar(&peer.id, cx))
                    }),
            )
            .into_any_element()
    }

    pub fn render_participants(&self, cx: &mut Context<Client>) -> Div {
        let mut content = v_flex().w_full().gap_3();
        if let Some(view) = &self.view {
            for peer in &view.members {
                let profile_name = self
                    .state
                    .profiles
                    .get(&peer.id)
                    .map(|profile| profile.username.clone());
                let is_host = view.host == peer.id;
                let id = peer.id.clone();
                let name_element = match profile_name {
                    Some(name) => Label::new(name).truncate().into_any_element(),
                    None => ShimmerText::new(t!("common.connecting").into_owned())
                        .id(SharedString::from(format!("gam-peer-connecting-{id}")))
                        .text_color(cx.theme().muted_foreground)
                        .truncate()
                        .into_any_element(),
                };
                let role_tag = if is_host {
                    Tag::primary()
                        .small()
                        .child(t!("gam.participants.host").into_owned())
                } else {
                    Tag::secondary()
                        .outline()
                        .small()
                        .child(t!("gam.participants.member").into_owned())
                };
                let mut row = v_flex()
                    .gap_2()
                    .p_3()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .child(
                        h_flex()
                            .gap_2()
                            .min_w_0()
                            .items_center()
                            .child(self.peer_avatar(&peer.id, cx))
                            .child(div().flex_1().min_w_0().child(name_element))
                            .child(role_tag)
                            .when(self.host() && !is_host, |row| {
                                row.child(
                                    Button::new(SharedString::from(format!("transfer-{id}")))
                                        .small()
                                        .label(t!("gam.participants.transfer_host"))
                                        .map(crate::app::motion::feedback)
                                        .on_click(cx.listener(move |client, _, _, cx| {
                                            if let Some(connection) = &client.gam.connection {
                                                connection.send(GamCommand::Transfer(id.clone()));
                                            }
                                            cx.notify();
                                        })),
                                )
                            }),
                    );
                if !is_host && let Some(control) = self.permission_controls.get(&peer.id) {
                    row = row.child(
                        v_flex()
                            .w_full()
                            .gap_1()
                            .child(
                                Label::new(t!("gam.participants.permissions_label"))
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground),
                            )
                            .child(permissions::render_combobox(&control.state, !self.host())),
                    );
                }
                content = content.child(row);
            }
            if !view.pending.is_empty() {
                content = content.child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .child(Spinner::new().xsmall().color(cx.theme().muted_foreground))
                        .child(
                            ShimmerText::new(
                                t!("gam.participants.pending_joins", count = view.pending.len())
                                    .into_owned(),
                            )
                            .id("gam-pending-joins-shimmer")
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                        ),
                );
            }
        }
        content
    }
}

impl Client {
    pub(super) fn sync_participant_permissions(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.gam.view.clone() else {
            self.gam.permission_controls.clear();
            return;
        };
        let active_locale = gpui_kit::component::locale().to_string();
        let locale_changed = self.gam.permission_locale.as_deref() != Some(active_locale.as_str());
        if locale_changed {
            self.gam.permission_locale = Some(active_locale);
        }

        let member_ids: Vec<String> = view
            .members
            .iter()
            .filter(|peer| peer.id != view.host)
            .map(|peer| peer.id.clone())
            .collect();
        self.gam
            .permission_controls
            .retain(|id, _| member_ids.contains(id));

        for id in member_ids {
            let target = self
                .gam
                .state
                .permissions
                .get(&id)
                .copied()
                .unwrap_or(self.gam.state.default_permissions);

            if let Some(control) = self.gam.permission_controls.get_mut(&id) {
                if locale_changed {
                    let current_keys = control.state.read(cx).selected_values();
                    control.state.update(cx, |state, cx| {
                        state.set_items(permissions::items(), window, cx);
                        state.set_selected_values(&current_keys, window, cx);
                    });
                }
                if control.last_snapshot != target {
                    control.last_snapshot = target;
                    if control.pending == Some(target) {
                        control.pending = None;
                    }
                }
                if control.pending.is_none()
                    && permissions::from_keys(&control.state.read(cx).selected_values()) != target
                {
                    let keys = permissions::selected_keys(target);
                    control.state.update(cx, |state, cx| {
                        state.set_selected_values(&keys, window, cx);
                    });
                }
            } else {
                let state = permissions::create_combobox(target, window, cx);
                let peer_id = id.clone();
                let subscription = cx.subscribe_in(
                    &state,
                    window,
                    move |client, combobox, event: &ComboboxEvent<_>, window, cx| {
                        let ComboboxEvent::Change(keys) = event else {
                            return;
                        };
                        if !client.gam.host() {
                            return;
                        }
                        let next = permissions::from_keys(keys);
                        let previous = client
                            .gam
                            .permission_controls
                            .get(&peer_id)
                            .map(|control| control.last_snapshot)
                            .unwrap_or(client.gam.state.default_permissions);
                        if let Some(control) = client.gam.permission_controls.get_mut(&peer_id) {
                            control.pending = Some(next);
                        }
                        if let Err(error) = client.playback.request_gam(Action::SetPermissions {
                            id: peer_id.clone(),
                            permissions: next,
                        }) {
                            if let Some(control) = client.gam.permission_controls.get_mut(&peer_id)
                            {
                                control.pending = None;
                            }
                            let keys = permissions::selected_keys(previous);
                            combobox.update(cx, |state, cx| {
                                state.set_selected_values(&keys, window, cx);
                            });
                            client.gam.error = Some(error.to_string());
                        }
                        cx.notify();
                    },
                );
                self.gam.permission_controls.insert(
                    id,
                    PermissionControl {
                        state,
                        last_snapshot: target,
                        pending: None,
                        _subscription: subscription,
                    },
                );
            }
        }
    }
}
