use super::{
    Client,
    cursor::Target,
    library::ActionNotice,
    motion::{Surface, enter, feedback},
    playback,
};
use crate::fonts::media_label;
use gpui::{Context, Div, SharedString, div, prelude::*};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme, Icon, Sizable, button::*, h_flex, label::Label, shimmer::ShimmerText,
        spinner::Spinner, status_bar::StatusBar, tooltip::Tooltip,
    },
};
use rust_i18n::t;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StatusKind {
    Error,
    Warning,
    Progress,
    Success,
    Info,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StatusAction {
    CancelCollection,
    DismissPlaybackError,
    DismissGamError,
    DismissLibraryAction,
    DismissSoloistResult,
    DismissGamNotice,
    DismissUpdateResult,
    OpenUpdateDialog,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct StatusItem {
    kind: StatusKind,
    message: String,
    action: Option<StatusAction>,
}

struct StatusSources<'a> {
    collection_loading_title: Option<&'a str>,
    soloist_installing: bool,
    update_progress: Option<&'a str>,
    playback_error: Option<&'a str>,
    playback_error_dismissable: bool,
    gam_error: Option<&'a str>,
    library_action_error: Option<&'a str>,
    soloist_error: Option<&'a str>,
    update_error: Option<&'a str>,
    checking_catalog: bool,
    filter_progress: Option<(usize, usize)>,
    loading_more: bool,
    gam_progress: Option<&'a str>,
    keybindings_error: Option<&'a str>,
    config_error: Option<&'a str>,
    themes_error: Option<&'a str>,
    soloist_pairing_required: bool,
    update_restart_required: bool,
    soloist_succeeded: bool,
    library_notice: Option<&'a ActionNotice>,
    gam_notice: Option<&'a str>,
    update_available_version: Option<&'a str>,
}

fn select_status(sources: StatusSources<'_>) -> Option<StatusItem> {
    if let Some(title) = sources.collection_loading_title {
        return Some(StatusItem {
            kind: StatusKind::Progress,
            message: t!("library.loading_collection", title = title).into_owned(),
            action: Some(StatusAction::CancelCollection),
        });
    }
    if sources.soloist_installing {
        return Some(StatusItem {
            kind: StatusKind::Progress,
            message: t!("settings.soloist.installing").into_owned(),
            action: None,
        });
    }
    if let Some(progress) = sources.update_progress {
        return Some(StatusItem {
            kind: StatusKind::Progress,
            message: progress.to_owned(),
            action: None,
        });
    }
    if let Some(error) = sources.playback_error {
        return Some(StatusItem {
            kind: StatusKind::Error,
            message: error.to_owned(),
            action: sources
                .playback_error_dismissable
                .then_some(StatusAction::DismissPlaybackError),
        });
    }
    if let Some(error) = sources.gam_error {
        return Some(StatusItem {
            kind: StatusKind::Error,
            message: error.to_owned(),
            action: Some(StatusAction::DismissGamError),
        });
    }
    if let Some(error) = sources.library_action_error {
        return Some(StatusItem {
            kind: StatusKind::Error,
            message: error.to_owned(),
            action: Some(StatusAction::DismissLibraryAction),
        });
    }
    if let Some(error) = sources.soloist_error {
        return Some(StatusItem {
            kind: StatusKind::Error,
            message: error.to_owned(),
            action: Some(StatusAction::DismissSoloistResult),
        });
    }
    if let Some(error) = sources.update_error {
        return Some(StatusItem {
            kind: StatusKind::Error,
            message: error.to_owned(),
            action: Some(StatusAction::DismissUpdateResult),
        });
    }
    if sources.checking_catalog {
        return Some(StatusItem {
            kind: StatusKind::Progress,
            message: t!("library.checking_catalog").into_owned(),
            action: None,
        });
    }
    if let Some((scanned, total)) = sources.filter_progress {
        return Some(StatusItem {
            kind: StatusKind::Progress,
            message: t!(
                "library.scanning_progress",
                scanned = scanned,
                total = total
            )
            .into_owned(),
            action: None,
        });
    }
    if sources.loading_more {
        return Some(StatusItem {
            kind: StatusKind::Progress,
            message: t!("library.loading_more").into_owned(),
            action: None,
        });
    }
    if let Some(status) = sources.gam_progress {
        return Some(StatusItem {
            kind: StatusKind::Progress,
            message: status.to_owned(),
            action: None,
        });
    }
    if let Some(warning) = sources
        .keybindings_error
        .or(sources.config_error)
        .or(sources.themes_error)
    {
        return Some(StatusItem {
            kind: StatusKind::Warning,
            message: warning.to_owned(),
            action: None,
        });
    }
    if sources.soloist_pairing_required {
        return Some(StatusItem {
            kind: StatusKind::Warning,
            message: t!("playback.status.select_device_hint").into_owned(),
            action: None,
        });
    }
    if sources.update_restart_required {
        return Some(StatusItem {
            kind: StatusKind::Success,
            message: t!("update.status.restart_required").into_owned(),
            action: None,
        });
    }
    if sources.soloist_succeeded {
        return Some(StatusItem {
            kind: StatusKind::Success,
            message: t!("settings.soloist.success").into_owned(),
            action: Some(StatusAction::DismissSoloistResult),
        });
    }
    if let Some(notice) = sources.library_notice {
        let (kind, message) = match notice {
            ActionNotice::Success(message) => (StatusKind::Success, message.clone()),
            ActionNotice::Info(message) => (StatusKind::Info, message.clone()),
        };
        return Some(StatusItem {
            kind,
            message,
            action: Some(StatusAction::DismissLibraryAction),
        });
    }
    if let Some(notice) = sources.gam_notice {
        return Some(StatusItem {
            kind: StatusKind::Info,
            message: notice.to_owned(),
            action: Some(StatusAction::DismissGamNotice),
        });
    }
    if let Some(version) = sources.update_available_version {
        return Some(StatusItem {
            kind: StatusKind::Info,
            message: t!("update.status.available", version = version).into_owned(),
            action: Some(StatusAction::OpenUpdateDialog),
        });
    }
    None
}

impl Client {
    fn status_item(&self) -> Option<StatusItem> {
        let update_progress = self.updater.progress_message();
        let update_available = self.updater.banner_version();
        select_status(StatusSources {
            collection_loading_title: self.library.collection_loading_title(),
            soloist_installing: self.soloist_installer.installing(),
            update_progress: update_progress.as_deref(),
            playback_error: self.playback.error_message().map(String::as_str),
            playback_error_dismissable: self.playback.dismissable_error(),
            gam_error: self.gam.error.as_deref(),
            library_action_error: self.library.action_error(),
            soloist_error: self.soloist_installer.error(),
            update_error: self.updater.error(),
            checking_catalog: self.library.checking_catalog(),
            filter_progress: self.library.filter_progress(),
            loading_more: self.library.loading_more(),
            gam_progress: self.gam.in_progress_status(),
            keybindings_error: self.bindings.error.as_deref(),
            config_error: self.config.error.as_deref(),
            themes_error: self.themes.error.as_deref(),
            soloist_pairing_required: self.playback.soloist_pairing_required,
            update_restart_required: self.updater.restart_required(),
            soloist_succeeded: self.soloist_installer.succeeded(),
            library_notice: self.library.action_notice(),
            gam_notice: self.gam.notice(),
            update_available_version: update_available.as_deref(),
        })
    }

    fn status_alert(&self, item: StatusItem, cx: &mut Context<Self>) -> Div {
        let colors = cx.theme();
        let (icon_color, text_color) = match item.kind {
            StatusKind::Error => (colors.danger, colors.danger),
            StatusKind::Warning => (colors.warning, colors.warning),
            StatusKind::Progress => (colors.muted_foreground, colors.muted_foreground),
            StatusKind::Success => (colors.success, colors.foreground),
            StatusKind::Info => (colors.info, colors.foreground),
        };
        let tooltip_text = SharedString::from(item.message.clone());

        let leading = match item.kind {
            StatusKind::Error => Icon::new(IconName::CircleX)
                .xsmall()
                .text_color(icon_color)
                .into_any_element(),
            StatusKind::Warning => Icon::new(IconName::TriangleAlert)
                .xsmall()
                .text_color(icon_color)
                .into_any_element(),
            StatusKind::Progress => Spinner::new().xsmall().color(icon_color).into_any_element(),
            StatusKind::Success => Icon::new(IconName::CircleCheck)
                .xsmall()
                .text_color(icon_color)
                .into_any_element(),
            StatusKind::Info => Icon::new(IconName::Info)
                .xsmall()
                .text_color(icon_color)
                .into_any_element(),
        };

        let message = if item.kind == StatusKind::Progress {
            ShimmerText::new(item.message)
                .id("status-bar-progress-shimmer")
                .text_xs()
                .text_color(text_color)
                .truncate()
                .into_any_element()
        } else {
            media_label(item.message, cx)
                .text_xs()
                .text_color(text_color)
                .truncate()
                .into_any_element()
        };

        let mut row = h_flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_1p5()
            .child(div().flex_shrink_0().child(leading))
            .child(
                div()
                    .id("status-bar-notice")
                    .flex_1()
                    .min_w_0()
                    .tooltip(move |window, cx| Tooltip::new(tooltip_text.clone()).build(window, cx))
                    .child(message),
            );

        if let Some(action) = item.action {
            row = match action {
                StatusAction::CancelCollection => row.child(
                    Button::new("cancel-library-collection")
                        .xsmall()
                        .ghost()
                        .label(t!("common.cancel").into_owned())
                        .map(feedback)
                        .target(Target::CancelLoad, cx)
                        .on_click(cx.listener(|client, _, _, cx| {
                            client.cancel_library_collection(cx);
                        })),
                ),
                StatusAction::OpenUpdateDialog => row
                    .child(
                        Button::new("open-update-dialog")
                            .xsmall()
                            .ghost()
                            .label(t!("update.status.view").into_owned())
                            .map(feedback)
                            .on_click(cx.listener(|client, _, _, cx| {
                                client.open_update_dialog(cx);
                            })),
                    )
                    .child(
                        Button::new("dismiss-update-banner")
                            .xsmall()
                            .ghost()
                            .icon(IconName::X)
                            .accessibility_label(t!("library.dismiss_notice").into_owned())
                            .map(feedback)
                            .on_click(cx.listener(|client, _, _, cx| {
                                client.updater.dismiss_result();
                                cx.notify();
                            })),
                    ),
                StatusAction::DismissPlaybackError
                | StatusAction::DismissGamError
                | StatusAction::DismissLibraryAction
                | StatusAction::DismissSoloistResult
                | StatusAction::DismissGamNotice
                | StatusAction::DismissUpdateResult => row.child(
                    Button::new("dismiss-status-notice")
                        .xsmall()
                        .ghost()
                        .icon(IconName::X)
                        .accessibility_label(t!("library.dismiss_notice").into_owned())
                        .map(feedback)
                        .on_click(cx.listener(move |client, _, _, cx| match action {
                            StatusAction::DismissPlaybackError => {
                                client.playback.dismiss_error();
                                client.notify_playback(cx);
                            }
                            StatusAction::DismissGamError => {
                                client.gam.error = None;
                                cx.notify();
                            }
                            StatusAction::DismissLibraryAction => {
                                client.dismiss_library_action(cx);
                            }
                            StatusAction::DismissSoloistResult => {
                                client.soloist_installer.dismiss_result();
                                cx.notify();
                            }
                            StatusAction::DismissGamNotice => {
                                client.gam.dismiss_notice();
                                cx.notify();
                            }
                            StatusAction::DismissUpdateResult => {
                                client.updater.dismiss_result();
                                cx.notify();
                            }
                            StatusAction::CancelCollection | StatusAction::OpenUpdateDialog => {
                                unreachable!()
                            }
                        })),
                ),
            };
        }

        div()
            .flex_1()
            .min_w_0()
            .child(enter("status-bar-notice-entry", Surface::Notice, row))
    }

    pub(super) fn status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let alert = self.status_item().map(|item| self.status_alert(item, cx));
        let move_hint = (self.cursor.moving.is_some() || self.library.playlist_moving())
            .then(|| self.bindings.move_hint())
            .or_else(|| {
                self.cursor
                    .visual
                    .as_ref()
                    .map(|_| t!("playback.queue.visual").into_owned())
            });
        let left_area = h_flex()
            .w_full()
            .min_w_0()
            .items_center()
            .gap_3()
            .when_some(alert, |row, item| row.child(item))
            .when_some(move_hint, |row, hint| {
                row.child(div().flex_shrink_0().child(Label::new(hint).text_xs()))
            });

        StatusBar::new()
            .child(left_area)
            .right(playback::devices::render(&self.playback, &self.cursor, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_sources() -> StatusSources<'static> {
        StatusSources {
            collection_loading_title: None,
            soloist_installing: false,
            update_progress: None,
            playback_error: None,
            playback_error_dismissable: false,
            gam_error: None,
            library_action_error: None,
            soloist_error: None,
            update_error: None,
            checking_catalog: false,
            filter_progress: None,
            loading_more: false,
            gam_progress: None,
            keybindings_error: None,
            config_error: None,
            themes_error: None,
            soloist_pairing_required: false,
            update_restart_required: false,
            soloist_succeeded: false,
            library_notice: None,
            gam_notice: None,
            update_available_version: None,
        }
    }

    #[test]
    fn returns_none_when_idle() {
        assert_eq!(select_status(empty_sources()), None);
    }

    #[test]
    fn prioritizes_cancellable_progress_over_errors_and_warnings() {
        let mut sources = empty_sources();
        sources.collection_loading_title = Some("Kind of Blue");
        sources.playback_error = Some("No active device");
        sources.config_error = Some("Invalid config");

        let item = select_status(sources).unwrap();
        assert_eq!(item.kind, StatusKind::Progress);
        assert_eq!(item.action, Some(StatusAction::CancelCollection));
        assert!(item.message.contains("Kind of Blue"));
    }

    #[test]
    fn prioritizes_errors_over_background_progress_warnings_and_notices() {
        let notice = ActionNotice::Success("Added".into());
        let mut sources = empty_sources();
        sources.playback_error = Some("Playback failed");
        sources.playback_error_dismissable = true;
        sources.loading_more = true;
        sources.config_error = Some("Config warning");
        sources.library_notice = Some(&notice);

        let item = select_status(sources).unwrap();
        assert_eq!(item.kind, StatusKind::Error);
        assert_eq!(item.message, "Playback failed");
        assert_eq!(item.action, Some(StatusAction::DismissPlaybackError));
    }

    #[test]
    fn prioritizes_background_progress_over_warnings_and_success() {
        let mut sources = empty_sources();
        sources.filter_progress = Some((25, 100));
        sources.config_error = Some("Config warning");
        sources.soloist_succeeded = true;

        let item = select_status(sources).unwrap();
        assert_eq!(item.kind, StatusKind::Progress);
        assert_eq!(item.action, None);
        assert!(item.message.contains("25"));
        assert!(item.message.contains("100"));
    }

    #[test]
    fn shows_warnings_success_and_info_in_order() {
        let success = ActionNotice::Success("Enqueued".into());
        let info = ActionNotice::Info("Skipped 2 tracks".into());

        let mut sources = empty_sources();
        sources.config_error = Some("Check config.toml");
        sources.soloist_succeeded = true;
        sources.library_notice = Some(&success);
        let warning_item = select_status(sources).unwrap();
        assert_eq!(warning_item.kind, StatusKind::Warning);
        assert_eq!(warning_item.message, "Check config.toml");

        let mut sources = empty_sources();
        sources.library_notice = Some(&success);
        sources.gam_notice = Some("Left Gam.");
        let success_item = select_status(sources).unwrap();
        assert_eq!(success_item.kind, StatusKind::Success);
        assert_eq!(
            success_item.action,
            Some(StatusAction::DismissLibraryAction)
        );

        let mut sources = empty_sources();
        sources.library_notice = Some(&info);
        let info_item = select_status(sources).unwrap();
        assert_eq!(info_item.kind, StatusKind::Info);
        assert_eq!(info_item.message, "Skipped 2 tracks");
    }

    #[test]
    fn surfaces_update_progress_errors_and_available_notices() {
        let mut sources = empty_sources();
        sources.update_progress = Some("Downloading update v0.2.0...");
        sources.update_error = Some("Previous error");
        let progress = select_status(sources).unwrap();
        assert_eq!(progress.kind, StatusKind::Progress);
        assert_eq!(progress.action, None);

        let mut sources = empty_sources();
        sources.update_error = Some("Signature verification failed");
        sources.update_available_version = Some("0.2.0");
        let error = select_status(sources).unwrap();
        assert_eq!(error.kind, StatusKind::Error);
        assert_eq!(error.action, Some(StatusAction::DismissUpdateResult));

        let mut sources = empty_sources();
        sources.update_available_version = Some("0.2.0");
        let available = select_status(sources).unwrap();
        assert_eq!(available.kind, StatusKind::Info);
        assert_eq!(available.action, Some(StatusAction::OpenUpdateDialog));
        assert!(available.message.contains("0.2.0"));
    }
}
