use crate::app::{Client, Overlay};
use gpui::{ClipboardItem, Context, Div, Window, div, prelude::*, px};
use gpui_kit::component::{
    ActiveTheme, button::*, h_flex, input::Input, label::Label, shimmer::ShimmerText, v_flex,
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
        let status = if loading {
            ShimmerText::new(self.gam.status.clone())
                .id("gam-status-shimmer")
                .text_sm()
                .into_any_element()
        } else {
            Label::new(self.gam.status.clone())
                .text_sm()
                .into_any_element()
        };
        let mut content = v_flex()
            .w_full()
            .gap_3()
            .when(loading, |view| {
                view.child(gpui_kit::component::spinner::Spinner::new())
            })
            .child(status);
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
        } else if let Some(url) = &self.gam.invitation {
            if let Ok(code) = qrcode::QrCode::new(url.as_bytes()) {
                let width = code.width();
                content = content.child(
                    h_flex().w_full().justify_center().child(
                        v_flex()
                            .p(px(16.))
                            .rounded(cx.theme().radius)
                            .bg(gpui::white())
                            .children((0..width).map(|y| {
                                h_flex().children((0..width).map(|x| {
                                    div().size(px(4.)).flex_shrink_0().bg(
                                        if code[(x, y)] == qrcode::Color::Dark {
                                            gpui::black()
                                        } else {
                                            gpui::white()
                                        },
                                    )
                                }))
                            })),
                    ),
                );
            }
            let link = url.clone();
            content = content
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .overflow_hidden()
                        .p_3()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().background)
                        .child(Label::new(url.clone()).text_xs().truncate()),
                )
                .child(
                    Button::new("copy-gam-invite")
                        .label(t!("gam.copy_invite_url"))
                        .map(crate::app::motion::feedback)
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(link.clone()))
                        }),
                )
                .child(
                    Label::new(t!("gam.invite_warning"))
                        .text_xs()
                        .text_color(cx.theme().muted_foreground),
                );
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
