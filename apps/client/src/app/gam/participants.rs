use super::{
    Gam,
    permissions::{self, PermissionsCombobox},
};
use crate::app::Client;
use gpui::{Context, Div, Entity, SharedString, Subscription, Window, div, prelude::*};
use gpui_kit::component::{
    ActiveTheme, Sizable, avatar::AvatarGroup, button::*, combobox::ComboboxEvent, h_flex,
    label::Label, v_flex,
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

    pub fn participants(&self) -> AvatarGroup {
        AvatarGroup::new().small().children(
            self.view
                .iter()
                .flat_map(|view| &view.members)
                .map(|peer| self.avatar(&peer.id)),
        )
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
                    None => gpui_kit::component::shimmer::ShimmerText::new(
                        t!("common.connecting").into_owned(),
                    )
                    .id(SharedString::from(format!("gam-peer-connecting-{id}")))
                    .truncate()
                    .into_any_element(),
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
                            .child(self.avatar(&peer.id).small().flex_shrink_0())
                            .child(div().flex_1().min_w_0().child(name_element))
                            .child(
                                Label::new(if is_host {
                                    t!("gam.participants.host")
                                } else {
                                    t!("gam.participants.member")
                                })
                                .text_xs(),
                            )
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
                    Label::new(t!(
                        "gam.participants.pending_joins",
                        count = view.pending.len()
                    ))
                    .text_sm(),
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
