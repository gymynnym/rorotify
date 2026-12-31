use crate::integration::playback::PlaybackCommand;
use gpui::{AppContext, Context, Entity, FocusHandle, KeyBinding, Subscription, Window, actions};
use gpui_kit::component::slider::{SliderEvent, SliderState};

mod artwork;
mod components;
mod credentials;
mod cursor;
pub(crate) mod effect;
mod gam;
mod keybindings;
mod layout;
mod library;
mod motion;
mod playback;
mod resize;
mod settings;
mod status_bar;
mod title_bar;
mod update;

use gam::Gam;
use library::Library;
use playback::Playback;

actions!(client, [Quit, NextControl, PreviousControl]);

#[derive(Clone, Copy, Default, PartialEq)]
enum Overlay {
    #[default]
    None,
    Settings,
    GamJoin,
    GamParticipants,
    GamProfile,
    PlaylistEditor,
    Update,
}

struct AuthLogin {
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    _task: gpui::Task<()>,
}

impl Drop for AuthLogin {
    fn drop(&mut self) {
        self.cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

pub struct Client {
    focus: FocusHandle,
    cursor: cursor::Cursor,
    bindings: crate::config::keybindings::Bindings,
    library: Library,
    playback: Playback,
    gam: Gam,
    auth_login: Option<AuthLogin>,
    auth_error: Option<String>,
    credentials_setup: Option<credentials::CredentialsSetup>,
    overlay: Overlay,
    library_collapsed: bool,
    queue_collapsed: bool,
    seek_slider: Entity<SliderState>,
    volume_slider: Entity<SliderState>,
    seeking: bool,
    volume_timer: Option<gpui::Task<()>>,
    _slider_events: Vec<Subscription>,
    config: crate::config::ConfigStore,
    themes: crate::config::themes::Themes,
    settings: Option<settings::Settings>,
    soloist_installer: settings::SoloistInstaller,
    updater: update::Updater,
    config_save_task: Option<gpui::Task<()>>,
    _config_watch: Option<gpui::Task<()>>,
    window_origin: gpui::Point<gpui::Pixels>,
    _window_events: Vec<Subscription>,
    _links: gpui::Task<()>,
    library_region: Entity<layout::LibraryPanel>,
    player_region: Entity<playback::regions::Player>,
    queue_search: Option<playback::QueueSearch>,
    queue_region: Entity<playback::regions::QueuePanel>,
    os_media: std::cell::RefCell<Option<crate::integration::os_media::OsMediaControls>>,
    _os_media_events: Option<gpui::Task<()>>,
    effect: Option<Entity<effect::EffectHost>>,
}

impl Client {
    pub fn new(
        window: &mut Window,
        config: crate::config::ConfigStore,
        themes: crate::config::themes::Themes,
        links: async_channel::Receiver<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.on_app_quit(|client, _| {
            client.effect.take();
            client.os_media.borrow_mut().take();
            client._os_media_events.take();
            client.auth_login.take();
            client.gam.connection.take();
            client.flush_config();
            client.playback.shutdown();
            async {}
        })
        .detach();
        cx.bind_keys([
            KeyBinding::new("tab", NextControl, Some("Rorotify")),
            KeyBinding::new("shift-tab", PreviousControl, Some("Rorotify")),
        ]);
        if let Ok(quit) = KeyBinding::load("secondary-q", Box::new(Quit), None, false, None, cx) {
            cx.bind_keys([quit]);
        }
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let seek_slider = cx.new(|_| SliderState::new().min(0.).max(100.).step(0.1));
        let volume_slider = cx.new(|_| SliderState::new().min(0.).max(100.).step(1.));
        let seek_events = cx.subscribe(&seek_slider, |client, _, event, cx| {
            match event {
                SliderEvent::Change(_) => client.seeking = true,
                SliderEvent::Release(value) => {
                    client.seeking = false;
                    let duration = client.playback.duration();
                    if duration > 0 && client.playback.can_control() {
                        client.playback.send(PlaybackCommand::Seek(
                            ((duration as f64 * value.start() as f64 / 100.) as u64)
                                .min(duration.saturating_sub(1)),
                        ));
                    }
                }
            }
            client.notify_playback(cx);
        });
        let volume_events = cx.subscribe(&volume_slider, |client, _, event, cx| {
            client.on_volume_slider(event, cx);
        });
        let bounds = cx.observe_window_bounds(window, |client, window, cx| {
            client.record_window_bounds(window, cx)
        });
        let activation = cx.observe_window_activation(window, |client, window, cx| {
            if window.is_window_active() && client.playback.authenticated() {
                client.library.refresh_on_activation();
                cx.notify();
            }
        });
        let appearance = cx.observe_window_appearance(window, |client, window, cx| {
            if client.config.value.appearance.theme == crate::config::Theme::System {
                crate::appearance::apply(&client.config.value, &client.themes, Some(window), cx);
                client.queue_region.update(cx, |_, cx| cx.notify());
                cx.notify();
            }
        });
        window.on_window_should_close(cx, {
            let client = cx.entity().downgrade();
            move |window, cx| {
                let _ = client.update(cx, |client, cx| {
                    client.record_window_bounds(window, cx);
                    client.flush_config();
                });
                true
            }
        });
        artwork::init(config.value.cache.artwork, cx);
        let library_collapsed = config.value.sidebars.library.collapsed;
        let queue_collapsed = config.value.sidebars.queue.collapsed;
        let owner = cx.entity().downgrade();
        let library_region = cx.new(|_| layout::LibraryPanel(owner.clone()));
        cx.observe_self(|client, cx| {
            client.library_region.update(cx, |_, cx| cx.notify());
            client.notify_playback(cx);
            client.notify_queue(cx);
        })
        .detach();
        let player_region = cx.new(|_| playback::regions::Player {
            client: owner.clone(),
        });
        let queue_region = cx.new(|_| playback::regions::QueuePanel::new(owner));
        let links = cx.spawn(async move |client, cx| {
            while let Ok(link) = links.recv().await {
                if client
                    .update(cx, |client, cx| {
                        client.receive_gam_link(link, cx);
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        let credentials_setup = credentials::CredentialsSetup::from_startup(window, cx);
        let bindings = crate::config::keybindings::Bindings::load(
            config.keybindings_path().as_deref(),
            cx.platform_info().os,
        );
        let config_watch = config
            .path()
            .map(|path| Self::watch_settings(path, window, cx));
        let mut client = Self {
            focus,
            cursor: cursor::Cursor::new(cx),
            bindings,
            library: Library::new(window, &config.value.library, cx),
            playback: Playback::new(&config.value.playback, cx),
            gam: Gam::new(window, cx),
            auth_login: None,
            auth_error: None,
            credentials_setup,
            overlay: Overlay::None,
            library_collapsed,
            queue_collapsed,
            seek_slider,
            volume_slider,
            seeking: false,
            volume_timer: None,
            _slider_events: vec![seek_events, volume_events],
            config,
            themes,
            settings: None,
            soloist_installer: Default::default(),
            updater: update::Updater::new(),
            config_save_task: None,
            _config_watch: config_watch,
            window_origin: window.window_bounds().get_bounds().origin,
            _window_events: vec![bounds, appearance, activation],
            _links: links,
            library_region,
            player_region,
            queue_search: None,
            queue_region,
            os_media: std::cell::RefCell::new(None),
            _os_media_events: None,
            effect: None,
        };
        client.init_os_media(window, cx);
        client.sync_effect(cx);
        client.init_updater(cx);
        client
    }

    pub(in crate::app) fn start_spotify_login(&mut self, cx: &mut Context<Self>) {
        self.auth_login.take();
        self.auth_error = None;
        let login = match crate::integration::PkceLogin::start() {
            Ok(login) => login,
            Err(error) => {
                self.auth_error = Some(error.to_string());
                cx.notify();
                return;
            }
        };
        cx.open_url(&login.auth_url);
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let _ = tx.send_blocking(login.complete(worker_cancel));
        });
        let task = cx.spawn(async move |client, cx| {
            let Ok(result) = rx.recv().await else {
                return;
            };
            let _ = client.update(cx, |client, cx| {
                client.auth_login = None;
                match result {
                    Ok(()) => client.reconnect_spotify(cx),
                    Err(error) => {
                        client.auth_error = Some(error.to_string());
                        cx.notify();
                    }
                }
            });
        });
        self.auth_login = Some(AuthLogin {
            cancel,
            _task: task,
        });
        cx.notify();
    }

    pub(in crate::app) fn cancel_spotify_login(&mut self, cx: &mut Context<Self>) {
        self.auth_login.take();
        cx.notify();
    }

    pub(in crate::app) fn reconnect_spotify(&mut self, cx: &mut Context<Self>) {
        self.auth_error = None;
        self.cancel_library_collection(cx);
        self.playback = Playback::new(&self.config.value.playback, cx);
        self.queue_search = None;
        self.cursor.dismiss(None);
        self.library.reload_after_auth(cx);
        cx.notify();
    }
}
