use crate::{
    app::{Client, motion::feedback},
    appearance::ui_size,
    integration::credentials::{
        Credentials, CredentialsConfigIssue, CredentialsConfigStatus, CredentialsDraft,
        SOLOIST_DASHBOARD_URL, SPOTIFY_DASHBOARD_URL, SPOTIFY_REDIRECT_URI,
    },
};
use gpui::{AppContext, Context, Div, Entity, Focusable, Subscription, Window, div, prelude::*};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme, Icon, Sizable,
        button::*,
        h_flex,
        input::{Input, InputEvent, InputState},
        label::Label,
        link::Link,
        v_flex,
    },
};
use rust_i18n::t;

pub(in crate::app) struct CredentialsSetup {
    client_id: Entity<InputState>,
    soloist_api_key: Entity<InputState>,
    issue: Option<CredentialsConfigIssue>,
    save_error: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl CredentialsSetup {
    pub(in crate::app) fn from_startup(
        window: &mut Window,
        cx: &mut Context<Client>,
    ) -> Option<Self> {
        match Credentials::inspect_config() {
            CredentialsConfigStatus::Valid => None,
            CredentialsConfigStatus::Invalid { draft, issue } => {
                Some(Self::new(draft, issue, window, cx))
            }
        }
    }

    fn new(
        draft: CredentialsDraft,
        issue: CredentialsConfigIssue,
        window: &mut Window,
        cx: &mut Context<Client>,
    ) -> Self {
        let client_id = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .default_value(draft.client_id)
                .placeholder(t!("credentials_setup.client_id_placeholder").into_owned())
        });
        let soloist_api_key = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .default_value(draft.soloist_api_key)
                .placeholder(t!("credentials_setup.soloist_key_placeholder").into_owned())
        });
        if issue == CredentialsConfigIssue::InvalidSoloistApiKey {
            soloist_api_key.focus_handle(cx).focus(window, cx);
        } else {
            client_id.focus_handle(cx).focus(window, cx);
        }
        let subscriptions = [
            cx.subscribe_in(&client_id, window, |client, _, event, window, cx| {
                client.on_credentials_input(event, window, cx);
            }),
            cx.subscribe_in(&soloist_api_key, window, |client, _, event, window, cx| {
                client.on_credentials_input(event, window, cx);
            }),
        ]
        .into_iter()
        .collect();
        Self {
            client_id,
            soloist_api_key,
            issue: Some(issue),
            save_error: None,
            _subscriptions: subscriptions,
        }
    }
}

impl Client {
    fn on_credentials_input(
        &mut self,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                if let Some(setup) = self.credentials_setup.as_mut() {
                    setup.save_error = None;
                    if matches!(
                        setup.issue,
                        Some(
                            CredentialsConfigIssue::MissingClientId
                                | CredentialsConfigIssue::InvalidClientId
                                | CredentialsConfigIssue::InvalidSoloistApiKey
                        )
                    ) {
                        setup.issue = None;
                    }
                    cx.notify();
                }
            }
            InputEvent::PressEnter { .. } => {
                self.submit_credentials_setup(window, cx);
            }
            _ => {}
        }
    }

    fn submit_credentials_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(setup) = self.credentials_setup.as_ref() else {
            return;
        };
        let draft = CredentialsDraft {
            client_id: setup.client_id.read(cx).value().to_string(),
            soloist_api_key: setup.soloist_api_key.read(cx).value().to_string(),
        };
        let normalized = match Credentials::validate_draft(&draft) {
            Ok(normalized) => normalized,
            Err(issue) => {
                let target = if issue == CredentialsConfigIssue::InvalidSoloistApiKey {
                    setup.soloist_api_key.focus_handle(cx)
                } else {
                    setup.client_id.focus_handle(cx)
                };
                if let Some(setup) = self.credentials_setup.as_mut() {
                    setup.issue = Some(issue);
                    setup.save_error = None;
                }
                target.focus(window, cx);
                cx.notify();
                return;
            }
        };
        if let Err(error) = Credentials::save_config(&normalized) {
            if let Some(setup) = self.credentials_setup.as_mut() {
                setup.save_error = Some(error.to_string());
            }
            cx.notify();
            return;
        }
        self.credentials_setup = None;
        self.focus.focus(window, cx);
        self.reconnect_spotify(cx);
    }

    pub(super) fn credentials_setup_gate(&self, cx: &mut Context<Self>) -> Div {
        let setup = self
            .credentials_setup
            .as_ref()
            .expect("credentials setup state");
        let colors = cx.theme();
        let top_error = setup.save_error.clone().or_else(|| {
            matches!(
                setup.issue,
                Some(CredentialsConfigIssue::ReadFailed | CredentialsConfigIssue::InvalidFormat)
            )
            .then(|| setup.issue.unwrap().message())
        });
        let client_id_error = matches!(
            setup.issue,
            Some(CredentialsConfigIssue::MissingClientId | CredentialsConfigIssue::InvalidClientId)
        )
        .then(|| setup.issue.unwrap().message());
        let soloist_key_error = (setup.issue == Some(CredentialsConfigIssue::InvalidSoloistApiKey))
            .then(|| CredentialsConfigIssue::InvalidSoloistApiKey.message());

        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .p_6()
            .font_family(colors.font_family.clone())
            .text_size(colors.font_size)
            .bg(colors.background)
            .text_color(colors.foreground)
            .child(
                v_flex()
                    .w(ui_size(540.))
                    .max_w(gpui::relative(0.94))
                    .p_6()
                    .gap_5()
                    .rounded(colors.radius_lg)
                    .when(colors.shadow, |card| card.shadow_lg())
                    .bg(colors.popover)
                    .border_1()
                    .border_color(colors.border)
                    .child(
                        v_flex()
                            .gap_1()
                            .child(
                                Label::new(t!("credentials_setup.title"))
                                    .text_lg()
                                    .font_weight(gpui::FontWeight::SEMIBOLD),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(colors.muted_foreground)
                                    .child(t!("credentials_setup.description").into_owned()),
                            ),
                    )
                    .when_some(top_error, |card, error| {
                        card.child(div().text_sm().text_color(colors.danger).child(error))
                    })
                    .child(credential_field(CredentialField {
                        id: "spotify-client-id",
                        label: t!("credentials_setup.client_id_label").into_owned(),
                        link_label: t!("credentials_setup.client_id_link").into_owned(),
                        href: SPOTIFY_DASHBOARD_URL,
                        hint: t!(
                            "credentials_setup.client_id_hint",
                            redirect_uri = SPOTIFY_REDIRECT_URI
                        )
                        .into_owned(),
                        input: &setup.client_id,
                        error: client_id_error,
                        muted: colors.muted_foreground,
                        danger: colors.danger,
                    }))
                    .child(credential_field(CredentialField {
                        id: "soloist-api-key",
                        label: t!("credentials_setup.soloist_key_label").into_owned(),
                        link_label: t!("credentials_setup.soloist_key_link").into_owned(),
                        href: SOLOIST_DASHBOARD_URL,
                        hint: t!("credentials_setup.soloist_key_hint").into_owned(),
                        input: &setup.soloist_api_key,
                        error: soloist_key_error,
                        muted: colors.muted_foreground,
                        danger: colors.danger,
                    }))
                    .child(
                        h_flex().w_full().justify_end().child(
                            Button::new("save-credentials")
                                .primary()
                                .label(t!("common.save"))
                                .map(feedback)
                                .on_click(cx.listener(|client, _, window, cx| {
                                    client.submit_credentials_setup(window, cx);
                                })),
                        ),
                    ),
            )
    }
}

struct CredentialField<'a> {
    id: &'static str,
    label: String,
    link_label: String,
    href: &'static str,
    hint: String,
    input: &'a Entity<InputState>,
    error: Option<String>,
    muted: gpui::Hsla,
    danger: gpui::Hsla,
}

fn credential_field(field: CredentialField<'_>) -> Div {
    v_flex()
        .w_full()
        .gap_1p5()
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    Label::new(field.label)
                        .id((field.id, 0usize))
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD),
                )
                .child(
                    Link::new((field.id, 1usize))
                        .href(field.href)
                        .text_xs()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .child(field.link_label)
                                .child(Icon::new(IconName::ExternalLink).xsmall()),
                        ),
                ),
        )
        .child(Input::new(field.input).mask_toggle())
        .child(div().text_xs().text_color(field.muted).child(field.hint))
        .when_some(field.error, |column, message| {
            column.child(div().text_xs().text_color(field.danger).child(message))
        })
}
