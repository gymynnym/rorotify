use anyhow::{Context, Result, ensure};
use gpui_kit::component::{ThemeConfig, ThemeMode, try_parse_color};
use rust_i18n::t;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use toml_edit::DocumentMut;

const DEFAULTS: &str = include_str!("../../config/themes.example.toml");
const BUNDLED_THEME_ADDITIONS: &[&str] = &["christmas"];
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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct ThemeSyncState {
    synced: BTreeSet<String>,
}

impl Themes {
    pub fn default_state_path() -> Option<PathBuf> {
        dirs::home_dir().map(|home| {
            home.join(".local")
                .join("state")
                .join("rorotify")
                .join("themes.toml")
        })
    }

    pub fn load(path: Option<&Path>, state_path: Option<&Path>) -> Self {
        match Self::read(path, state_path) {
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

    fn read(
        path: Option<&Path>,
        state_path: Option<&Path>,
    ) -> Result<BTreeMap<String, ThemeEntry>> {
        let Some(path) = path else {
            return Ok(BTreeMap::new());
        };
        let text = super::store::read_or_create(path, DEFAULTS)
            .with_context(|| t!("config.themes.read_failed"))?;
        let entries = Self::parse(&text)?;
        match state_path {
            Some(state_path) => Ok(sync_bundled_themes(
                path,
                state_path,
                &text,
                entries,
                BUNDLED_THEME_ADDITIONS,
            )),
            None => Ok(entries),
        }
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

fn sync_bundled_themes(
    path: &Path,
    state_path: &Path,
    original: &str,
    entries: BTreeMap<String, ThemeEntry>,
    additions: &[&str],
) -> BTreeMap<String, ThemeEntry> {
    let mut state = load_sync_state(state_path);
    let pending: Vec<&str> = additions
        .iter()
        .copied()
        .filter(|name| !state.synced.contains(*name))
        .collect();
    if pending.is_empty() {
        return entries;
    }

    let missing: Vec<&str> = pending
        .iter()
        .copied()
        .filter(|name| !entries.contains_key(*name))
        .collect();
    if missing.is_empty() {
        state.synced.extend(pending.into_iter().map(str::to_owned));
        let _ = save_sync_state(state_path, &state);
        return entries;
    }

    let Ok(updated_entries) = append_bundled_themes(path, original, &missing) else {
        return entries;
    };
    state.synced.extend(pending.into_iter().map(str::to_owned));
    let _ = save_sync_state(state_path, &state);
    updated_entries
}

fn load_sync_state(path: &Path) -> ThemeSyncState {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| toml::from_str(text.strip_prefix('\u{feff}').unwrap_or(&text)).ok())
        .unwrap_or_default()
}

fn save_sync_state(path: &Path, state: &ThemeSyncState) -> Result<()> {
    let encoded = toml::to_string_pretty(state)?;
    super::store::write_temporary(path, encoded.as_bytes())?
        .persist(path)
        .with_context(|| t!("config.error.save_failed"))?;
    Ok(())
}

fn append_bundled_themes(
    path: &Path,
    original: &str,
    names: &[&str],
) -> Result<BTreeMap<String, ThemeEntry>> {
    let blocks = extract_bundled_theme_blocks(names)?;
    let updated = append_blocks(original, &blocks);
    let entries = Themes::parse(&updated)?;
    let temporary = super::store::write_temporary(path, updated.as_bytes())?;
    ensure!(
        fs::read_to_string(path).with_context(|| t!("config.themes.read_failed"))? == original,
        "{}",
        t!("config.error.save_conflict")
    );
    temporary
        .persist(path)
        .with_context(|| t!("config.error.save_failed"))?;
    Ok(entries)
}

fn extract_bundled_theme_blocks(names: &[&str]) -> Result<Vec<String>> {
    let defaults_doc: DocumentMut = DEFAULTS
        .strip_prefix('\u{feff}')
        .unwrap_or(DEFAULTS)
        .parse()?;
    let mut blocks = Vec::with_capacity(names.len());
    for name in names {
        let item = defaults_doc
            .get(name)
            .with_context(|| format!("missing bundled theme {name}"))?;
        let mut snippet = DocumentMut::new();
        snippet.insert(name, item.clone());
        let block = snippet.to_string();
        let trimmed = block.trim();
        ensure!(!trimmed.is_empty(), "empty bundled theme {name}");
        blocks.push(trimmed.to_owned());
    }
    Ok(blocks)
}

fn append_blocks(original: &str, blocks: &[String]) -> String {
    let newline = if original.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let joined = blocks.join("\n\n").replace('\n', newline);
    let content = original.strip_prefix('\u{feff}').unwrap_or(original);
    if content.trim().is_empty() {
        return format!("{original}{joined}{newline}");
    }
    let separator = if original.ends_with("\r\n\r\n") || original.ends_with("\n\n") {
        ""
    } else if original.ends_with('\n') {
        newline
    } else if newline == "\r\n" {
        "\r\n\r\n"
    } else {
        "\n\n"
    };
    format!("{original}{separator}{joined}{newline}")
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
        let state_path = dir.path().join("state").join("themes.toml");
        let loaded = Themes::load(Some(&path), Some(&state_path));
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
            let loaded = Themes::load(Some(&path), Some(&state_path));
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

        let blocks = extract_bundled_theme_blocks(BUNDLED_THEME_ADDITIONS).unwrap();
        assert_eq!(blocks.len(), BUNDLED_THEME_ADDITIONS.len());
        assert!(blocks[0].starts_with("[christmas.light]\n"));
        assert!(!blocks[0].contains("[christmas]\n"));
        let extracted = Themes::parse(&blocks.join("\n\n")).unwrap();
        for name in BUNDLED_THEME_ADDITIONS {
            assert_eq!(extracted.get(*name), entries.get(*name));
        }
    }

    #[test]
    fn syncs_new_bundled_themes_once_preserving_comments_and_user_deletions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("themes.toml");
        let state_path = dir.path().join("state").join("themes.toml");
        let existing =
            "# My custom themes\n[custom.dark]\nradius = 4 # sharp\nbg_color = \"#121212\"\n";
        fs::write(&path, existing).unwrap();

        let loaded = Themes::load(Some(&path), Some(&state_path));
        assert!(loaded.error.is_none());
        assert!(loaded.entries.contains_key("custom"));
        assert!(loaded.entries.contains_key("christmas"));
        assert!(!loaded.entries.contains_key("nord"));
        assert_eq!(
            loaded.entries["christmas"],
            Themes::parse(DEFAULTS).unwrap()["christmas"]
        );

        let updated = fs::read_to_string(&path).unwrap();
        assert!(updated.starts_with(existing));
        assert!(updated.contains("\n\n[christmas.light]\n"));
        assert!(updated.contains("\n\n[christmas.dark]\n"));
        assert!(load_sync_state(&state_path).synced.contains("christmas"));

        fs::write(&path, existing).unwrap();
        let reloaded = Themes::load(Some(&path), Some(&state_path));
        assert!(reloaded.error.is_none());
        assert!(!reloaded.entries.contains_key("christmas"));
        assert_eq!(fs::read_to_string(&path).unwrap(), existing);
    }

    #[test]
    fn preserves_existing_user_defined_theme_with_same_name() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("themes.toml");
        let state_path = dir.path().join("state").join("themes.toml");
        let custom_christmas = "[christmas.dark]\nbg_color = \"#111111\"\n";
        fs::write(&path, custom_christmas).unwrap();

        let loaded = Themes::load(Some(&path), Some(&state_path));
        assert!(loaded.error.is_none());
        assert_eq!(fs::read_to_string(&path).unwrap(), custom_christmas);
        assert!(loaded.variant("christmas", ThemeMode::Light).is_none());
        assert_eq!(
            loaded
                .variant("christmas", ThemeMode::Dark)
                .unwrap()
                .bg_color
                .as_deref(),
            Some("#111111")
        );
        assert!(load_sync_state(&state_path).synced.contains("christmas"));
    }

    #[test]
    fn defers_bundled_theme_sync_until_invalid_file_is_fixed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("themes.toml");
        let state_path = dir.path().join("state").join("themes.toml");
        fs::write(&path, "[broken").unwrap();

        let invalid = Themes::load(Some(&path), Some(&state_path));
        assert!(invalid.error.is_some());
        assert_eq!(fs::read_to_string(&path).unwrap(), "[broken");
        assert!(!state_path.exists());

        let fixed = "[custom.dark]\nbg_color = \"#121212\"\n";
        fs::write(&path, fixed).unwrap();
        let loaded = Themes::load(Some(&path), Some(&state_path));
        assert!(loaded.error.is_none());
        assert!(loaded.entries.contains_key("christmas"));
        assert!(load_sync_state(&state_path).synced.contains("christmas"));
    }

    #[test]
    fn handles_empty_crlf_and_incremental_future_additions() {
        let dir = tempfile::tempdir().unwrap();
        let empty_path = dir.path().join("empty.toml");
        let empty_state = dir.path().join("empty-state.toml");
        fs::write(&empty_path, "").unwrap();
        let loaded = Themes::load(Some(&empty_path), Some(&empty_state));
        assert!(loaded.error.is_none());
        assert!(
            fs::read_to_string(&empty_path)
                .unwrap()
                .starts_with("[christmas.light]\n")
        );

        let crlf_path = dir.path().join("crlf.toml");
        let crlf_state = dir.path().join("crlf-state.toml");
        let crlf_existing = "[custom.dark]\r\nbg_color = \"#121212\"";
        fs::write(&crlf_path, crlf_existing).unwrap();
        let loaded = Themes::load(Some(&crlf_path), Some(&crlf_state));
        assert!(loaded.error.is_none());
        let crlf_updated = fs::read_to_string(&crlf_path).unwrap();
        assert!(
            crlf_updated.starts_with(
                "[custom.dark]\r\nbg_color = \"#121212\"\r\n\r\n[christmas.light]\r\n"
            )
        );
        assert!(Themes::parse(&crlf_updated).is_ok());

        fs::write(&crlf_path, "[custom.dark]\nbg_color = \"#121212\"\n").unwrap();
        let current = fs::read_to_string(&crlf_path).unwrap();
        let parsed = Themes::parse(&current).unwrap();
        let next = sync_bundled_themes(
            &crlf_path,
            &crlf_state,
            &current,
            parsed,
            &["christmas", "nord"],
        );
        assert!(next.contains_key("custom"));
        assert!(next.contains_key("nord"));
        assert!(!next.contains_key("christmas"));
        let state = load_sync_state(&crlf_state);
        assert!(state.synced.contains("christmas"));
        assert!(state.synced.contains("nord"));
    }
}
