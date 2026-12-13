use super::controls::section;
use crate::{
    app::{Client, motion::feedback},
    integration::soloist::install::{self, SoloistStatus},
};
use anyhow::Context as _;
use gpui::{AppContext, Context, Div, div, prelude::*};
use gpui_kit::component::{ActiveTheme, Disableable, Sizable, button::*, h_flex, v_flex};
use rust_i18n::t;

#[derive(Default)]
pub(in crate::app) struct SoloistInstaller {
    status: Option<SoloistStatus>,
    installing: bool,
    result: Option<Result<(), String>>,
}

impl SoloistInstaller {
    pub(in crate::app) fn installing(&self) -> bool {
        self.installing
    }

    pub(in crate::app) fn error(&self) -> Option<&str> {
        match self.result.as_ref() {
            Some(Err(error)) => Some(error.as_str()),
            _ => None,
        }
    }

    pub(in crate::app) fn succeeded(&self) -> bool {
        matches!(self.result, Some(Ok(())))
    }

    pub(in crate::app) fn dismiss_result(&mut self) {
        self.result = None;
    }
}

impl Client {
    pub(super) fn check_soloist(&mut self, cx: &mut Context<Self>) {
        if self.soloist_installer.installing {
            return;
        }
        self.soloist_installer = SoloistInstaller::default();
        let check = cx.background_spawn(async { install::detect_status() });
        cx.spawn(async move |client, cx| {
            let status = check.await;
            let _ = client.update(cx, |client, cx| {
                let state = &mut client.soloist_installer;
                if !state.installing && state.status.is_none() {
                    match status {
                        Ok(status) => state.status = Some(status),
                        Err(error) => state.result = Some(Err(error.to_string())),
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn install_soloist(&mut self, cx: &mut Context<Self>) {
        if !can_install(self) {
            return;
        }
        self.soloist_installer.installing = true;
        self.soloist_installer.result = None;
        cx.notify();
        let download = cx.background_spawn(async { install::prepare() });
        cx.spawn(async move |client, cx| {
            let result: anyhow::Result<()> = async {
                let staged = download.await?;
                let receiver =
                    client.update(cx, |client, _| client.playback.install_soloist(staged))??;
                receiver
                    .recv()
                    .await
                    .with_context(|| t!("integration.soloist.install_failed"))?
            }
            .await;
            let _ = client.update(cx, |client, cx| {
                let state = &mut client.soloist_installer;
                state.installing = false;
                if result.is_ok() {
                    state.status = Some(SoloistStatus::Installed);
                    client.playback.refresh_devices();
                }
                state.result = Some(result.map_err(|error| error.to_string()));
                cx.notify();
            });
        })
        .detach();
    }
}

fn can_install(client: &Client) -> bool {
    client.soloist_installer.status.is_some()
        && !client.soloist_installer.installing
        && !client.playback.soloist_install_blocked()
        && install::check_support().is_ok()
}

pub(super) fn render(client: &Client, cx: &mut Context<Client>) -> Div {
    let state = &client.soloist_installer;
    let support = install::check_support();
    let muted = cx.theme().muted_foreground;
    let danger = cx.theme().danger;
    let status = match state.status {
        _ if state.installing => t!("settings.soloist.installing"),
        Some(SoloistStatus::Installed) => t!("settings.soloist.installed"),
        Some(SoloistStatus::External) => t!("settings.soloist.external"),
        Some(SoloistStatus::NotInstalled) => t!("settings.soloist.missing"),
        None if state.result.is_some() => t!("settings.soloist.unknown"),
        None => t!("settings.soloist.checking"),
    };
    let action = if state.status == Some(SoloistStatus::Installed) {
        t!("settings.soloist.update")
    } else {
        t!("settings.soloist.install")
    };
    let hint = match &support {
        Err(error) => error.to_string(),
        Ok(_) if client.playback.soloist_install_blocked() => {
            t!("integration.soloist.busy").into_owned()
        }
        Ok(_) => t!("settings.soloist.hint").into_owned(),
    };
    let status_loading = state.installing || (state.status.is_none() && state.result.is_none());
    let status_element = if status_loading {
        gpui_kit::component::shimmer::ShimmerText::new(status.into_owned())
            .id("soloist-status-shimmer")
            .text_sm()
            .flex_1()
            .into_any_element()
    } else {
        div()
            .text_sm()
            .flex_1()
            .child(status.into_owned())
            .into_any_element()
    };
    v_flex()
        .w_full()
        .flex_shrink_0()
        .gap_2()
        .child(section(
            "soloist",
            t!("settings.soloist.section").into_owned(),
        ))
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .gap_2()
                .child(status_element)
                .when(support.is_ok(), |row| {
                    row.child(
                        Button::new("soloist-install")
                            .small()
                            .primary()
                            .label(action.into_owned())
                            .disabled(!can_install(client))
                            .map(feedback)
                            .on_click(cx.listener(|client, _, _, cx| client.install_soloist(cx))),
                    )
                })
                .child(
                    Button::new("soloist-downloads")
                        .small()
                        .label(t!("settings.soloist.downloads").into_owned())
                        .map(feedback)
                        .on_click(|_, _, cx| cx.open_url(install::DOWNLOADS_PAGE_URL)),
                ),
        )
        .when(
            client.playback.soloist_pairing_required && !state.installing,
            |panel| {
                panel.child(
                    div()
                        .text_sm()
                        .child(t!("settings.soloist.pairing").into_owned()),
                )
            },
        )
        .child(div().text_xs().text_color(muted).child(hint))
        .when_some(state.result.as_ref(), |panel, result| {
            let message = div().text_xs();
            panel.child(match result {
                Ok(()) => message.child(t!("settings.soloist.success").into_owned()),
                Err(error) => message.text_color(danger).child(error.clone()),
            })
        })
}
