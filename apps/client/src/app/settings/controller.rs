use anyhow::{Context as _, Result};
use gpui::{App, AppContext, Context, Entity, Subscription, Window};
use gpui_kit::component::{combobox::ComboboxEvent, input::InputState, slider::SliderState};
use rust_i18n::t;
use std::{collections::BTreeMap, time::Duration};

use crate::{
    app::{Client, Overlay},
    config::{Config, Window as WindowConfig},
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::app) enum SettingsTab {
    #[default]
    Appearance,
    Window,
    Playback,
    Performance,
    Gam,
    Updates,
}

impl SettingsTab {
    pub const ALL: [Self; 6] = [
        Self::Appearance,
        Self::Window,
        Self::Playback,
        Self::Performance,
        Self::Gam,
        Self::Updates,
    ];

    pub fn index(self) -> usize {
        match self {
            Self::Appearance => 0,
            Self::Window => 1,
            Self::Playback => 2,
            Self::Performance => 3,
            Self::Gam => 4,
            Self::Updates => 5,
        }
    }

    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::Appearance)
    }

    pub fn label(self) -> String {
        match self {
            Self::Appearance => t!("settings.tabs.appearance"),
            Self::Window => t!("settings.tabs.window"),
            Self::Playback => t!("settings.tabs.playback"),
            Self::Performance => t!("settings.tabs.performance"),
            Self::Gam => t!("settings.tabs.gam"),
            Self::Updates => t!("settings.tabs.updates"),
        }
        .into_owned()
    }
}

pub(in crate::app) struct Settings {
    pub tab: SettingsTab,
    original: Config,
    pub draft: Config,
    pub focus: gpui::FocusHandle,
    pub font_family: Entity<InputState>,
    pub window_zoom: Entity<SliderState>,
    pub window_width: Entity<InputState>,
    pub window_height: Entity<InputState>,
    pub window_x: Entity<InputState>,
    pub window_y: Entity<InputState>,
    pub memory_size: Entity<InputState>,
    pub disk_size: Entity<InputState>,
    pub gam_server: Entity<InputState>,
    pub gam_username: Entity<InputState>,
    pub gam_permissions: Entity<crate::app::gam::permissions::PermissionsCombobox>,
    pub default_username: String,
    pub spotify_avatar_url: Option<String>,
    pub font_size: Entity<SliderState>,
    pub opacity: Entity<SliderState>,
    pub library_width: Entity<SliderState>,
    pub queue_width: Entity<SliderState>,
    pub progress_width: Entity<SliderState>,
    pub effect_sliders: BTreeMap<(&'static str, &'static str), Entity<SliderState>>,
    pub error: Option<String>,
    _observations: Vec<Subscription>,
}

fn parse_optional_coord(raw: &str, label: &str) -> Result<Option<f32>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    trimmed
        .parse::<f32>()
        .map(Some)
        .with_context(|| t!("settings.error.invalid_number", label = label).into_owned())
}

impl Settings {
    fn new(
        config: Config,
        default_username: String,
        spotify_avatar_url: Option<String>,
        window: &mut Window,
        cx: &mut Context<Client>,
    ) -> Self {
        let font_family = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(config.appearance.font_family.clone())
                .placeholder(t!("settings.display.font_auto").into_owned())
        });
        let memory_size = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(config.cache.artwork.memory_size_mb.to_string())
        });
        let disk_size = cx.new(|cx| {
            InputState::new(window, cx).default_value(config.cache.artwork.disk_size_mb.to_string())
        });
        let gam_server =
            cx.new(|cx| InputState::new(window, cx).default_value(config.gam.server_url.clone()));
        let username_placeholder = if default_username.trim().is_empty() {
            t!("settings.gam.username_placeholder").into_owned()
        } else {
            default_username.clone()
        };
        let gam_username = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(config.gam.profile.username.clone())
                .placeholder(username_placeholder)
        });
        let gam_permissions =
            crate::app::gam::permissions::create_combobox(config.gam.permissions, window, cx);
        let window_zoom = cx.new(|_| {
            SliderState::new()
                .min((WindowConfig::MIN_ZOOM * 100.) as f32)
                .max((WindowConfig::MAX_ZOOM * 100.) as f32)
                .step((WindowConfig::ZOOM_STEP * 100.) as f32)
                .default_value((config.window.zoom * 100.) as f32)
        });
        let window_width =
            cx.new(|cx| InputState::new(window, cx).default_value(config.window.width.to_string()));
        let window_height = cx
            .new(|cx| InputState::new(window, cx).default_value(config.window.height.to_string()));
        let window_x = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(config.window.x.map(|v| v.to_string()).unwrap_or_default())
                .placeholder(t!("common.auto").into_owned())
        });
        let window_y = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(config.window.y.map(|v| v.to_string()).unwrap_or_default())
                .placeholder(t!("common.auto").into_owned())
        });
        let font_size = cx.new(|_| {
            SliderState::new()
                .min(8.)
                .max(24.)
                .step(1.)
                .default_value(config.appearance.font_size)
        });
        let opacity = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(1.)
                .step(0.01)
                .default_value(config.appearance.opacity)
        });
        let library_width = cx.new(|_| {
            SliderState::new()
                .min(160.)
                .max(480.)
                .step(1.)
                .default_value(config.sidebars.library.width)
        });
        let queue_width = cx.new(|_| {
            SliderState::new()
                .min(160.)
                .max(480.)
                .step(1.)
                .default_value(config.sidebars.queue.width)
        });
        let progress_width = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(1.)
                .step(0.01)
                .default_value(config.playback.progress_bar_size)
        });
        let mut effect_sliders = BTreeMap::new();
        for descriptor in crate::app::effect::catalog() {
            let table = config.effect.options_for(descriptor.key);
            for spec in descriptor.settings {
                let initial = spec.read_f32(table);
                let slider = cx.new(|_| {
                    SliderState::new()
                        .min(spec.min)
                        .max(spec.max)
                        .step(spec.step)
                        .default_value(initial)
                });
                effect_sliders.insert((descriptor.key, spec.key), slider);
            }
        }
        let mut observations: Vec<Subscription> = [
            &window_zoom,
            &font_size,
            &opacity,
            &library_width,
            &queue_width,
            &progress_width,
        ]
        .into_iter()
        .chain(effect_sliders.values())
        .map(|slider| cx.observe(slider, |_, _, cx| cx.notify()))
        .collect();
        observations.push(cx.observe(&gam_username, |_, _, cx| cx.notify()));
        observations.push(cx.subscribe(
            &gam_permissions,
            |client, _, event: &ComboboxEvent<_>, cx| {
                if let ComboboxEvent::Change(keys) = event
                    && let Some(settings) = &mut client.settings
                {
                    settings.draft.gam.permissions = crate::app::gam::permissions::from_keys(keys);
                    cx.notify();
                }
            },
        ));
        Self {
            tab: SettingsTab::Appearance,
            original: config.clone(),
            draft: config,
            focus: cx.focus_handle(),
            font_family,
            window_zoom,
            window_width,
            window_height,
            window_x,
            window_y,
            memory_size,
            disk_size,
            gam_server,
            gam_username,
            gam_permissions,
            default_username,
            spotify_avatar_url,
            font_size,
            opacity,
            library_width,
            queue_width,
            progress_width,
            effect_sliders,
            error: None,
            _observations: observations,
        }
    }

    fn value(&self, cx: &App) -> Result<Config> {
        let mut value = self.draft.clone();
        value.cache.artwork.memory_size_mb = self
            .memory_size
            .read(cx)
            .value()
            .trim()
            .parse()
            .with_context(|| t!("settings.error.invalid_memory").into_owned())?;
        value.cache.artwork.disk_size_mb = self
            .disk_size
            .read(cx)
            .value()
            .trim()
            .parse()
            .with_context(|| t!("settings.error.invalid_disk").into_owned())?;
        value.gam.server_url = self.gam_server.read(cx).value().trim().to_owned();
        value.gam.profile.username = self.gam_username.read(cx).value().trim().to_owned();
        value.gam.profile.avatar = value.gam.profile.avatar.trim().to_owned();
        value.gam.permissions = crate::app::gam::permissions::from_keys(
            &self.gam_permissions.read(cx).selected_values(),
        );
        value.appearance.font_family = self.font_family.read(cx).value().trim().to_owned();
        let percent = self.window_zoom.read(cx).value().start();
        if percent != (value.window.zoom * 100.) as f32 {
            value.window.zoom = f64::from(percent) / 100.;
        }
        value.window.width = self
            .window_width
            .read(cx)
            .value()
            .trim()
            .parse()
            .with_context(|| t!("settings.error.invalid_width").into_owned())?;
        value.window.height = self
            .window_height
            .read(cx)
            .value()
            .trim()
            .parse()
            .with_context(|| t!("settings.error.invalid_height").into_owned())?;
        value.window.x = parse_optional_coord(
            self.window_x.read(cx).value().as_ref(),
            &t!("settings.window.x_aria"),
        )?;
        value.window.y = parse_optional_coord(
            self.window_y.read(cx).value().as_ref(),
            &t!("settings.window.y_aria"),
        )?;
        value.appearance.font_size = self.font_size.read(cx).value().start();
        value.appearance.opacity = self.opacity.read(cx).value().start();
        value.sidebars.library.width = self.library_width.read(cx).value().start();
        value.sidebars.queue.width = self.queue_width.read(cx).value().start();
        value.playback.progress_bar_size = self.progress_width.read(cx).value().start();
        for descriptor in crate::app::effect::catalog() {
            let original_table = self.original.effect.options_for(descriptor.key);
            for spec in descriptor.settings {
                let Some(slider) = self.effect_sliders.get(&(descriptor.key, spec.key)) else {
                    continue;
                };
                let quantized = spec.quantize(slider.read(cx).value().start());
                let initial = spec.quantize(spec.read_f32(original_table));
                let existed = original_table.is_some_and(|table| table.contains_key(spec.key));
                if quantized != initial || existed {
                    value.effect.set_number(descriptor.key, spec.key, quantized);
                }
            }
        }
        value.validate()?;
        Ok(value)
    }
}

impl Client {
    pub(in crate::app) fn open_gam_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings(window, cx);
        self.overlay = Overlay::GamProfile;
    }

    pub(in crate::app) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_preferences(cx);
        self.populate_settings(window, cx);
        self.overlay = Overlay::Settings;
        cx.notify();
    }

    pub(super) fn refresh_clean_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.overlay, Overlay::Settings | Overlay::GamProfile)
            && let Some(settings) = &self.settings
            && settings
                .value(cx)
                .is_ok_and(|value| value == settings.original)
        {
            let tab = settings.tab;
            self.populate_settings(window, cx);
            if let Some(settings) = &mut self.settings {
                settings.tab = tab;
            }
        }
    }

    fn populate_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let default_username = self.playback.user_name();
        let spotify_avatar_url = self
            .playback
            .user_avatar()
            .filter(|url| !url.trim().is_empty())
            .map(str::to_owned)
            .or_else(|| {
                let configured = self.config.value.gam.profile.avatar.trim();
                (!configured.is_empty()).then(|| configured.to_owned())
            });
        if let Some(url) = spotify_avatar_url.clone() {
            self.ensure_avatar(url, cx);
        }
        self.settings = Some(Settings::new(
            self.config.value.clone(),
            default_username,
            spotify_avatar_url,
            window,
            cx,
        ));
    }

    pub(in crate::app) fn apply_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = (|| -> Result<()> {
            let settings = self
                .settings
                .as_ref()
                .with_context(|| t!("settings.error.reopen").into_owned())?;
            let value = self
                .config
                .merge_draft(&settings.original, &settings.value(cx)?)?;
            let previous = std::mem::replace(&mut self.config.value, value);
            if let Err(error) = self.config.save() {
                self.config.value = previous;
                return Err(error);
            }
            self.config_save_task.take();
            self.apply_config_changes(&previous, false, window, cx);
            self.overlay = Overlay::None;
            self.settings = None;
            self.focus.focus(window, cx);
            Ok(())
        })();
        if let Err(error) = result
            && let Some(settings) = &mut self.settings
        {
            settings.error = Some(error.to_string());
        }
        cx.notify();
    }

    pub(in crate::app) fn sync_preferences(&mut self, cx: &mut Context<Self>) {
        let config = &mut self.config.value;
        let library = self.library.preferences(&config.library);
        if config.sidebars.library.collapsed == self.library_collapsed
            && config.sidebars.queue.collapsed == self.queue_collapsed
            && config.library == library
        {
            return;
        }
        config.sidebars.library.collapsed = self.library_collapsed;
        config.sidebars.queue.collapsed = self.queue_collapsed;
        config.library = library;
        self.schedule_config_save(cx);
    }

    pub(in crate::app) fn sync_playback_volume(&mut self, volume: u8, cx: &mut Context<Self>) {
        let volume = volume.min(100);
        if self.config.value.playback.volume == volume {
            return;
        }
        self.config.value.playback.volume = volume;
        self.schedule_config_save(cx);
    }

    pub(in crate::app) fn step_zoom(
        &mut self,
        increase: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.config.value.window.step_zoom(increase) {
            return;
        }
        if let Some(settings) = &mut self.settings {
            let zoom = self.config.value.window.zoom;
            settings.original.window.zoom = zoom;
            settings.draft.window.zoom = zoom;
            settings.window_zoom.update(cx, |slider, cx| {
                slider.set_value((zoom * 100.) as f32, window, cx)
            });
        }
        self.refresh_appearance(window, cx);
        self.schedule_config_save(cx);
        cx.notify();
    }

    pub(in crate::app) fn record_window_bounds(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.config.value.window.restore_bounds {
            return;
        }
        let state = window.window_bounds();
        let bounds = state.get_bounds();
        let preferences = &mut self.config.value.window;
        let previous = preferences.clone();
        let dimensions = if window.is_fullscreen() || window.is_maximized() {
            bounds.size
        } else {
            window.viewport_size()
        };
        preferences.width = f32::from(dimensions.width).max(1080.);
        preferences.height = f32::from(dimensions.height).max(600.);
        if self.window_origin != bounds.origin {
            self.window_origin = bounds.origin;
            preferences.x = Some(bounds.origin.x.into());
            preferences.y = Some(bounds.origin.y.into());
        }
        preferences.maximized = window.is_maximized();
        if *preferences != previous {
            self.schedule_config_save(cx);
        }
    }

    pub(in crate::app) fn schedule_config_save(&mut self, cx: &mut Context<Self>) {
        if self.config.is_blocked() {
            return;
        }
        self.config_save_task = Some(cx.spawn(async move |client, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;
            let _ = client.update(cx, |client, cx| {
                let previous_error = client.config.error.clone();
                client.flush_config();
                if previous_error != client.config.error {
                    cx.notify();
                }
            });
        }));
    }

    pub(in crate::app) fn flush_config(&mut self) {
        if !self.config.is_blocked()
            && let Err(error) = self.config.save()
        {
            self.config.error = Some(error.to_string());
        }
    }
}
