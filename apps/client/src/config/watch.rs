use super::{Config, ConfigStore, keybindings::Bindings, store, themes::Themes};
use anyhow::{Context, Result};
use async_channel::Receiver;
use gpui::OperatingSystem;
use notify::{
    EventKind, RecommendedWatcher, RecursiveMode, Watcher,
    event::{AccessKind, AccessMode},
};
use rust_i18n::t;
use std::{fs, path::Path};

pub(crate) struct FileWatch {
    _watcher: RecommendedWatcher,
    pub changes: Receiver<()>,
}

impl FileWatch {
    pub fn start(path: &Path) -> Result<Self> {
        let directory = path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let filename = path
            .file_name()
            .context("Missing configuration filename")?
            .to_owned();
        let (signal, changes) = async_channel::bounded(1);
        let mut watcher =
            notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
                let relevant = match result {
                    Err(_) => true,
                    Ok(event) if event.need_rescan() => true,
                    Ok(event) => {
                        let write = match event.kind {
                            EventKind::Access(access) => {
                                matches!(access, AccessKind::Close(AccessMode::Write))
                            }
                            _ => true,
                        };
                        write
                            && event.paths.iter().any(|path| {
                                path.file_name().is_some_and(|name| {
                                    name == filename
                                        || name == "themes.toml"
                                        || name == "keybindings.toml"
                                })
                            })
                    }
                };
                if relevant {
                    let _ = signal.try_send(());
                }
            })?;
        watcher.watch(directory, RecursiveMode::NonRecursive)?;
        Ok(Self {
            _watcher: watcher,
            changes,
        })
    }
}

pub(crate) struct Snapshot {
    config: Result<Config>,
    themes: Result<Themes>,
    bindings: Result<Bindings>,
}

#[derive(Default)]
pub(crate) struct Changes {
    pub previous: Option<Config>,
    pub themes: bool,
    pub bindings: bool,
    pub errors: bool,
}

impl Snapshot {
    pub fn read(path: &Path, os: OperatingSystem) -> Self {
        let config = fs::read_to_string(path)
            .with_context(|| t!("config.error.read_failed"))
            .and_then(|text| store::parse(&text));
        let themes = fs::read_to_string(path.with_file_name("themes.toml"))
            .with_context(|| t!("config.themes.read_failed"))
            .and_then(|text| Themes::parse(&text))
            .map(|entries| Themes {
                entries,
                error: None,
            });
        let bindings = fs::read_to_string(path.with_file_name("keybindings.toml"))
            .with_context(|| t!("config.keybindings.read_failed"))
            .and_then(|text| Bindings::parse(&text, os));
        Self {
            config,
            themes,
            bindings,
        }
    }

    pub fn apply(
        self,
        store: &mut ConfigStore,
        themes: &mut Themes,
        bindings: &mut Bindings,
    ) -> Changes {
        let mut changes = Changes::default();
        let old_error = store.error.clone();
        changes.previous = store.reload(self.config);
        changes.errors = old_error != store.error;
        let old_error = themes.error.take();
        match self.themes {
            Ok(new) if new != *themes => {
                *themes = new;
                changes.themes = true;
            }
            Ok(_) => {}
            Err(error) => themes.error = Some(error.to_string()),
        }
        changes.errors |= old_error != themes.error;
        let old_error = bindings.error.take();
        match self.bindings {
            Ok(new) if new != *bindings => {
                *bindings = new;
                changes.bindings = true;
            }
            Ok(_) => {}
            Err(error) => bindings.error = Some(error.to_string()),
        }
        changes.errors |= old_error != bindings.error;
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::keybindings::{Command, Scope};
    use gpui::Keystroke;
    use std::time::{Duration, Instant};

    #[test]
    fn directory_watch_detects_atomic_replacement_and_later_saves() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("custom.toml");
        fs::write(&path, "").unwrap();
        let watcher = FileWatch::start(&path).unwrap();
        let wait = || {
            let deadline = Instant::now() + Duration::from_secs(5);
            while watcher.changes.try_recv().is_err() {
                assert!(Instant::now() < deadline, "no settings file notification");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        let replacement = tempfile::NamedTempFile::new_in(dir.path()).unwrap();
        fs::write(replacement.path(), "[window]\nwidth = 1420").unwrap();
        replacement.persist(&path).unwrap();
        wait();
        fs::write(&path, "[window]\nwidth = 1350").unwrap();
        wait();
        for filename in ["themes.toml", "keybindings.toml"] {
            fs::write(dir.path().join(filename), "").unwrap();
            wait();
        }
    }

    #[test]
    fn reload_keeps_each_last_valid_file_and_recovers_without_restarting() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("custom.toml");
        let keys = dir.path().join("keybindings.toml");
        let themes_path = dir.path().join("themes.toml");
        let mut store = ConfigStore::from_path(path.clone());
        let mut bindings = Bindings::load(Some(&keys), OperatingSystem::Mac);
        let mut themes = Themes::load(Some(&themes_path), None);
        let read = || Snapshot::read(&path, OperatingSystem::Mac);
        let back = |bindings: &Bindings| {
            bindings.lookup(&Keystroke::parse("alt-b").unwrap(), &[Scope::Main])
        };
        fs::write(&path, "[window]\nzoom = 1.35\n[appearance]\nfont_size = 17").unwrap();
        fs::write(&keys, "[main]\nback = ['alt-b']").unwrap();
        fs::write(
            &themes_path,
            "[winter.dark]\nradius = 4\nshadow = false\nbg_color = '#123456'",
        )
        .unwrap();
        let changes = read().apply(&mut store, &mut themes, &mut bindings);
        assert!(changes.previous.is_some() && changes.bindings && changes.themes);
        assert!(!changes.errors);
        assert_eq!(store.value.appearance.font_size, 17.);
        assert_eq!(store.value.window.zoom, 1.35);
        assert_eq!(back(&bindings), Some((Scope::Main, Command::Back)));
        assert!(themes.entries.contains_key("winter"));

        fs::write(&path, "[window]\nzoom = 2.1").unwrap();
        let changes = read().apply(&mut store, &mut themes, &mut bindings);
        assert!(changes.errors && changes.previous.is_none());
        assert_eq!(store.value.window.zoom, 1.35);

        fs::write(&keys, "[main]\nback = ['alt-b']\nforward = ['alt-b']").unwrap();
        fs::write(&themes_path, "[winter.dark]\nbg_color = 'bad-color'").unwrap();
        fs::write(&path, "[playback]\nprogress_bar_size = 0.5").unwrap();
        let changes = read().apply(&mut store, &mut themes, &mut bindings);
        assert!(changes.errors && !changes.bindings && !changes.themes);
        assert_eq!(store.value.playback.progress_bar_size, 0.5);
        assert_eq!(store.value.window.zoom, 1.);
        assert!(bindings.error.is_some() && themes.error.is_some());
        assert!(themes.entries.contains_key("winter"));
        assert_eq!(back(&bindings), Some((Scope::Main, Command::Back)));
        fs::write(&path, "[playback]\nprogress_bar_size = 2").unwrap();
        fs::write(&keys, "").unwrap();
        fs::write(&themes_path, "").unwrap();
        read().apply(&mut store, &mut themes, &mut bindings);
        assert!(store.is_blocked());
        assert!(store.save().is_err());
        assert_eq!(store.value.playback.progress_bar_size, 0.5);
        assert!(bindings.error.is_none() && themes.error.is_none());
        assert_eq!(back(&bindings), None);
        assert!(themes.entries.is_empty());
        fs::write(&path, "[playback]\nprogress_bar_size = 0.8").unwrap();
        read().apply(&mut store, &mut themes, &mut bindings);
        assert!(!store.is_blocked());
        assert!(store.error.is_none());
        assert_eq!(store.value.playback.progress_bar_size, 0.8);
        store.value.library.view_mode = crate::config::ViewMode::Table;
        store.save().unwrap();
        let changes = read().apply(&mut store, &mut themes, &mut bindings);
        assert!(
            changes.previous.is_none() && !changes.errors && !changes.bindings && !changes.themes
        );
    }
}
