use rust_i18n::t;
mod avatars;
mod invitation;
mod menu;
mod participants;
pub(in crate::app) mod permissions;
mod qr;

use crate::app::{Client, Overlay};
use gpui::{AppContext, Context, Entity, Task, Window};
use gpui_kit::component::input::InputState;
use rorotify_gam::{
    crypto::Invitation,
    protocol::View,
    session::{GamConnection, GamEvent, Identity, Options},
    state::{Profile, SharedState},
};

pub(super) struct Gam {
    identity: Identity,
    pub(super) connection: Option<GamConnection>,
    events: Option<Task<()>>,
    view: Option<View>,
    state: SharedState,
    invitation: Option<String>,
    invitation_qr: Option<std::sync::Arc<gpui::Image>>,
    input: Entity<InputState>,
    pending_link: Option<String>,
    revision: Option<u64>,
    pub status: String,
    pub error: Option<String>,
    avatars: std::collections::BTreeMap<String, std::sync::Arc<gpui::Image>>,
    avatar_requests: std::collections::BTreeSet<String>,
    avatar_tasks: Vec<Task<()>>,
    preview_avatar: Option<(String, std::sync::Arc<gpui::Image>)>,
    preview_avatar_loading: Option<String>,
    preview_avatar_task: Option<Task<()>>,
    permission_controls: std::collections::BTreeMap<String, participants::PermissionControl>,
    permission_locale: Option<String>,
}
impl Gam {
    pub fn new(window: &mut Window, cx: &mut Context<Client>) -> Self {
        let pending_link = std::env::args().find(|arg| arg.starts_with("rorotify://gam/"));
        Self {
            identity: Identity::create(),
            connection: None,
            events: None,
            view: None,
            state: SharedState::default(),
            invitation: None,
            invitation_qr: None,
            input: cx
                .new(|cx| InputState::new(window, cx).placeholder("rorotify://gam/…#invite=…")),
            pending_link,
            revision: None,
            status: String::new(),
            error: None,
            avatars: Default::default(),
            avatar_requests: Default::default(),
            avatar_tasks: Vec::new(),
            preview_avatar: None,
            preview_avatar_loading: None,
            preview_avatar_task: None,
            permission_controls: Default::default(),
            permission_locale: None,
        }
    }
    pub fn active(&self) -> bool {
        self.connection.is_some()
    }
    pub(super) fn joining(&self) -> bool {
        self.active()
            && !self
                .view
                .as_ref()
                .is_some_and(|view| view.join_complete(&self.identity.id, &self.state))
    }

    pub(in crate::app) fn in_progress_status(&self) -> Option<&str> {
        let transitioning = self.active()
            && (self.joining() || self.view.as_ref().is_none_or(|view| view.host.is_empty()));
        (transitioning && !self.status.is_empty()).then_some(self.status.as_str())
    }

    pub(in crate::app) fn notice(&self) -> Option<&str> {
        (!self.active() && !self.status.is_empty()).then_some(self.status.as_str())
    }

    pub(in crate::app) fn dismiss_notice(&mut self) {
        if !self.active() {
            self.status.clear();
        }
    }

    pub(super) fn host(&self) -> bool {
        self.view
            .as_ref()
            .is_some_and(|v| v.host == self.identity.id)
    }
}
impl Client {
    pub(in crate::app) fn current_gam_profile(&self) -> anyhow::Result<Profile> {
        let settings = &self.config.value.gam;
        let profile = Profile {
            id: self.gam.identity.id.clone(),
            username: if settings.profile.username.trim().is_empty() {
                self.playback.user_name()
            } else {
                settings.profile.username.trim().into()
            },
            avatar: (!settings.profile.avatar.trim().is_empty())
                .then(|| settings.profile.avatar.trim().to_owned()),
        };
        profile.validate()?;
        Ok(profile)
    }
    pub(in crate::app) fn start_gam(
        &mut self,
        invitation: Option<Invitation>,
        overlay: Overlay,
        cx: &mut Context<Self>,
    ) {
        let result = (|| -> anyhow::Result<()> {
            anyhow::ensure!(
                self.playback.authenticated(),
                "{}",
                t!("gam.error.auth_required")
            );
            anyhow::ensure!(!self.gam.active(), "{}", t!("gam.error.already_active"));
            let settings = &self.config.value.gam;
            let profile = self.current_gam_profile()?;
            let (connection, events) = GamConnection::start(
                settings.server_url.clone(),
                self.gam.identity.clone(),
                profile,
                invitation,
                Options {
                    default_permissions: settings.permissions,
                    ..Default::default()
                },
            );
            self.playback.enter_gam(connection.sender())?;
            self.cancel_library_collection(cx);
            self.gam.connection = Some(connection);
            self.gam.error = None;
            self.gam.revision = None;
            self.gam.status = t!("gam.status.connecting").into_owned();
            self.overlay = overlay;
            self.gam.events = Some(cx.spawn(async move |client, cx| {
                while let Ok(event) = events.recv().await {
                    if client
                        .update(cx, |client, cx| client.handle_gam_event(event, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            }));
            Ok(())
        })();
        if let Err(error) = result {
            self.gam.error = Some(error.to_string());
        }
        cx.notify();
    }
    fn handle_gam_event(&mut self, event: GamEvent, cx: &mut Context<Self>) {
        let needs_full_refresh = match &event {
            GamEvent::Position { .. } => false,
            GamEvent::Snapshot { view, state } => {
                self.gam.view.as_ref().is_none_or(|previous| {
                    previous.version != view.version
                        || previous.epoch != view.epoch
                        || previous.host != view.host
                        || previous.pending.len() != view.pending.len()
                }) || self.gam.state.profiles != state.profiles
                    || self.gam.state.permissions != state.permissions
            }
            _ => true,
        };
        let revision_changed = matches!(
            &event, GamEvent::Snapshot { view, .. }
                if self.gam.revision != Some(view.committed.revision)
        );
        self.apply_gam(event, revision_changed, cx);
        self.notify_playback(cx);
        if revision_changed {
            self.notify_queue(cx);
        }
        if needs_full_refresh {
            cx.notify();
        }
    }

    fn apply_gam(&mut self, event: GamEvent, revision_changed: bool, cx: &mut Context<Self>) {
        match event {
            GamEvent::Joined { invitation } => {
                if let Some(previous) = self.gam.invitation_qr.take() {
                    previous.remove_asset(cx);
                }
                self.gam.invitation_qr = qr::build_qr_image(&invitation);
                self.gam.invitation = Some(invitation);
                self.gam.status = t!("gam.status.connecting_peers").into_owned();
            }
            GamEvent::Snapshot { view, state } => {
                let joined = view.join_complete(&self.gam.identity.id, &state);
                let ready = joined && !view.host.is_empty();
                let host = view.host == self.gam.identity.id;
                let permissions = state
                    .permissions
                    .get(&self.gam.identity.id)
                    .copied()
                    .unwrap_or(state.default_permissions);
                self.playback
                    .gam_snapshot(&state, permissions, host, ready, revision_changed);
                self.gam.revision = Some(view.committed.revision);
                self.gam.status = if ready {
                    t!("gam.status.members_count", count = view.members.len()).into_owned()
                } else if joined {
                    t!("gam.status.host_succession").into_owned()
                } else {
                    t!("gam.status.joining").into_owned()
                };
                self.gam.view = Some(*view);
                self.gam.state = *state;
                self.load_gam_avatars(cx);
                if revision_changed {
                    self.gam.error = None;
                }
            }
            GamEvent::Position {
                item,
                position_ms,
                playing,
            } => self.playback.gam_position(item, position_ms, playing),
            GamEvent::Status(status) => self.gam.status = status,
            GamEvent::Error(error) => {
                self.gam.clear_pending_permissions();
                self.gam.error = Some(error);
            }
            GamEvent::Left => {
                self.reset_gam(cx);
                self.gam.status = t!("gam.status.left").into_owned();
            }
        }
    }
    fn reset_gam(&mut self, cx: &mut Context<Self>) {
        self.gam.clear_avatars(cx);
        self.gam.permission_controls.clear();
        self.gam.connection.take();
        self.gam.view = None;
        self.gam.state = SharedState::default();
        self.gam.invitation = None;
        if let Some(previous) = self.gam.invitation_qr.take() {
            previous.remove_asset(cx);
        }
        self.gam.revision = None;
        self.cancel_library_collection(cx);
        self.playback.leave_gam();
    }

    pub(in crate::app) fn leave_gam(&mut self, cx: &mut Context<Self>) {
        self.gam.events.take();
        self.reset_gam(cx);
        self.gam.error = None;
        self.gam.status.clear();
        self.overlay = Overlay::None;
        cx.notify();
    }
    pub(crate) fn receive_gam_link(&mut self, link: String, cx: &mut Context<Self>) {
        self.gam.pending_link = Some(link);
        self.open_pending_gam(cx);
    }
    pub(in crate::app) fn open_pending_gam(&mut self, cx: &mut Context<Self>) {
        if self.playback.authenticated()
            && !self.gam.active()
            && let Some(link) = self.gam.pending_link.take()
        {
            match Invitation::parse(&link) {
                Ok(invitation) => self.start_gam(Some(invitation), Overlay::GamParticipants, cx),
                Err(error) => self.gam.error = Some(error.to_string()),
            }
        }
    }
}
