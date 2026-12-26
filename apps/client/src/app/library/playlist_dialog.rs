use gpui::{AppContext, Context, Div, Entity, Focusable, Subscription, Window, div, prelude::*};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme, Disableable, Sizable,
        button::*,
        h_flex,
        input::{Input, InputEvent, InputState},
        label::Label,
        spinner::Spinner,
        switch::Switch,
        v_flex,
    },
};
use rust_i18n::t;

use super::{Library, LibraryTab, actions::ActionNotice};
use crate::{
    app::{Client, Overlay, components::icon_button, motion::feedback},
    appearance::ui_size,
    integration::catalog::{Collection, CollectionKind, Item, Location, validate_playlist_details},
};

pub(super) struct PlaylistDetailsUpdate {
    pub playlist_id: String,
    pub name: String,
    pub description: Option<String>,
    pub public: Option<bool>,
}

pub(super) enum PlaylistDialogMode {
    Create,
    Edit {
        playlist_id: String,
        collaborative: bool,
    },
}

pub(super) struct PlaylistForm {
    mode: PlaylistDialogMode,
    name: Entity<InputState>,
    description: Entity<InputState>,
    public: bool,
    submitting: bool,
    error: Option<String>,
    _submit: Vec<Subscription>,
}

pub(super) struct PlaylistDeleteConfirm {
    playlist_id: String,
    playlist_title: String,
    submitting: bool,
    error: Option<String>,
}

pub(super) enum PlaylistDialog {
    Form(PlaylistForm),
    Delete(PlaylistDeleteConfirm),
}

impl PlaylistDialog {
    pub(super) fn submitting(&self) -> bool {
        match self {
            Self::Form(form) => form.submitting,
            Self::Delete(confirm) => confirm.submitting,
        }
    }
}

impl PlaylistForm {
    fn is_edit(&self) -> bool {
        matches!(self.mode, PlaylistDialogMode::Edit { .. })
    }

    fn collaborative(&self) -> bool {
        matches!(
            self.mode,
            PlaylistDialogMode::Edit {
                collaborative: true,
                ..
            }
        )
    }
}

impl Library {
    pub(in crate::app) fn playlist_dialog_submitting(&self) -> bool {
        self.playlist_dialog
            .as_ref()
            .is_some_and(PlaylistDialog::submitting)
    }

    pub(in crate::app) fn clear_playlist_dialog(&mut self) {
        self.playlist_dialog = None;
    }

    pub(super) fn apply_playlist_details_locally(
        &mut self,
        playlist_id: &str,
        name: &str,
        description: Option<&str>,
        public: Option<bool>,
    ) {
        self.navigation
            .update_playlist_details(playlist_id, name, description, public);
        update_page_items(
            &mut self.shelves[LibraryTab::Playlists.index()].page.items,
            playlist_id,
            name,
            description,
            public,
        );
        if self.navigation.location.source() == &Location::Playlists {
            update_page_items(&mut self.page.items, playlist_id, name, description, public);
        }
        if let Some(cache) = &mut self.playlist_edit.playlists_cache {
            for collection in cache {
                if collection.id == playlist_id {
                    update_collection(collection, name, description, public);
                }
            }
        }
    }
}

fn update_page_items(
    items: &mut [Item],
    playlist_id: &str,
    name: &str,
    description: Option<&str>,
    public: Option<bool>,
) {
    for item in items {
        if let Item::Collection(collection) = item
            && collection.kind == CollectionKind::Playlist
            && collection.id == playlist_id
        {
            update_collection(collection, name, description, public);
        }
    }
}

fn update_collection(
    collection: &mut Collection,
    name: &str,
    description: Option<&str>,
    public: Option<bool>,
) {
    collection.title = name.to_owned();
    collection.description = description.map(str::to_owned);
    if let Some(public) = public {
        collection.public = Some(public);
    }
}

impl Client {
    pub(in crate::app) fn open_create_playlist_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_playlist_form(PlaylistDialogMode::Create, "", "", true, window, cx);
    }

    pub(in crate::app) fn open_edit_playlist_dialog(
        &mut self,
        collection: &Collection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !collection.is_owned_by(self.playback.user_id()) {
            return;
        }
        let public = !collection.collaborative && collection.public.unwrap_or(false);
        self.open_playlist_form(
            PlaylistDialogMode::Edit {
                playlist_id: collection.id.clone(),
                collaborative: collection.collaborative,
            },
            &collection.title,
            collection.description.as_deref().unwrap_or_default(),
            public,
            window,
            cx,
        );
    }

    pub(in crate::app) fn open_delete_playlist_dialog(
        &mut self,
        collection: &Collection,
        cx: &mut Context<Self>,
    ) {
        if !collection.is_owned_by(self.playback.user_id()) {
            return;
        }
        self.library.playlist_dialog = Some(PlaylistDialog::Delete(PlaylistDeleteConfirm {
            playlist_id: collection.id.clone(),
            playlist_title: collection.title.clone(),
            submitting: false,
            error: None,
        }));
        self.overlay = Overlay::PlaylistEditor;
        cx.notify();
    }

    fn open_playlist_form(
        &mut self,
        mode: PlaylistDialogMode,
        initial_name: &str,
        initial_description: &str,
        public: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = cx.new(|cx| {
            let mut input = InputState::new(window, cx)
                .placeholder(t!("library.playlist_name_placeholder").into_owned());
            if !initial_name.is_empty() {
                input.set_value(initial_name.to_owned(), window, cx);
            }
            input
        });
        let description = cx.new(|cx| {
            let mut input = InputState::new(window, cx)
                .placeholder(t!("library.playlist_description_placeholder").into_owned());
            if !initial_description.is_empty() {
                input.set_value(initial_description.to_owned(), window, cx);
            }
            input
        });
        let name_sub = cx.subscribe(&name, |client, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                client.submit_playlist_dialog(cx);
            }
        });
        let description_sub = cx.subscribe(&description, |client, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                client.submit_playlist_dialog(cx);
            }
        });
        name.focus_handle(cx).focus(window, cx);
        self.library.playlist_dialog = Some(PlaylistDialog::Form(PlaylistForm {
            mode,
            name,
            description,
            public,
            submitting: false,
            error: None,
            _submit: vec![name_sub, description_sub],
        }));
        self.overlay = Overlay::PlaylistEditor;
        cx.notify();
    }

    pub(in crate::app) fn submit_playlist_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(PlaylistDialog::Form(form)) = &self.library.playlist_dialog else {
            return;
        };
        if form.submitting {
            return;
        }
        let raw_name = form.name.read(cx).value().to_string();
        let raw_description = form.description.read(cx).value().to_string();
        let (name, description) = match validate_playlist_details(&raw_name, &raw_description) {
            Ok(values) => values,
            Err(error) => {
                if let Some(PlaylistDialog::Form(form)) = &mut self.library.playlist_dialog {
                    form.error = Some(error.to_string());
                }
                cx.notify();
                return;
            }
        };
        let sent = match &form.mode {
            PlaylistDialogMode::Create => {
                self.library
                    .mutation_worker
                    .create_playlist(name, description, form.public)
            }
            PlaylistDialogMode::Edit {
                playlist_id,
                collaborative,
            } => {
                let public = (!collaborative).then_some(form.public);
                self.library.mutation_worker.update_playlist_details(
                    playlist_id.clone(),
                    name,
                    description,
                    public,
                )
            }
        };
        if let Some(PlaylistDialog::Form(form)) = &mut self.library.playlist_dialog {
            if sent {
                form.submitting = true;
                form.error = None;
            } else {
                form.error = Some(t!("library.error.connection_closed").into_owned());
            }
        }
        cx.notify();
    }

    pub(in crate::app) fn confirm_delete_playlist(&mut self, cx: &mut Context<Self>) {
        let Some(PlaylistDialog::Delete(confirm)) = &self.library.playlist_dialog else {
            return;
        };
        if confirm.submitting {
            return;
        }
        let playlist_id = confirm.playlist_id.clone();
        let playlist_title = confirm.playlist_title.clone();
        let sent = self
            .library
            .mutation_worker
            .delete_playlist(playlist_id, playlist_title);
        if let Some(PlaylistDialog::Delete(confirm)) = &mut self.library.playlist_dialog {
            if sent {
                confirm.submitting = true;
                confirm.error = None;
            } else {
                confirm.error = Some(t!("library.error.connection_closed").into_owned());
            }
        }
        cx.notify();
    }

    pub(super) fn finish_playlist_created(
        &mut self,
        result: Result<Collection, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(playlist) => {
                let title = playlist.title.clone();
                if self.overlay == Overlay::PlaylistEditor {
                    self.overlay = Overlay::None;
                    self.library.playlist_dialog = None;
                    self.focus.focus(window, cx);
                }
                self.library.action_error = None;
                self.library.saved_filter_stale = true;
                self.library.connection.invalidate_cache();
                self.library.shelf_connection.invalidate_cache();
                self.library.playlist_edit.playlists_cache = None;
                self.library.refresh_playlists_shelf();
                self.navigate_library(Location::Detail(playlist), window, cx);
                self.set_library_notice(
                    ActionNotice::Success(
                        t!("library.created_playlist", playlist = title).into_owned(),
                    ),
                    true,
                    cx,
                );
            }
            Err(error) => self.fail_playlist_dialog(error),
        }
    }

    pub(super) fn finish_playlist_updated(
        &mut self,
        update: PlaylistDetailsUpdate,
        result: Result<(), String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(()) => {
                if self.overlay == Overlay::PlaylistEditor {
                    self.overlay = Overlay::None;
                    self.library.playlist_dialog = None;
                    self.focus.focus(window, cx);
                }
                self.library.action_error = None;
                self.library.saved_filter_stale = true;
                self.library.connection.invalidate_cache();
                self.library.shelf_connection.invalidate_cache();
                self.library.apply_playlist_details_locally(
                    &update.playlist_id,
                    &update.name,
                    update.description.as_deref(),
                    update.public,
                );
                self.library.refresh_playlists_shelf();
                self.set_library_notice(
                    ActionNotice::Success(t!("library.updated_playlist").into_owned()),
                    true,
                    cx,
                );
            }
            Err(error) => self.fail_playlist_dialog(error),
        }
    }

    pub(super) fn finish_playlist_deleted(
        &mut self,
        playlist_id: String,
        playlist_title: String,
        result: Result<(), String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(()) => {
                if self.overlay == Overlay::PlaylistEditor {
                    self.overlay = Overlay::None;
                    self.library.playlist_dialog = None;
                    self.focus.focus(window, cx);
                }
                self.library.action_error = None;
                self.library.saved_filter_stale = true;
                self.library.connection.invalidate_cache();
                self.library.shelf_connection.invalidate_cache();
                if let Some(uri) = super::saved::playlist_uri(&playlist_id) {
                    self.library.saved.mark_known(uri, false);
                }
                self.library.remove_followed_playlist(&playlist_id);
                if let Some(previous) = self.library.navigation.leave_deleted_playlist(&playlist_id)
                {
                    self.apply_previous_page(previous, window, cx);
                }
                self.set_library_notice(
                    ActionNotice::Success(
                        t!("library.deleted_playlist", playlist = playlist_title).into_owned(),
                    ),
                    true,
                    cx,
                );
            }
            Err(error) => self.fail_playlist_dialog(error),
        }
    }

    fn fail_playlist_dialog(&mut self, error: String) {
        match &mut self.library.playlist_dialog {
            Some(PlaylistDialog::Form(form)) => {
                form.submitting = false;
                form.error = Some(error);
            }
            Some(PlaylistDialog::Delete(confirm)) => {
                confirm.submitting = false;
                confirm.error = Some(error);
            }
            None => {
                self.library.action_error = Some(error);
            }
        }
    }

    pub(in crate::app) fn playlist_dialog_overlay(&self, cx: &mut Context<Self>) -> Div {
        match self
            .library
            .playlist_dialog
            .as_ref()
            .expect("playlist dialog is initialized before opening")
        {
            PlaylistDialog::Form(form) => self.render_playlist_form(form, cx),
            PlaylistDialog::Delete(confirm) => self.render_playlist_delete(confirm, cx),
        }
    }

    fn render_playlist_form(&self, form: &PlaylistForm, cx: &mut Context<Self>) -> Div {
        let is_edit = form.is_edit();
        let collaborative = form.collaborative();
        let submitting = form.submitting;
        let title = if is_edit {
            t!("library.edit_playlist_title")
        } else {
            t!("library.create_playlist_title")
        }
        .into_owned();
        let submit_label = if is_edit {
            t!("common.save")
        } else {
            t!("library.create_playlist")
        }
        .into_owned();
        let close = icon_button(
            "close-playlist-dialog",
            IconName::X,
            t!("common.close").into_owned(),
        )
        .disabled(submitting)
        .on_click(cx.listener(|client, _, window, cx| {
            client.close_overlay(cx);
            client.focus.focus(window, cx);
        }));
        let field = |id: &'static str, label: String, control: Div| {
            h_flex()
                .w_full()
                .min_h(ui_size(32.))
                .flex_shrink_0()
                .gap_4()
                .items_center()
                .child(
                    div()
                        .w(ui_size(120.))
                        .flex_shrink_0()
                        .child(Label::new(label).id(id).text_sm()),
                )
                .child(div().flex_1().min_w_0().child(control))
        };
        let content = v_flex()
            .w_full()
            .gap_4()
            .child(field(
                "playlist-dialog-name",
                t!("library.playlist_name").into_owned(),
                div().child(
                    Input::new(&form.name)
                        .small()
                        .disabled(submitting)
                        .aria_label(t!("library.playlist_name").into_owned()),
                ),
            ))
            .child(field(
                "playlist-dialog-description",
                t!("library.playlist_description").into_owned(),
                div().child(
                    Input::new(&form.description)
                        .small()
                        .disabled(submitting)
                        .aria_label(t!("library.playlist_description").into_owned()),
                ),
            ))
            .child(field(
                "playlist-dialog-public",
                t!("library.playlist_public").into_owned(),
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Switch::new("playlist-dialog-public-switch")
                            .checked(form.public)
                            .disabled(submitting || collaborative)
                            .accessibility_label(t!("library.playlist_public").into_owned())
                            .on_change(cx.listener(|client, checked: &bool, _, cx| {
                                if let Some(PlaylistDialog::Form(form)) =
                                    &mut client.library.playlist_dialog
                                    && !form.collaborative()
                                {
                                    form.public = *checked;
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Label::new(
                            if form.public {
                                t!("library.playlist_visibility_public")
                            } else {
                                t!("library.playlist_visibility_private")
                            }
                            .into_owned(),
                        )
                        .text_sm()
                        .text_color(cx.theme().muted_foreground),
                    ),
            ))
            .when(collaborative, |view| {
                view.child(
                    Label::new(t!("library.playlist_collaborative_private_hint").into_owned())
                        .text_xs()
                        .text_color(cx.theme().muted_foreground),
                )
            })
            .when_some(form.error.as_ref(), |view, error| {
                view.child(
                    Label::new(error.clone())
                        .text_sm()
                        .text_color(cx.theme().danger),
                )
            })
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .items_center()
                    .gap_2()
                    .when(submitting, |row| {
                        row.child(Spinner::new().xsmall().color(cx.theme().muted_foreground))
                    })
                    .child(
                        Button::new("cancel-playlist-dialog")
                            .label(t!("common.cancel").into_owned())
                            .map(feedback)
                            .disabled(submitting)
                            .on_click(cx.listener(|client, _, window, cx| {
                                client.close_overlay(cx);
                                client.focus.focus(window, cx);
                            })),
                    )
                    .child(
                        Button::new("submit-playlist-dialog")
                            .primary()
                            .label(submit_label)
                            .map(feedback)
                            .disabled(submitting)
                            .on_click(cx.listener(|client, _, _, cx| {
                                client.submit_playlist_dialog(cx);
                            })),
                    ),
            );
        crate::app::components::dialog(title, content, close, cx)
    }

    fn render_playlist_delete(
        &self,
        confirm: &PlaylistDeleteConfirm,
        cx: &mut Context<Self>,
    ) -> Div {
        let submitting = confirm.submitting;
        let title = t!("library.delete_playlist_title").into_owned();
        let close = icon_button(
            "close-playlist-delete-dialog",
            IconName::X,
            t!("common.close").into_owned(),
        )
        .disabled(submitting)
        .on_click(cx.listener(|client, _, window, cx| {
            client.close_overlay(cx);
            client.focus.focus(window, cx);
        }));
        let content = v_flex()
            .w_full()
            .gap_4()
            .child(
                Label::new(
                    t!(
                        "library.delete_playlist_confirm",
                        playlist = confirm.playlist_title
                    )
                    .into_owned(),
                )
                .text_sm(),
            )
            .child(
                Label::new(t!("library.delete_playlist_hint").into_owned())
                    .text_xs()
                    .text_color(cx.theme().muted_foreground),
            )
            .when_some(confirm.error.as_ref(), |view, error| {
                view.child(
                    Label::new(error.clone())
                        .text_sm()
                        .text_color(cx.theme().danger),
                )
            })
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .items_center()
                    .gap_2()
                    .when(submitting, |row| {
                        row.child(Spinner::new().xsmall().color(cx.theme().muted_foreground))
                    })
                    .child(
                        Button::new("cancel-delete-playlist")
                            .label(t!("common.cancel").into_owned())
                            .map(feedback)
                            .disabled(submitting)
                            .on_click(cx.listener(|client, _, window, cx| {
                                client.close_overlay(cx);
                                client.focus.focus(window, cx);
                            })),
                    )
                    .child(
                        Button::new("confirm-delete-playlist")
                            .danger()
                            .label(t!("common.delete").into_owned())
                            .map(feedback)
                            .disabled(submitting)
                            .on_click(cx.listener(|client, _, _, cx| {
                                client.confirm_delete_playlist(cx);
                            })),
                    ),
            );
        crate::app::components::dialog(title, content, close, cx)
    }
}
