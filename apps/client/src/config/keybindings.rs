use anyhow::{Context, Result, bail, ensure};
use gpui::{Keystroke, OperatingSystem};
use rust_i18n::t;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

const DEFAULTS: &str = include_str!("../../config/keybindings.example.toml");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Ord, PartialOrd)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Scope {
    Global,
    Cursor,
    Tabs,
    Main,
    Library,
    Queue,
    QueueMove,
    Playback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Ord, PartialOrd)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Command {
    FocusLibrary,
    FocusMain,
    FocusQueue,
    FocusPlayback,
    FocusTitleBar,
    FocusStatusBar,
    ToggleLibrary,
    ToggleQueue,
    TogglePlayback,
    OpenSettings,
    ZoomIn,
    ZoomOut,
    Search,
    Cancel,
    Back,
    Forward,
    Left,
    Down,
    Up,
    Right,
    PageUp,
    PageDown,
    First,
    Last,
    Next,
    Previous,
    Activate,
    Enqueue,
    EnqueueNext,
    Visual,
    Undo,
    Play,
    Remove,
    Move,
    Confirm,
    Toggle,
    VolumeUp,
    VolumeDown,
    Mute,
    Shuffle,
    Repeat,
    SeekBack,
    SeekForward,
}

type Config = BTreeMap<Scope, BTreeMap<Command, Vec<String>>>;

fn normalize(mut stroke: Keystroke) -> Keystroke {
    stroke.key_char = None;
    let shifted = match stroke.key.as_str() {
        "=" | "+" if stroke.modifiers.control && stroke.modifiers.shift => Some("+"),
        "[" if stroke.modifiers.shift => Some("{"),
        "]" if stroke.modifiers.shift => Some("}"),
        "{" | "}" => Some(stroke.key.as_str()),
        _ => None,
    };
    if let Some(key) = shifted {
        stroke.key = key.to_owned();
        stroke.modifiers.shift = false;
    }
    stroke
}

#[derive(PartialEq)]
pub(crate) struct Bindings {
    map: HashMap<Scope, HashMap<Keystroke, Command>>,
    confirm_key: Option<String>,
    cancel_key: Option<String>,
    pub error: Option<String>,
}

impl Bindings {
    pub fn move_hint(&self) -> String {
        let mut hint = vec![t!("config.keybindings.move_hint_title").into_owned()];
        for (key, label) in [
            (
                self.confirm_key.as_deref(),
                t!("config.keybindings.move_hint_confirm"),
            ),
            (
                self.cancel_key.as_deref(),
                t!("config.keybindings.move_hint_cancel"),
            ),
        ] {
            if let Some(key) = key {
                let key = match key {
                    "enter" => "Enter",
                    "escape" => "Esc",
                    other => other,
                };
                hint.push(format!("{key} {label}"));
            }
        }
        hint.join(" / ")
    }

    pub fn load(path: Option<&Path>, os: OperatingSystem) -> Self {
        match Self::read(path, os) {
            Ok(bindings) => bindings,
            Err(error) => {
                let mut bindings = Self::parse("", os).expect("valid embedded bindings");
                bindings.error =
                    Some(t!("config.keybindings.fallback_notice", error = error).into_owned());
                bindings
            }
        }
    }

    fn read(path: Option<&Path>, os: OperatingSystem) -> Result<Self> {
        let path = path.with_context(|| t!("config.keybindings.path_unknown"))?;
        let text = super::store::read_or_create(path, DEFAULTS)?;
        Self::parse(&text, os)
    }

    pub(super) fn parse(text: &str, os: OperatingSystem) -> Result<Self> {
        let mut config: Config = toml::from_str(DEFAULTS)?;
        let overrides: Config = toml::from_str(text.strip_prefix('\u{feff}').unwrap_or(text))
            .with_context(|| t!("config.keybindings.invalid_format"))?;
        for (scope, commands) in overrides {
            for (command, keys) in commands {
                let Some(slot) = config
                    .get_mut(&scope)
                    .and_then(|section| section.get_mut(&command))
                else {
                    bail!(
                        "{}",
                        t!(
                            "config.keybindings.unsupported_command",
                            scope = format!("{scope:?}"),
                            command = format!("{command:?}")
                        )
                    );
                };
                *slot = keys;
            }
        }
        let confirm_key = config[&Scope::QueueMove][&Command::Confirm]
            .first()
            .cloned();
        let cancel_key = config[&Scope::QueueMove][&Command::Cancel].first().cloned();
        let mut map = HashMap::new();
        for (scope, commands) in config {
            let bindings = map.entry(scope).or_insert_with(HashMap::new);
            for (command, keys) in commands {
                for key in keys {
                    ensure!(
                        !key.is_empty()
                            && !key.contains(char::is_whitespace)
                            && !key.contains("->"),
                        "{}",
                        t!("config.keybindings.invalid_key", key = key)
                    );
                    let stroke = normalize(Keystroke::parse_with_os(&key, os).map_err(|_| {
                        anyhow::anyhow!("{}", t!("config.keybindings.invalid_key", key = key))
                    })?);
                    ensure!(
                        !stroke.key.is_empty(),
                        "{}",
                        t!("config.keybindings.key_name_required")
                    );
                    if let Some(other) = bindings.insert(stroke, command) {
                        bail!(
                            "{}",
                            t!(
                                "config.keybindings.duplicate_key",
                                scope = format!("{scope:?}"),
                                key = key,
                                other = format!("{other:?}"),
                                command = format!("{command:?}")
                            )
                        );
                    }
                }
            }
        }
        Ok(Self {
            map,
            confirm_key,
            cancel_key,
            error: None,
        })
    }

    pub fn lookup(&self, key: &Keystroke, scopes: &[Scope]) -> Option<(Scope, Command)> {
        let stroke = normalize(key.clone());
        scopes.iter().find_map(|scope| {
            self.map
                .get(scope)?
                .get(&stroke)
                .map(|action| (*scope, *action))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Command::*;
    use Scope::*;
    use std::fs;

    #[test]
    fn zoom_shortcuts_match_printed_and_unshifted_keys_on_all_platforms() {
        for os in [
            OperatingSystem::Windows,
            OperatingSystem::Linux,
            OperatingSystem::Mac,
        ] {
            let keys = Bindings::parse("", os).unwrap();
            for (raw, expected) in [
                ("ctrl-+", Some(ZoomIn)),
                ("ctrl-=", Some(ZoomIn)),
                ("ctrl-shift-=", Some(ZoomIn)),
                ("ctrl-shift-+", Some(ZoomIn)),
                ("ctrl--", Some(ZoomOut)),
                ("+", None),
                ("-", None),
            ] {
                let stroke = Keystroke::parse_with_os(raw, os).unwrap();
                assert_eq!(
                    keys.lookup(&stroke, &[Global]).map(|(_, command)| command),
                    expected,
                    "{raw}"
                );
            }
        }
    }

    #[test]
    fn sidebar_toggle_bindings_match_shifted_brackets() {
        let keys = Bindings::parse("", OperatingSystem::Mac).unwrap();
        for (raw, expected) in [
            ("shift-[", Some((Global, ToggleLibrary))),
            ("shift-{", Some((Global, ToggleLibrary))),
            ("{", Some((Global, ToggleLibrary))),
            ("[", None),
            ("shift-]", Some((Global, ToggleQueue))),
            ("shift-}", Some((Global, ToggleQueue))),
            ("}", Some((Global, ToggleQueue))),
            ("]", None),
        ] {
            let stroke = Keystroke::parse_with_os(raw, OperatingSystem::Mac).unwrap();
            assert_eq!(keys.lookup(&stroke, &[Global]), expected, "for {raw}");
        }
    }

    #[test]
    fn queue_edit_bindings_are_scoped_and_customizable() {
        let bindings = Bindings::parse("[queue]\nundo=['z']", OperatingSystem::Mac).unwrap();
        for (key, scope, command) in [
            ("shift-a->A", Scope::Library, Command::EnqueueNext),
            ("v", Scope::Library, Command::Visual),
            ("v", Scope::Queue, Command::Visual),
            ("z", Scope::Queue, Command::Undo),
        ] {
            assert_eq!(
                bindings.lookup(&Keystroke::parse(key).unwrap(), &[scope]),
                Some((scope, command))
            );
        }
        assert_eq!(
            bindings.lookup(&Keystroke::parse("u").unwrap(), &[Scope::Queue]),
            None
        );
    }

    #[test]
    fn overrides_replace_defaults_and_allow_unbinding() {
        let keys =
            Bindings::parse("[cursor]\nleft = ['u']\nright = []", OperatingSystem::Mac).unwrap();
        for (key, expected) in [
            ("u", Some(Left)),
            ("h", None),
            ("right", None),
            ("k", Some(Up)),
        ] {
            assert_eq!(
                keys.lookup(&Keystroke::parse(key).unwrap(), &[Cursor])
                    .map(|(_, cmd)| cmd),
                expected
            );
        }
    }

    #[test]
    fn priority_and_conflicts_are_local_to_the_context() {
        let keys = Bindings::parse("", OperatingSystem::Mac).unwrap();
        let enter = Keystroke::parse("enter").unwrap();
        assert_eq!(
            keys.lookup(&enter, &[QueueMove, Queue, Cursor]),
            Some((QueueMove, Confirm))
        );
        assert_eq!(keys.lookup(&enter, &[Queue, Cursor]), Some((Queue, Play)));
        for text in [
            "[queue]\nremove=['x']\nmove=['x']",
            "[queue]\nmute=[]",
            "[wrong]",
            "[cursor]\nleft=['']",
            "[global]\nsearch=['ctrl-x y']",
        ] {
            assert!(Bindings::parse(text, OperatingSystem::Mac).is_err());
        }
    }

    #[test]
    fn invalid_file_survives_fallback_and_missing_file_gets_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("keybindings.toml");
        assert!(
            Bindings::load(Some(&path), OperatingSystem::Linux)
                .error
                .is_none()
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), DEFAULTS);
        fs::write(&path, "invalid").unwrap();
        assert!(
            Bindings::load(Some(&path), OperatingSystem::Linux)
                .error
                .is_some()
        );
        assert_eq!(fs::read_to_string(path).unwrap(), "invalid");
    }
}
