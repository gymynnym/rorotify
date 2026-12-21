use super::Config;
use anyhow::{Context, Result, ensure};
use rust_i18n::t;
use serde::Serialize;
use std::{
    collections::BTreeSet,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
use toml_edit::{DocumentMut, Item, TableLike, ser::ValueSerializer};

const DEFAULTS: &str = include_str!("../../config/config.example.toml");

pub(crate) struct ConfigStore {
    pub value: Config,
    pub error: Option<String>,
    path: Option<PathBuf>,
    last_saved: Config,
    pub(crate) save_version: u64,
    blocked: bool,
}

impl ConfigStore {
    pub fn load() -> Self {
        let path = std::env::var_os("ROROTIFY_CONFIG")
            .map(PathBuf::from)
            .or_else(|| {
                dirs::home_dir()
                    .map(|home| home.join(".config").join("rorotify").join("config.toml"))
            });
        match path {
            Some(path) => Self::from_path(path),
            None => Self {
                value: Config::default(),
                error: Some(t!("config.error.path_unknown").into_owned()),
                path: None,
                last_saved: Config::default(),
                save_version: 0,
                blocked: true,
            },
        }
    }

    pub fn from_path(path: PathBuf) -> Self {
        let mut store = Self {
            value: Config::default(),
            error: None,
            path: Some(path.clone()),
            last_saved: Config::default(),
            save_version: 0,
            blocked: false,
        };
        match read(&path) {
            Ok(value) => {
                store.last_saved = value.clone();
                store.value = value;
            }
            Err(error) => {
                store.error = Some(error.to_string());
                store.blocked = true;
            }
        }
        store
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn keybindings_path(&self) -> Option<PathBuf> {
        self.path
            .as_ref()
            .map(|path| path.with_file_name("keybindings.toml"))
    }

    pub fn themes_path(&self) -> Option<PathBuf> {
        self.path
            .as_ref()
            .map(|path| path.with_file_name("themes.toml"))
    }

    pub fn is_blocked(&self) -> bool {
        self.blocked
    }

    pub fn save(&mut self) -> Result<()> {
        ensure!(!self.blocked, "{}", t!("config.error.fix_config"));
        if self.value == self.last_saved {
            self.error = None;
            return Ok(());
        }
        self.value.validate()?;
        let path = self
            .path
            .as_ref()
            .with_context(|| t!("config.error.path_unknown"))?;
        let original = fs::read_to_string(path).with_context(|| t!("config.error.read_failed"))?;
        let mut document = parse_document(&original)?;
        let disk = parse_config(document.clone())?;
        merge_changes(
            document.as_table_mut(),
            &toml::Table::try_from(&self.last_saved)?,
            &toml::Table::try_from(&self.value)?,
            &toml::Table::try_from(&disk)?,
        )?;
        let updated = document.to_string();
        if updated != original {
            parse_config(document)?;
            let temporary = write_temporary(path, updated.as_bytes())?;
            ensure!(
                fs::read_to_string(path).with_context(|| t!("config.error.read_failed"))?
                    == original,
                "{}",
                t!("config.error.save_conflict")
            );
            temporary
                .persist(path)
                .with_context(|| t!("config.error.save_failed"))?;
        }
        self.last_saved.clone_from(&self.value);
        self.save_version = self.save_version.wrapping_add(1);
        self.error = None;
        Ok(())
    }

    pub(super) fn reload(&mut self, incoming: Result<Config>) -> Option<Config> {
        let incoming = match incoming {
            Ok(value) => value,
            Err(error) => {
                self.blocked = true;
                self.error = Some(error.to_string());
                return None;
            }
        };
        self.blocked = false;
        self.error = None;
        if self.last_saved == incoming {
            return None;
        }
        let next = if self.has_pending_changes() {
            merge_config(&self.value, &self.last_saved, &incoming, &self.last_saved)
                .unwrap_or_else(|_| incoming.clone())
        } else {
            incoming.clone()
        };
        self.last_saved = incoming;
        (self.value != next).then(|| std::mem::replace(&mut self.value, next))
    }

    pub fn merge_draft(&self, original: &Config, edited: &Config) -> Result<Config> {
        if original == &self.value {
            return Ok(edited.clone());
        }
        merge_config(&self.value, original, edited, &self.value)
    }

    pub fn has_pending_changes(&self) -> bool {
        self.value != self.last_saved
    }
}

fn merge_config(
    target: &Config,
    before: &Config,
    after: &Config,
    current: &Config,
) -> Result<Config> {
    let mut document = toml_edit::ser::to_document(target)?;
    merge_changes(
        document.as_table_mut(),
        &toml::Table::try_from(before)?,
        &toml::Table::try_from(after)?,
        &toml::Table::try_from(current)?,
    )?;
    parse_config(document)
}

pub(super) fn read_or_create(path: &Path, defaults: &str) -> Result<String> {
    match fs::read_to_string(path) {
        Ok(text) => return Ok(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    match write_temporary(path, defaults.as_bytes())?.persist_noclobber(path) {
        Ok(_) => Ok(defaults.to_owned()),
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
            Ok(fs::read_to_string(path)?)
        }
        Err(error) => Err(error.into()),
    }
}

fn read(path: &Path) -> Result<Config> {
    let text = read_or_create(path, DEFAULTS).with_context(|| t!("config.error.read_failed"))?;
    parse(&text)
}

pub(super) fn parse(text: &str) -> Result<Config> {
    parse_config(parse_document(text)?)
}

fn parse_document(text: &str) -> Result<DocumentMut> {
    text.strip_prefix('\u{feff}')
        .unwrap_or(text)
        .parse()
        .map_err(|_| anyhow::anyhow!("{}", t!("config.error.invalid_format")))
}

fn parse_config(document: DocumentMut) -> Result<Config> {
    let value: Config = toml_edit::de::from_document(document)
        .map_err(|_| anyhow::anyhow!("{}", t!("config.error.invalid_schema")))?;
    value.validate()?;
    Ok(value)
}

fn merge_changes(
    target: &mut dyn TableLike,
    before: &toml::Table,
    after: &toml::Table,
    disk: &toml::Table,
) -> Result<()> {
    let keys = before.keys().chain(after.keys()).collect::<BTreeSet<_>>();
    for key in keys {
        let (old, new, current) = (before.get(key), after.get(key), disk.get(key));
        if old == new || current == new {
            continue;
        }
        if let (
            Some(toml::Value::Table(old)),
            Some(toml::Value::Table(new)),
            Some(toml::Value::Table(current)),
        ) = (old, new, current)
        {
            if !target.contains_key(key) {
                target.insert(key, Item::Table(toml_edit::Table::new()));
            }
            let section = target
                .get_mut(key)
                .and_then(Item::as_table_like_mut)
                .with_context(|| t!("config.error.invalid_schema"))?;
            merge_changes(section, old, new, current)?;
            continue;
        }
        ensure!(old == current, "{}", t!("config.error.save_conflict"));
        let Some(value) = new else {
            target.remove(key);
            continue;
        };
        if let toml::Value::Table(new_table) = value {
            if !target.contains_key(key) {
                let mut table = toml_edit::Table::new();
                table.set_implicit(false);
                target.insert(key, Item::Table(table));
            }
            let section = target
                .get_mut(key)
                .and_then(Item::as_table_like_mut)
                .with_context(|| t!("config.error.invalid_schema"))?;
            let empty = toml::Table::new();
            merge_changes(section, &empty, new_table, &empty)?;
            continue;
        }
        let mut replacement = value.serialize(ValueSerializer::new())?;
        if let Some(existing) = target.get_mut(key).and_then(Item::as_value_mut) {
            *replacement.decor_mut() = existing.decor().clone();
            *existing = replacement;
        } else {
            target.insert(key, Item::Value(replacement));
        }
    }
    Ok(())
}

pub(super) fn write_temporary(path: &Path, bytes: &[u8]) -> Result<NamedTempFile> {
    let parent = path
        .parent()
        .with_context(|| t!("config.error.invalid_path"))?;
    fs::create_dir_all(parent).with_context(|| t!("config.error.create_dir_failed"))?;
    let mut file = NamedTempFile::new_in(parent).with_context(|| t!("config.error.save_failed"))?;
    file.write_all(bytes)
        .and_then(|_| file.as_file().sync_all())
        .with_context(|| t!("config.error.save_failed"))?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{HomeDestination, LibraryTab, ViewMode};

    struct Fixture(tempfile::TempDir);
    impl Fixture {
        fn new() -> Self {
            Self(tempfile::tempdir().unwrap())
        }
        fn path(&self) -> PathBuf {
            self.0.path().join("config.toml")
        }
    }

    #[test]
    fn startup_creates_only_missing_files_beside_the_selected_config() {
        use crate::config::{keybindings::Bindings, themes::Themes};

        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("custom");
        let state = root.path().join("state").join("themes.toml");
        let config = directory.join("settings.toml");
        let themes_file = directory.join("themes.toml");
        let keys = directory.join("keybindings.toml");
        let load = || {
            let store = ConfigStore::from_path(config.clone());
            let themes = Themes::load(store.themes_path().as_deref(), Some(&state));
            let bindings = Bindings::load(
                store.keybindings_path().as_deref(),
                gpui::OperatingSystem::Mac,
            );
            assert!(store.error.is_none());
            assert!(themes.error.is_none());
            assert!(bindings.error.is_none());
        };

        load();
        assert_eq!(fs::read_to_string(&config).unwrap(), DEFAULTS);
        let default_themes = fs::read_to_string(&themes_file).unwrap();
        let default_keys = fs::read_to_string(&keys).unwrap();
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 3);

        let custom_config = "# Preferences\n[appearance]\nfont_size = 17\n";
        let custom_keys = "[main]\nback = ['alt-h']\n";
        fs::write(&config, custom_config).unwrap();
        fs::write(&keys, custom_keys).unwrap();
        fs::remove_file(&themes_file).unwrap();
        load();
        assert_eq!(fs::read_to_string(&config).unwrap(), custom_config);
        assert_eq!(fs::read_to_string(&keys).unwrap(), custom_keys);
        assert_eq!(fs::read_to_string(&themes_file).unwrap(), default_themes);

        let custom_themes = "[custom.dark]\nradius = 4\nbg_color = '#121212'\n";
        fs::write(&themes_file, custom_themes).unwrap();
        fs::remove_file(&keys).unwrap();
        fs::remove_file(&config).unwrap();
        load();
        assert_eq!(fs::read_to_string(&themes_file).unwrap(), custom_themes);
        assert_eq!(fs::read_to_string(&keys).unwrap(), default_keys);
        assert_eq!(fs::read_to_string(&config).unwrap(), DEFAULTS);
    }

    #[test]
    fn window_zoom_accepts_only_finite_values_in_range() {
        assert_eq!(parse("[window]").unwrap().window.zoom, 1.);
        for zoom in ["1", "1.23", "2.0"] {
            assert!(parse(&format!("[window]\nzoom = {zoom}")).is_ok());
        }
        for zoom in ["0.99", "2.01", "nan", "inf"] {
            assert!(parse(&format!("[window]\nzoom = {zoom}")).is_err());
        }
    }

    #[test]
    fn zoom_steps_are_bounded_and_persist_without_changing_font_or_window_size() {
        let fixture = Fixture::new();
        let mut store = ConfigStore::from_path(fixture.path());
        assert!(!store.value.window.step_zoom(false));
        for step in 1..=20 {
            assert!(store.value.window.step_zoom(true));
            assert_eq!(store.value.window.zoom, f64::from(100 + 5 * step) / 100.);
        }
        assert!(!store.value.window.step_zoom(true));
        assert!(store.value.window.step_zoom(false));
        store.save().unwrap();
        let saved = ConfigStore::from_path(fixture.path()).value;
        assert_eq!(saved.window.zoom, 1.95);
        assert_eq!(saved.appearance, Config::default().appearance);
        assert_eq!(saved.window.width, Config::default().window.width);
        assert_eq!(saved.window.height, Config::default().window.height);
    }

    #[test]
    fn missing_and_partial_files_load_defaults() {
        let fixture = Fixture::new();
        let store = ConfigStore::from_path(fixture.path());
        assert_eq!(store.value, Config::default());
        assert_eq!(fs::read_to_string(fixture.path()).unwrap(), DEFAULTS);
        fs::write(fixture.path(), "[playback]\nprogress_bar_size = 0.5\n").unwrap();
        let store = ConfigStore::from_path(fixture.path());
        assert!(!store.is_blocked());
        assert_eq!(store.value.playback.progress_bar_size, 0.5);
        assert_eq!(store.value.appearance, Config::default().appearance);
    }

    #[test]
    fn home_destination_defaults_to_albums_and_persists_independently_of_the_sidebar() {
        let fixture = Fixture::new();
        fs::write(fixture.path(), "[library]\nselected_tab = 'playlists'\n").unwrap();
        let mut store = ConfigStore::from_path(fixture.path());
        assert_eq!(
            store.value.library.home_destination,
            HomeDestination::Albums
        );
        assert_eq!(store.value.library.selected_tab, LibraryTab::Playlists);
        for (destination, name) in [
            (HomeDestination::Explore, "explore"),
            (HomeDestination::Playlists, "playlists"),
            (HomeDestination::LikedSongs, "liked_songs"),
            (HomeDestination::Albums, "albums"),
        ] {
            let original = store.value.clone();
            let mut draft = original.clone();
            draft.library.home_destination = destination;
            store.value = store.merge_draft(&original, &draft).unwrap();
            store.save().unwrap();
            let saved: toml::Value =
                toml::from_str(&fs::read_to_string(fixture.path()).unwrap()).unwrap();
            assert_eq!(saved["library"]["home_destination"].as_str(), Some(name));
            store = ConfigStore::from_path(fixture.path());
            assert_eq!(store.value.library.home_destination, destination);
            assert_eq!(store.value.library.selected_tab, LibraryTab::Playlists);
        }
        fs::write(fixture.path(), "[library]\nselected_tab = 'liked_songs'\n").unwrap();
        let migrated = ConfigStore::from_path(fixture.path());
        assert!(!migrated.is_blocked());
        assert_eq!(migrated.value.library.selected_tab, LibraryTab::Playlists);
    }

    #[test]
    fn save_restores_preferences_without_removing_unknown_keys_or_comments() {
        let fixture = Fixture::new();
        fs::write(fixture.path(), "# User preferences\n[appearance]\nfont_size = 14 # Preferred size\ncustom_flag = true\n[extensions]\nname = 'custom'\n").unwrap();
        let mut store = ConfigStore::from_path(fixture.path());
        store.value.appearance.font_size = 18.;
        store.value.library.selected_tab = LibraryTab::Playlists;
        store.value.library.view_mode = ViewMode::Table;
        store.value.sidebars.library.collapsed = true;
        store.value.window.x = Some(-120.);
        store.value.window.y = Some(80.);
        store.save().unwrap();
        let saved = fs::read_to_string(fixture.path()).unwrap();
        assert!(saved.contains("# User preferences"));
        assert!(saved.contains("# Preferred size"));
        assert!(saved.contains("custom_flag = true"));
        assert!(saved.contains("name = 'custom'"));
        assert_eq!(ConfigStore::from_path(fixture.path()).value, store.value);
        store.value.window.maximized = true;
        store.save().unwrap();
        store.value.window.maximized = false;
        store.save().unwrap();
        assert!(
            !ConfigStore::from_path(fixture.path())
                .value
                .window
                .maximized
        );
        assert_eq!(fs::read_dir(&fixture.0).unwrap().count(), 1);
    }

    #[test]
    fn reload_preserves_unrelated_pending_changes_and_prioritizes_file_edits() {
        let fixture = Fixture::new();
        let mut store = ConfigStore::from_path(fixture.path());
        store.value.window.width = 1500.;
        store.value.window.height = 830.;
        fs::write(
            fixture.path(),
            "[window]\nwidth = 1400\n[appearance]\nfont_size = 20\n",
        )
        .unwrap();
        store.reload(read(&fixture.path()));
        assert_eq!(store.value.window.width, 1400.);
        assert_eq!(store.value.window.height, 830.);
        assert_eq!(store.value.appearance.font_size, 20.);
        assert!(store.has_pending_changes());
        store.save().unwrap();
        assert_eq!(read(&fixture.path()).unwrap(), store.value);
        assert!(!store.has_pending_changes());
    }

    #[test]
    fn settings_draft_cannot_undo_an_external_edit() {
        let fixture = Fixture::new();
        let mut store = ConfigStore::from_path(fixture.path());
        let original = store.value.clone();
        let mut draft = original.clone();
        draft.playback.progress_bar_size = 0.25;
        let mut external = original.clone();
        external.appearance.animations = false;
        external.window.x = Some(21.);
        external.window.y = Some(45.);
        store.reload(Ok(external.clone()));
        let merged = store.merge_draft(&original, &draft).unwrap();
        assert_eq!(merged.window, external.window);
        assert!(!merged.appearance.animations);
        assert_eq!(merged.playback.progress_bar_size, 0.25);
        external.playback.progress_bar_size = 0.5;
        store.reload(Ok(external));
        assert!(store.merge_draft(&original, &draft).is_err());
    }

    #[test]
    fn autosave_merges_only_local_edits_into_the_latest_file() {
        let fixture = Fixture::new();
        let mut store = ConfigStore::from_path(fixture.path());
        let external = "# Edited outside the app\n[appearance]\nfont_size = 19 # Keep this\ncustom = true\n[window]\nheight = 920\nx = 20\ny = 40\n";
        fs::write(fixture.path(), external).unwrap();
        store.save().unwrap();
        assert_eq!(fs::read_to_string(fixture.path()).unwrap(), external);

        store.value.window.width = 1400.;
        store.save().unwrap();
        store.value.appearance.animations = false;
        store.save().unwrap();
        let text = fs::read_to_string(fixture.path()).unwrap();
        assert!(text.contains("# Edited outside the app"));
        assert!(text.contains("font_size = 19 # Keep this"));
        assert!(text.contains("custom = true"));
        assert!(!text.contains("[playback]"));
        let saved = ConfigStore::from_path(fixture.path()).value;
        assert_eq!(saved.appearance.font_size, 19.);
        assert!(!saved.appearance.animations);
        assert_eq!(saved.window.width, 1400.);
        assert_eq!(saved.window.height, 920.);
        assert_eq!(saved.window.x, Some(20.));
        assert_eq!(saved.window.y, Some(40.));
    }

    #[test]
    fn conflicting_or_invalid_external_edits_never_get_overwritten() {
        let fixture = Fixture::new();
        let mut store = ConfigStore::from_path(fixture.path());
        store.value.appearance.font_size = 18.;
        store.value.window.width = 1300.;
        for text in [
            "[appearance]\nfont_size = 19\n",
            "[appearance]\nfont_size = 50\n",
            "[unfinished",
        ] {
            fs::write(fixture.path(), text).unwrap();
            assert!(store.save().is_err());
            assert_eq!(fs::read_to_string(fixture.path()).unwrap(), text);
        }
        fs::write(
            fixture.path(),
            "[appearance]\nfont_size = 18 # Same change\n",
        )
        .unwrap();
        store.save().unwrap();
        assert_eq!(ConfigStore::from_path(fixture.path()).value, store.value);
        assert!(
            fs::read_to_string(fixture.path())
                .unwrap()
                .contains("# Same change")
        );
    }

    #[test]
    fn invalid_files_are_preserved_and_invalid_edits_cannot_replace_valid_data() {
        let fixture = Fixture::new();
        for input in [
            "[broken",
            "[appearance]\nopacity = nan\n",
            "[playback]\nprogress_bar_size = 1.5\n",
            "[library]\nview_mode = 'unknown'\n",
        ] {
            fs::write(fixture.path(), input).unwrap();
            let mut store = ConfigStore::from_path(fixture.path());
            assert!(store.is_blocked());
            assert!(store.error.is_some());
            assert!(store.save().is_err());
            assert_eq!(fs::read_to_string(fixture.path()).unwrap(), input);
        }
        fs::remove_file(fixture.path()).unwrap();
        let mut store = ConfigStore::from_path(fixture.path());
        store.save().unwrap();
        let before = fs::read(fixture.path()).unwrap();
        store.value.playback.progress_bar_size = -0.1;
        assert!(store.save().is_err());
        assert_eq!(fs::read(fixture.path()).unwrap(), before);
    }

    #[test]
    fn animations_default_to_system_and_persist_explicit_opt_out() {
        let directory = Fixture::new();
        fs::write(directory.path(), "[appearance]\ntheme = \"dark\"\n").unwrap();
        let mut store = ConfigStore::from_path(directory.path());
        assert!(store.value.appearance.animations);
        for enabled in [false, true] {
            store.value.appearance.animations = enabled;
            store.save().unwrap();
            store = ConfigStore::from_path(directory.path());
            assert!(!store.is_blocked());
            assert_eq!(store.value.appearance.animations, enabled);
        }
    }

    #[test]
    fn approved_example_and_progress_width_boundaries_are_valid() {
        let mut config: Config = toml::from_str(DEFAULTS).unwrap();
        assert_eq!(config, Config::default());
        for value in [0., 0.5, 1.] {
            config.playback.progress_bar_size = value;
            config.validate().unwrap();
        }
        config.window.x = Some(100.);
        assert!(config.validate().is_err());
    }

    #[test]
    fn gam_profile_saves_before_joining() {
        let fixture = Fixture::new();
        fs::write(
            fixture.path(),
            "[gam]\nserver_url='ws://localhost:8788/v1/connect'\n[gam.profile]\nusername='member'\navatar=''\n",
        )
        .unwrap();
        let mut store = ConfigStore::from_path(fixture.path());
        assert_eq!(store.value.gam.profile.username, "member");
        store.value.gam.profile.username = "updated-profile".into();
        store.save().unwrap();
        assert_eq!(
            ConfigStore::from_path(fixture.path())
                .value
                .gam
                .profile
                .username,
            "updated-profile"
        );
    }

    #[test]
    fn clearing_window_position_removes_x_and_y_on_save() {
        let fixture = Fixture::new();
        let mut store = ConfigStore::from_path(fixture.path());
        store.value.window.x = Some(120.);
        store.value.window.y = Some(80.);
        store.save().unwrap();
        assert_eq!(
            ConfigStore::from_path(fixture.path()).value.window.x,
            Some(120.)
        );
        store.value.window.x = None;
        store.value.window.y = None;
        store.save().unwrap();
        let restored = ConfigStore::from_path(fixture.path()).value;
        assert_eq!(restored.window.x, None);
        assert_eq!(restored.window.y, None);
    }

    #[test]
    fn themes_section_persists_light_and_dark_names_and_reads_legacy_alias() {
        let fixture = Fixture::new();
        fs::write(fixture.path(), "[colorscheme]\ndark = \"catppuccin\"\n").unwrap();
        let mut store = ConfigStore::from_path(fixture.path());
        assert_eq!(store.value.themes.light, "");
        assert_eq!(store.value.themes.dark, "catppuccin");

        fs::write(fixture.path(), "[themes]\ndark = \"catppuccin\"\n").unwrap();
        store = ConfigStore::from_path(fixture.path());
        store.value.themes.light = "catppuccin".into();
        store.save().unwrap();
        let restored = ConfigStore::from_path(fixture.path()).value;
        assert_eq!(restored.themes.light, "catppuccin");
        assert_eq!(restored.themes.dark, "catppuccin");
    }

    #[test]
    fn gam_permissions_merge_partial_toml_defaults_and_persist() {
        let fixture = Fixture::new();
        fs::write(fixture.path(), "[gam.permissions]\nplay = false\n").unwrap();
        let mut store = ConfigStore::from_path(fixture.path());
        assert!(store.value.gam.permissions.add);
        assert!(!store.value.gam.permissions.play);
        assert!(store.value.gam.permissions.pause);
        store.value.gam.permissions.add = false;
        store.value.gam.permissions.skip = false;
        store.save().unwrap();
        let restored = ConfigStore::from_path(fixture.path()).value.gam.permissions;
        assert!(!restored.add);
        assert!(!restored.play);
        assert!(!restored.skip);
        assert!(restored.pause);
    }

    #[test]
    fn updates_default_to_enabled_and_persist_opt_out() {
        let fixture = Fixture::new();
        fs::write(fixture.path(), "[appearance]\ntheme = \"dark\"\n").unwrap();
        let mut store = ConfigStore::from_path(fixture.path());
        assert!(store.value.updates.check_on_startup);
        for enabled in [false, true] {
            store.value.updates.check_on_startup = enabled;
            store.save().unwrap();
            store = ConfigStore::from_path(fixture.path());
            assert!(!store.is_blocked());
            assert_eq!(store.value.updates.check_on_startup, enabled);
        }
    }

    #[test]
    fn effect_defaults_to_none_and_persists_keys_and_clearing() {
        let fixture = Fixture::new();
        fs::write(fixture.path(), "[appearance]\ntheme = \"dark\"\n").unwrap();
        let mut store = ConfigStore::from_path(fixture.path());
        assert_eq!(store.value.effect.active, None);

        store.value.effect.active = Some("christmas-2026".into());
        store.save().unwrap();
        store = ConfigStore::from_path(fixture.path());
        assert!(!store.is_blocked());
        assert_eq!(store.value.effect.active.as_deref(), Some("christmas-2026"));

        store.value.effect.active = None;
        store.save().unwrap();
        store = ConfigStore::from_path(fixture.path());
        assert!(!store.is_blocked());
        assert_eq!(store.value.effect.active, None);

        fs::write(fixture.path(), "[effect]\nactive = \"retired-season\"\n").unwrap();
        store = ConfigStore::from_path(fixture.path());
        assert!(!store.is_blocked());
        assert_eq!(store.value.effect.active.as_deref(), Some("retired-season"));
    }

    #[test]
    fn effect_per_key_options_persist_as_standard_toml_tables_and_validate_bounds() {
        let fixture = Fixture::new();
        fs::write(fixture.path(), "[effect]\nactive = \"christmas-2026\"\n").unwrap();
        let mut store = ConfigStore::from_path(fixture.path());
        assert!(!store.is_blocked());
        assert!(store.value.effect.options_for("christmas-2026").is_none());

        store
            .value
            .effect
            .set_number("christmas-2026", "snow_intensity", 0.9);
        store
            .value
            .effect
            .set_number("christmas-2026", "wind_strength", 0.8);
        store
            .value
            .effect
            .set_number("christmas-2026", "wind_gustiness", 0.3);
        store
            .value
            .effect
            .set_number("christmas-2026", "light_density", 1.0);
        store.save().unwrap();

        let saved_text = fs::read_to_string(fixture.path()).unwrap();
        assert!(saved_text.contains("[effect.christmas-2026]"));
        let reloaded = ConfigStore::from_path(fixture.path());
        assert!(!reloaded.is_blocked());
        let table = reloaded.value.effect.options_for("christmas-2026").unwrap();
        assert_eq!(table["snow_intensity"].as_float(), Some(0.9));
        assert_eq!(table["wind_strength"].as_float(), Some(0.8));
        assert_eq!(table["wind_gustiness"].as_float(), Some(0.3));
        assert_eq!(table["light_density"].as_float(), Some(1.0));

        fs::write(
            fixture.path(),
            "[effect]\nactive = \"christmas-2026\"\n[effect.christmas-2026]\nsnow_intensity = 1.5\n",
        )
        .unwrap();
        let invalid = ConfigStore::from_path(fixture.path());
        assert!(invalid.is_blocked());
    }

    #[test]
    fn playback_volume_defaults_validates_range_and_persists() {
        let fixture = Fixture::new();
        fs::write(fixture.path(), "[playback]\nprogress_bar_size = 0.8\n").unwrap();
        let mut store = ConfigStore::from_path(fixture.path());
        assert!(!store.is_blocked());
        assert_eq!(
            store.value.playback.volume,
            crate::config::Playback::DEFAULT_VOLUME
        );

        for volume in [0, 35, 100] {
            store.value.playback.volume = volume;
            store.save().unwrap();
            store = ConfigStore::from_path(fixture.path());
            assert!(!store.is_blocked());
            assert_eq!(store.value.playback.volume, volume);
        }

        for invalid in ["[playback]\nvolume = 101\n", "[playback]\nvolume = -1\n"] {
            assert!(parse(invalid).is_err());
        }
    }
}
