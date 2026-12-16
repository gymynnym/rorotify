use crate::app::{Client, Overlay};
use gpui::{Context, Div, Window, prelude::*};
use gpui_kit::component::{
    ActiveTheme, Sizable, button::*, h_flex, input::Input, label::Label, shimmer::ShimmerText,
    spinner::Spinner, v_flex,
};
use rorotify_gam::crypto::Invitation;
use rust_i18n::t;

impl Client {
    pub(in crate::app) fn gam_content(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let loading = self.gam.joining()
            || self
                .gam
                .view
                .as_ref()
                .is_some_and(|view| view.host.is_empty());
        let status_row = (!self.gam.status.is_empty() || loading).then(|| {
            let status = if loading {
                ShimmerText::new(self.gam.status.clone())
                    .id("gam-status-shimmer")
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .into_any_element()
            } else {
                Label::new(self.gam.status.clone())
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .into_any_element()
            };
            h_flex()
                .w_full()
                .items_center()
                .gap_2()
                .when(loading, |row| {
                    row.child(Spinner::new().xsmall().color(cx.theme().muted_foreground))
                })
                .child(status)
        });
        let mut content = v_flex()
            .w_full()
            .gap_3()
            .when_some(status_row, |view, row| view.child(row));
        if self.overlay == Overlay::GamJoin {
            content = content
                .child(Input::new(&self.gam.input).aria_label(t!("gam.invite_url_label")))
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("paste-gam-invite")
                                .label(t!("gam.paste"))
                                .map(crate::app::motion::feedback)
                                .on_click(cx.listener(|client, _, window, cx| {
                                    if let Some(text) =
                                        cx.read_from_clipboard().and_then(|item| item.text())
                                    {
                                        client.gam.input.update(cx, |input, cx| {
                                            input.set_value(text, window, cx)
                                        });
                                    }
                                })),
                        )
                        .child(
                            Button::new("join-gam")
                                .primary()
                                .label(t!("gam.join"))
                                .map(crate::app::motion::feedback)
                                .disabled(self.gam.active())
                                .on_click(cx.listener(|client, _, _, cx| {
                                    let link = client.gam.input.read(cx).value().to_string();
                                    match Invitation::parse(link.trim()) {
                                        Ok(invitation) => client.start_gam(
                                            Some(invitation),
                                            Overlay::GamParticipants,
                                            cx,
                                        ),
                                        Err(error) => client.gam.error = Some(error.to_string()),
                                    }
                                    cx.notify();
                                })),
                        ),
                );
        } else if self.overlay == Overlay::GamParticipants {
            self.sync_participant_permissions(window, cx);
            content = content.child(self.gam.render_participants(cx));
        }
        content.when_some(self.gam.error.as_ref(), |content, error| {
            content.child(
                Label::new(error.clone())
                    .text_color(cx.theme().danger)
                    .text_sm(),
            )
        })
    }
}
