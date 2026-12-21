pub(crate) mod keybindings;
mod store;
pub(crate) mod themes;
pub(crate) mod watch;

pub(crate) use store::ConfigStore;

use anyhow::{Result, ensure};
use rust_i18n::t;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Config {
    pub window: Window,
    pub appearance: Appearance,
    #[serde(alias = "colorscheme")]
    pub themes: ThemeSelection,
    pub effect: Effect,
    pub sidebars: Sidebars,
    pub library: Library,
    pub playback: Playback,
    pub cache: Cache,
    pub gam: Gam,
    pub updates: Updates,
}

impl Config {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (Window::MIN_ZOOM..=Window::MAX_ZOOM).contains(&self.window.zoom),
            "{}",
            t!(
                "config.error.range",
                label = t!("settings.window.zoom"),
                min = Window::MIN_ZOOM,
                max = Window::MAX_ZOOM
            )
        );
        bounded(
            self.window.width,
            1080.,
            16384.,
            &t!("config.error.window_width"),
        )?;
        bounded(
            self.window.height,
            600.,
            16384.,
            &t!("config.error.window_height"),
        )?;
        ensure!(
            self.window.x.is_some() == self.window.y.is_some(),
            "{}",
            t!("config.error.window_position_pair")
        );
        ensure!(
            self.window
                .x
                .into_iter()
                .chain(self.window.y)
                .all(f32::is_finite),
            "{}",
            t!("config.error.window_position_finite")
        );
        bounded(
            self.appearance.font_size,
            8.,
            24.,
            &t!("config.error.font_size"),
        )?;
        bounded(self.appearance.opacity, 0., 1., &t!("config.error.opacity"))?;
        bounded(
            self.sidebars.library.width,
            160.,
            480.,
            &t!("config.error.library_width"),
        )?;
        bounded(
            self.sidebars.queue.width,
            160.,
            480.,
            &t!("config.error.queue_width"),
        )?;
        ensure!(
            self.cache.artwork.memory_size_mb > 0 && self.cache.artwork.disk_size_mb > 0,
            "{}",
            t!("config.error.cache_min")
        );
        let endpoint = url::Url::parse(&self.gam.server_url)
            .map_err(|_| anyhow::anyhow!("{}", t!("config.error.gam_server_url")))?;
        ensure!(
            matches!(endpoint.scheme(), "ws" | "wss")
                && endpoint.host_str().is_some()
                && endpoint.username().is_empty()
                && endpoint.password().is_none(),
            "{}",
            t!("config.error.gam_server_url")
        );
        ensure!(
            self.gam.profile.username.len() <= 256,
            "{}",
            t!("config.error.gam_username_too_long")
        );
        if !self.gam.profile.avatar.is_empty() {
            rorotify_gam::state::Profile {
                id: "a".repeat(32),
                username: "validation".into(),
                avatar: Some(self.gam.profile.avatar.clone()),
            }
            .validate()?;
        }
        ensure!(
            self.playback.volume <= 100,
            "{}",
            t!(
                "config.error.range",
                label = t!("config.error.volume"),
                min = 0,
                max = 100
            )
        );
        bounded(
            self.playback.progress_bar_size,
            0.,
            1.,
            &t!("config.error.progress_width"),
        )?;
        crate::app::effect::validate_options(&self.effect.options)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ThemeSelection {
    pub light: String,
    pub dark: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Effect {
    #[serde(
        default,
        serialize_with = "serialize_optional_key",
        deserialize_with = "deserialize_optional_key"
    )]
    pub active: Option<String>,
    #[serde(flatten)]
    pub options: BTreeMap<String, toml::Value>,
}

impl Default for Effect {
    fn default() -> Self {
        Self {
            active: None,
            options: crate::app::effect::default_options(),
        }
    }
}

impl Effect {
    pub fn options_for(&self, key: &str) -> Option<&toml::Table> {
        self.options.get(key)?.as_table()
    }

    pub fn set_number(&mut self, effect_key: &str, setting_key: &str, value: f64) {
        let entry = self
            .options
            .entry(effect_key.to_owned())
            .or_insert_with(|| toml::Value::Table(toml::Table::new()));
        if !entry.is_table() {
            *entry = toml::Value::Table(toml::Table::new());
        }
        if let Some(table) = entry.as_table_mut() {
            table.insert(setting_key.to_owned(), toml::Value::Float(value));
        }
    }
}

fn serialize_optional_key<S>(
    value: &Option<String>,
    serializer: S,
) -> std::result::Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.serialize_str(value.as_deref().unwrap_or(""))
}

fn deserialize_optional_key<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(raw
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty()))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Gam {
    pub server_url: String,
    pub profile: GamProfile,
    pub permissions: rorotify_gam::state::Permissions,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct GamProfile {
    pub username: String,
    pub avatar: String,
}
impl Default for Gam {
    fn default() -> Self {
        Self {
            server_url: "wss://rorotify.akuk.in/v1/connect".into(),
            profile: GamProfile::default(),
            permissions: rorotify_gam::state::Permissions::default(),
        }
    }
}

fn bounded(value: f32, min: f32, max: f32, label: &str) -> Result<()> {
    ensure!(
        value.is_finite() && (min..=max).contains(&value),
        "{}",
        t!("config.error.range", label = label, min = min, max = max)
    );
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Window {
    pub zoom: f64,
    pub restore_bounds: bool,
    pub width: f32,
    pub height: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<f32>,
    pub maximized: bool,
}

impl Window {
    pub const MIN_ZOOM: f64 = 1.;
    pub const MAX_ZOOM: f64 = 2.;
    pub const ZOOM_STEP: f64 = 0.05;

    pub fn step_zoom(&mut self, increase: bool) -> bool {
        const PRECISION: f64 = 1_000_000.;
        let delta = if increase {
            Self::ZOOM_STEP
        } else {
            -Self::ZOOM_STEP
        };
        let next = (self.zoom + delta).clamp(Self::MIN_ZOOM, Self::MAX_ZOOM);
        let zoom = (next * PRECISION).round() / PRECISION;
        let changed = self.zoom != zoom;
        self.zoom = zoom;
        changed
    }
}

impl Default for Window {
    fn default() -> Self {
        Self {
            zoom: Self::MIN_ZOOM,
            restore_bounds: true,
            width: 1280.,
            height: 800.,
            x: None,
            y: None,
            maximized: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Appearance {
    pub locale: crate::i18n::Locale,
    pub theme: Theme,
    pub font_family: String,
    pub font_size: f32,
    pub opacity: f32,
    pub background_blur: bool,
    pub animations: bool,
}

impl Appearance {
    pub const DEFAULT_FONT_SIZE: f32 = 14.;
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            locale: crate::i18n::Locale::System,
            theme: Theme::Dark,
            font_family: String::new(),
            font_size: Self::DEFAULT_FONT_SIZE,
            opacity: 1.,
            background_blur: false,
            animations: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Theme {
    System,
    Light,
    #[default]
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Sidebars {
    #[serde(deserialize_with = "deserialize_library_sidebar")]
    pub library: Sidebar,
    #[serde(deserialize_with = "deserialize_queue_sidebar")]
    pub queue: Sidebar,
}

impl Default for Sidebars {
    fn default() -> Self {
        Self {
            library: Sidebar::with_width(228.),
            queue: Sidebar::with_width(280.),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Sidebar {
    pub collapsed: bool,
    pub width: f32,
}

impl Sidebar {
    fn with_width(width: f32) -> Self {
        Self {
            collapsed: false,
            width,
        }
    }
}

fn deserialize_sidebar<'de, D>(
    deserializer: D,
    default_width: f32,
) -> std::result::Result<Sidebar, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Partial {
        collapsed: Option<bool>,
        width: Option<f32>,
    }
    let partial = Partial::deserialize(deserializer)?;
    Ok(Sidebar {
        collapsed: partial.collapsed.unwrap_or(false),
        width: partial.width.unwrap_or(default_width),
    })
}

fn deserialize_library_sidebar<'de, D>(deserializer: D) -> std::result::Result<Sidebar, D::Error>
where
    D: serde::Deserializer<'de>,
{
    deserialize_sidebar(deserializer, 228.)
}

fn deserialize_queue_sidebar<'de, D>(deserializer: D) -> std::result::Result<Sidebar, D::Error>
where
    D: serde::Deserializer<'de>,
{
    deserialize_sidebar(deserializer, 280.)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Library {
    pub home_destination: HomeDestination,
    pub selected_tab: LibraryTab,
    pub view_mode: ViewMode,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum HomeDestination {
    Explore,
    #[default]
    Albums,
    Playlists,
    LikedSongs,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LibraryTab {
    #[default]
    Albums,
    #[serde(alias = "liked_songs")]
    Playlists,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ViewMode {
    #[default]
    Grid,
    Table,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AudioQuality {
    #[serde(rename = "default")]
    SpotifyDefault,
    Normal,
    High,
    VeryHigh,
    #[default]
    Lossless,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Playback {
    pub audio_quality: AudioQuality,
    pub volume: u8,
    pub progress_bar_size: f32,
    pub external_device_queue: bool,
}
impl Playback {
    pub const DEFAULT_VOLUME: u8 = 50;
}
impl Default for Playback {
    fn default() -> Self {
        Self {
            audio_quality: AudioQuality::default(),
            volume: Self::DEFAULT_VOLUME,
            progress_bar_size: 1.,
            external_device_queue: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Cache {
    pub artwork: Artwork,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Artwork {
    pub enabled: bool,
    pub memory_size_mb: u32,
    pub disk_size_mb: u32,
}

impl Default for Artwork {
    fn default() -> Self {
        Self {
            enabled: true,
            memory_size_mb: 128,
            disk_size_mb: 2048,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Updates {
    pub check_on_startup: bool,
}

impl Default for Updates {
    fn default() -> Self {
        Self {
            check_on_startup: true,
        }
    }
}
