use anyhow::{Context, Result, ensure};
use gpui_kit::component::{ThemeConfig, ThemeMode, try_parse_color};
use rust_i18n::t;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

const DEFAULTS: &str = include_str!("../../config/themes.example.toml");
pub(crate) const MAX_RADIUS: usize = 32;
pub(crate) const DEFAULT_RADIUS: usize = 6;
pub(crate) const DEFAULT_RADIUS_LG: usize = 8;
pub(crate) const DEFAULT_SHADOW: bool = true;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ThemeVariant {
    pub radius: Option<usize>,
    pub radius_lg: Option<usize>,
    pub shadow: Option<bool>,
    pub bg_color: Option<String>,
    pub fg_color: Option<String>,
    pub sidebar_color: Option<String>,
    pub sidebar_fg_color: Option<String>,
    pub popover_color: Option<String>,
    pub popover_fg_color: Option<String>,
    pub title_bar_color: Option<String>,
    pub status_bar_color: Option<String>,
    pub border_color: Option<String>,
    pub input_color: Option<String>,
    pub muted_color: Option<String>,
    pub muted_fg_color: Option<String>,
    pub primary_color: Option<String>,
    pub primary_fg_color: Option<String>,
    pub secondary_color: Option<String>,
    pub secondary_fg_color: Option<String>,
    pub accent_color: Option<String>,
    pub accent_fg_color: Option<String>,
    pub danger_color: Option<String>,
    pub danger_fg_color: Option<String>,
    pub ring_color: Option<String>,
    pub list_hover_color: Option<String>,
    pub list_active_color: Option<String>,
    pub selection_color: Option<String>,
    pub progress_bar_color: Option<String>,
    pub slider_bar_color: Option<String>,
    pub slider_thumb_color: Option<String>,
}

impl ThemeVariant {
    fn validate(&self, name: &str, mode: &str) -> Result<()> {
        for (field, value) in [("radius", self.radius), ("radius_lg", self.radius_lg)] {
            if let Some(radius) = value {
                ensure!(
                    radius <= MAX_RADIUS,
                    "{}",
                    t!(
                        "config.themes.invalid_radius",
                        theme = name,
                        mode = mode,
                        name = field,
                        max = MAX_RADIUS
                    )
                );
            }
        }
        let fields = [
            ("bg_color", &self.bg_color),
            ("fg_color", &self.fg_color),
            ("sidebar_color", &self.sidebar_color),
            ("sidebar_fg_color", &self.sidebar_fg_color),
            ("popover_color", &self.popover_color),
            ("popover_fg_color", &self.popover_fg_color),
            ("title_bar_color", &self.title_bar_color),
            ("status_bar_color", &self.status_bar_color),
            ("border_color", &self.border_color),
            ("input_color", &self.input_color),
            ("muted_color", &self.muted_color),
            ("muted_fg_color", &self.muted_fg_color),
            ("primary_color", &self.primary_color),
            ("primary_fg_color", &self.primary_fg_color),
            ("secondary_color", &self.secondary_color),
            ("secondary_fg_color", &self.secondary_fg_color),
            ("accent_color", &self.accent_color),
            ("accent_fg_color", &self.accent_fg_color),
            ("danger_color", &self.danger_color),
            ("danger_fg_color", &self.danger_fg_color),
            ("ring_color", &self.ring_color),
            ("list_hover_color", &self.list_hover_color),
            ("list_active_color", &self.list_active_color),
            ("selection_color", &self.selection_color),
            ("progress_bar_color", &self.progress_bar_color),
            ("slider_bar_color", &self.slider_bar_color),
            ("slider_thumb_color", &self.slider_thumb_color),
        ];
        for (field, value) in fields {
            if let Some(raw) = value {
                ensure!(
                    try_parse_color(raw).is_ok(),
                    "{}",
                    t!(
                        "config.themes.invalid_color",
                        theme = name,
                        mode = mode,
                        name = field
                    )
                );
            }
        }
        Ok(())
    }

    pub(crate) fn apply_to(&self, config: &mut ThemeConfig) {
        if let Some(radius) = self.radius {
            config.radius = Some(radius);
            if self.radius_lg.is_none() {
                config.radius_lg = Some(if radius == 0 {
                    0
                } else {
                    radius.saturating_add(2).min(MAX_RADIUS)
                });
            }
        }
        if let Some(radius_lg) = self.radius_lg {
            config.radius_lg = Some(radius_lg);
        }
        if let Some(shadow) = self.shadow {
            config.shadow = Some(shadow);
        }
        macro_rules! set_color {
            ($source:ident => $target:ident) => {
                if let Some(value) = &self.$source {
                    config.colors.$target = Some(value.clone().into());
                }
            };
        }
        set_color!(bg_color => background);
        set_color!(fg_color => foreground);
        set_color!(sidebar_color => sidebar);
        set_color!(sidebar_fg_color => sidebar_foreground);
        set_color!(popover_color => popover);
        set_color!(popover_fg_color => popover_foreground);
        set_color!(title_bar_color => title_bar);
        set_color!(status_bar_color => status_bar);
        set_color!(border_color => border);
        set_color!(input_color => input);
        set_color!(muted_color => muted);
        set_color!(muted_fg_color => muted_foreground);
        set_color!(primary_color => primary);
        set_color!(primary_fg_color => primary_foreground);
        set_color!(secondary_color => secondary);
        set_color!(secondary_fg_color => secondary_foreground);
        set_color!(accent_color => accent);
        set_color!(accent_fg_color => accent_foreground);
        set_color!(danger_color => danger);
        set_color!(danger_fg_color => danger_foreground);
        set_color!(ring_color => ring);
        set_color!(list_hover_color => list_hover);
        set_color!(list_active_color => list_active);
        set_color!(selection_color => selection);
        set_color!(progress_bar_color => progress_bar);
        set_color!(slider_bar_color => slider_bar);
        set_color!(slider_thumb_color => slider_thumb);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ThemeEntry {
    pub light: Option<ThemeVariant>,
    pub dark: Option<ThemeVariant>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Themes {
    pub(super) entries: BTreeMap<String, ThemeEntry>,
    pub error: Option<String>,
}

impl Themes {
    pub fn load(path: Option<&Path>) -> Self {
        match Self::read(path) {
            Ok(entries) => Self {
                entries,
                error: None,
            },
            Err(error) => Self {
                entries: BTreeMap::new(),
                error: Some(t!("config.themes.fallback_notice", error = error).into_owned()),
            },
        }
    }

    fn read(path: Option<&Path>) -> Result<BTreeMap<String, ThemeEntry>> {
        let Some(path) = path else {
            return Ok(BTreeMap::new());
        };
        let text = super::store::read_or_create(path, DEFAULTS)
            .with_context(|| t!("config.themes.read_failed"))?;
        Self::parse(&text)
    }

    pub(crate) fn parse(text: &str) -> Result<BTreeMap<String, ThemeEntry>> {
        let entries: BTreeMap<String, ThemeEntry> =
            toml::from_str(text.strip_prefix('\u{feff}').unwrap_or(text))
                .with_context(|| t!("config.themes.invalid_format"))?;
        for (name, entry) in &entries {
            ensure!(
                !name.trim().is_empty(),
                "{}",
                t!("config.themes.empty_name")
            );
            if let Some(variant) = &entry.light {
                variant.validate(name, "light")?;
            }
            if let Some(variant) = &entry.dark {
                variant.validate(name, "dark")?;
            }
        }
        Ok(entries)
    }

    pub fn names_for(&self, mode: ThemeMode) -> Vec<String> {
        self.entries
            .iter()
            .filter(|(_, entry)| match mode {
                ThemeMode::Light => entry.light.is_some(),
                ThemeMode::Dark => entry.dark.is_some(),
            })
            .map(|(name, _)| name.clone())
            .collect()
    }

    pub fn variant(&self, name: &str, mode: ThemeMode) -> Option<&ThemeVariant> {
        let entry = self.entries.get(name.trim())?;
        match mode {
            ThemeMode::Light => entry.light.as_ref(),
            ThemeMode::Dark => entry.dark.as_ref(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn parses_multiple_themes_with_colors_radius_and_shadow() {
        let text = r##"
[catppuccin.light]
radius = 4
shadow = false
bg_color = "#eff1f5"
fg_color = "#4c4f69"

[catppuccin.dark]
radius = 0
bg_color = "#1e1e2e"
fg_color = "#cdd6f4"
primary_color = "#89b4fa"

[nord.dark]
radius = 10
radius_lg = 16
shadow = true
bg_color = "#2e3440"
fg_color = "#eceff4"
"##;
        let themes = Themes {
            entries: Themes::parse(text).unwrap(),
            error: None,
        };
        assert_eq!(themes.names_for(ThemeMode::Light), vec!["catppuccin"]);
        assert_eq!(
            themes.names_for(ThemeMode::Dark),
            vec!["catppuccin", "nord"]
        );

        let mut sharp = ThemeConfig::default();
        themes
            .variant("catppuccin", ThemeMode::Dark)
            .unwrap()
            .apply_to(&mut sharp);
        assert_eq!(sharp.radius, Some(0));
        assert_eq!(sharp.radius_lg, Some(0));

        let mut flat = ThemeConfig::default();
        themes
            .variant("catppuccin", ThemeMode::Light)
            .unwrap()
            .apply_to(&mut flat);
        assert_eq!(flat.radius, Some(4));
        assert_eq!(flat.radius_lg, Some(6));
        assert_eq!(flat.shadow, Some(false));

        let mut custom = ThemeConfig::default();
        themes
            .variant("nord", ThemeMode::Dark)
            .unwrap()
            .apply_to(&mut custom);
        assert_eq!(custom.radius, Some(10));
        assert_eq!(custom.radius_lg, Some(16));
        assert_eq!(custom.shadow, Some(true));
        assert!(themes.variant("nord", ThemeMode::Light).is_none());
    }

    #[test]
    fn rejects_invalid_colors_radii_and_unknown_fields_and_preserves_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("themes.toml");
        let loaded = Themes::load(Some(&path));
        assert!(loaded.error.is_none());
        assert_eq!(fs::read_to_string(&path).unwrap(), DEFAULTS);
        assert_eq!(loaded.entries, Themes::parse(DEFAULTS).unwrap());

        for invalid in [
            "[broken",
            "[bad.dark]\nbg_color = \"not-a-color\"\n",
            "[bad.dark]\nradius = 99\n",
            "[bad.dark]\nradius_lg = 40\n",
            "[bad.dark]\nshadow = \"yes\"\n",
            "[bad.dark]\nunknown_key = \"#000000\"\n",
        ] {
            fs::write(&path, invalid).unwrap();
            let loaded = Themes::load(Some(&path));
            assert!(loaded.error.is_some());
            assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
        }
    }

    #[test]
    fn example_themes_file_is_valid() {
        let entries = Themes::parse(DEFAULTS).unwrap();
        for expected in [
            "catppuccin-latte",
            "catppuccin-frappe",
            "catppuccin-macchiato",
            "catppuccin-mocha",
            "tokyo-night",
            "tokyo-night-storm",
            "gruvbox",
            "nord",
            "rose-pine",
            "rose-pine-moon",
            "dracula",
            "one-dark",
            "solarized",
            "kanagawa",
            "kanagawa-dragon",
            "everforest",
            "github",
            "christmas",
        ] {
            assert!(
                entries.contains_key(expected),
                "missing bundled theme {expected}"
            );
        }
        assert!(entries["christmas"].light.is_some());
        assert!(entries["christmas"].dark.is_some());
        let mut config = ThemeConfig::default();
        entries["catppuccin-mocha"]
            .dark
            .as_ref()
            .unwrap()
            .apply_to(&mut config);
        assert_eq!(config.radius, Some(6));
        assert_eq!(config.radius_lg, Some(8));
        assert_eq!(config.shadow, Some(true));
        assert_eq!(config.colors.background.as_deref(), Some("#1e1e2e"));
        assert_eq!(config.colors.foreground.as_deref(), Some("#cdd6f4"));
        assert_eq!(config.colors.primary.as_deref(), Some("#89b4fa"));
    }
}
