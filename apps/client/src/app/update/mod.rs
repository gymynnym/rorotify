mod dialog;

pub(super) use dialog::overlay;

use crate::{
    app::{Client, Overlay},
    integration::update::{
        self, CheckOutcome, InstallSupport, ManualReason, PackageManager, ReleaseInfo,
    },
};
use gpui::{AppContext, Context};
use rust_i18n::t;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(in crate::app) enum UpdatePhase {
    #[default]
    Idle,
    Checking {
        manual: bool,
    },
    UpToDate,
    Available(ReleaseInfo),
    Downloading(ReleaseInfo),
    Applying(ReleaseInfo),
    RestartRequired(ReleaseInfo),
    Error(String),
}

pub(in crate::app) struct Updater {
    pub phase: UpdatePhase,
    pub support: InstallSupport,
    pub dismissed_notice: bool,
}

impl Updater {
    pub(in crate::app) fn new() -> Self {
        Self {
            phase: UpdatePhase::Idle,
            support: update::detect_install_support(),
            dismissed_notice: false,
        }
    }

    pub(in crate::app) fn busy(&self) -> bool {
        matches!(
            self.phase,
            UpdatePhase::Checking { .. } | UpdatePhase::Downloading(_) | UpdatePhase::Applying(_)
        )
    }

    pub(in crate::app) fn progress_message(&self) -> Option<String> {
        match &self.phase {
            UpdatePhase::Checking { manual: true } => {
                Some(t!("update.status.checking").into_owned())
            }
            UpdatePhase::Downloading(info) => Some(
                t!(
                    "update.status.downloading",
                    version = info.version.to_string()
                )
                .into_owned(),
            ),
            UpdatePhase::Applying(info) => {
                Some(t!("update.status.applying", version = info.version.to_string()).into_owned())
            }
            _ => None,
        }
    }

    pub(in crate::app) fn error(&self) -> Option<&str> {
        match &self.phase {
            UpdatePhase::Error(message) => Some(message.as_str()),
            _ => None,
        }
    }

    pub(in crate::app) fn available(&self) -> Option<&ReleaseInfo> {
        match &self.phase {
            UpdatePhase::Available(info)
            | UpdatePhase::Downloading(info)
            | UpdatePhase::Applying(info)
            | UpdatePhase::RestartRequired(info) => Some(info),
            _ => None,
        }
    }

    pub(in crate::app) fn banner_version(&self) -> Option<String> {
        if self.dismissed_notice {
            return None;
        }
        match &self.phase {
            UpdatePhase::Available(info) => Some(info.version.to_string()),
            _ => None,
        }
    }

    pub(in crate::app) fn restart_required(&self) -> bool {
        matches!(self.phase, UpdatePhase::RestartRequired(_))
    }

    pub(in crate::app) fn can_install_in_app(&self) -> bool {
        matches!(self.support, InstallSupport::Supported(_))
            && matches!(&self.phase, UpdatePhase::Available(info) if info.signature_url.is_some())
    }

    pub(in crate::app) fn manual_hint(&self) -> Option<String> {
        if let InstallSupport::ManualOnly(reason) = self.support {
            let message = match reason {
                ManualReason::DevBuild => t!("settings.updates.hint_dev"),
                ManualReason::UnsupportedPlatform => t!("settings.updates.hint_unsupported"),
                ManualReason::AppTranslocated => t!("settings.updates.hint_translocated"),
                ManualReason::NotAppBundle => t!("settings.updates.hint_not_bundle"),
                ManualReason::ReadOnlyInstallDir => t!("settings.updates.hint_read_only"),
                ManualReason::MissingSigningKey => t!("settings.updates.hint_missing_key"),
                ManualReason::PackageManaged(PackageManager::Homebrew) => {
                    t!("settings.updates.hint_homebrew")
                }
                ManualReason::PackageManaged(PackageManager::Scoop) => {
                    t!("settings.updates.hint_scoop")
                }
            };
            return Some(message.into_owned());
        }
        if matches!(&self.phase, UpdatePhase::Available(info) if info.signature_url.is_none()) {
            return Some(t!("integration.update.signature_missing").into_owned());
        }
        None
    }

    pub(in crate::app) fn dismiss_result(&mut self) {
        if matches!(self.phase, UpdatePhase::Error(_) | UpdatePhase::UpToDate) {
            self.phase = UpdatePhase::Idle;
        }
        self.dismissed_notice = true;
    }
}

impl Client {
    pub(super) fn init_updater(&mut self, cx: &mut Context<Self>) {
        cx.background_spawn(async {
            update::cleanup_previous_backups();
        })
        .detach();
        if self.config.value.updates.check_on_startup {
            self.check_for_updates(false, cx);
        }
    }

    pub(in crate::app) fn check_for_updates(&mut self, manual: bool, cx: &mut Context<Self>) {
        if self.updater.busy() || self.updater.restart_required() {
            return;
        }
        self.updater.phase = UpdatePhase::Checking { manual };
        if manual {
            self.updater.dismissed_notice = false;
        }
        cx.notify();
        let check = cx.background_spawn(async move { update::check_latest(manual) });
        cx.spawn(async move |client, cx| {
            let outcome = check.await;
            let _ = client.update(cx, |client, cx| {
                if !matches!(client.updater.phase, UpdatePhase::Checking { .. }) {
                    return;
                }
                match outcome {
                    Ok(CheckOutcome::Available(info)) => {
                        client.updater.phase = UpdatePhase::Available(*info);
                        client.updater.dismissed_notice = false;
                    }
                    Ok(CheckOutcome::UpToDate) => {
                        client.updater.phase = if manual {
                            UpdatePhase::UpToDate
                        } else {
                            UpdatePhase::Idle
                        };
                    }
                    Err(error) => {
                        client.updater.phase = if manual {
                            UpdatePhase::Error(error.to_string())
                        } else {
                            UpdatePhase::Idle
                        };
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::app) fn install_available_update(&mut self, cx: &mut Context<Self>) {
        let InstallSupport::Supported(target) = self.updater.support.clone() else {
            return;
        };
        let UpdatePhase::Available(release) = self.updater.phase.clone() else {
            return;
        };
        if release.signature_url.is_none() {
            self.updater.phase =
                UpdatePhase::Error(t!("integration.update.signature_missing").into_owned());
            cx.notify();
            return;
        }

        self.updater.phase = UpdatePhase::Downloading(release.clone());
        self.updater.dismissed_notice = false;
        cx.notify();

        let release_for_download = release.clone();
        let download =
            cx.background_spawn(async move { update::download_and_verify(&release_for_download) });
        cx.spawn(async move |client, cx| {
            let verified = match download.await {
                Ok(archive) => archive,
                Err(error) => {
                    let _ = client.update(cx, |client, cx| {
                        client.updater.phase = UpdatePhase::Error(error.to_string());
                        cx.notify();
                    });
                    return;
                }
            };
            let _ = client.update(cx, |client, cx| {
                client.updater.phase = UpdatePhase::Applying(release.clone());
                cx.notify();
            });
            let target_for_apply = target.clone();
            let applied = cx
                .background_spawn(async move { update::apply_update(verified, &target_for_apply) })
                .await;
            if let Err(error) = applied {
                let _ = client.update(cx, |client, cx| {
                    client.updater.phase = UpdatePhase::Error(error.to_string());
                    cx.notify();
                });
                return;
            }
            let _ = client.update(cx, |client, cx| {
                client.auth_login.take();
                client.gam.connection.take();
                client.flush_config();
                client.playback.shutdown();
                match update::spawn_relaunch(&target) {
                    Ok(()) => cx.quit(),
                    Err(_) => {
                        client.updater.phase = UpdatePhase::RestartRequired(release);
                        if client.overlay == Overlay::Update {
                            client.overlay = Overlay::None;
                        }
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub(in crate::app) fn skip_available_update(&mut self, cx: &mut Context<Self>) {
        let UpdatePhase::Available(info) = &self.updater.phase else {
            return;
        };
        let version = info.version.clone();
        self.updater.phase = UpdatePhase::Idle;
        self.updater.dismissed_notice = true;
        if self.overlay == Overlay::Update {
            self.overlay = Overlay::None;
        }
        cx.background_spawn(async move {
            let _ = update::skip_version(&version);
        })
        .detach();
        cx.notify();
    }

    pub(in crate::app) fn open_update_dialog(&mut self, cx: &mut Context<Self>) {
        self.settings = None;
        self.overlay = Overlay::Update;
        cx.notify();
    }
}
