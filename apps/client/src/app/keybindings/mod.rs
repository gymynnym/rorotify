use super::{
    Client, Overlay,
    cursor::{Section, Target},
};
use crate::config::keybindings::{Command, Scope};
use gpui::{Context, KeyDownEvent, Keystroke, Window};

fn scopes(section: Section, current: Option<Target>, moving: bool) -> &'static [Scope] {
    use Scope::*;
    if moving {
        return &[QueueMove, Cursor];
    }
    match (section, current) {
        (Section::Main, Some(Target::Item(_))) => &[Library, Tabs, Main, Cursor, Global],
        (Section::Main, _) => &[Tabs, Main, Cursor, Global],
        (Section::Library, Some(Target::Saved(_))) => &[Library, Tabs, Cursor, Global],
        (Section::Library, _) => &[Tabs, Cursor, Global],
        (Section::Queue, Some(Target::Entry(_))) => &[Queue, Cursor, Global],
        (Section::Playback, _) => &[Playback, Cursor, Global],
        _ => &[Cursor, Global],
    }
}

impl Client {
    pub(super) fn tab_key(&mut self, reverse: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.library.playlist_picker_open() {
            return;
        }
        if self.overlay != Overlay::None || !self.focus.is_focused(window) {
            if self.overlay == Overlay::None && self.queue_search_focused(window, cx) {
                self.focus.focus(window, cx);
                self.focus_section(Section::Queue, window, cx);
            } else if self.overlay == Overlay::None && self.library.search_focused(window, cx) {
                self.focus.focus(window, cx);
                self.focus_section(Section::Main, window, cx);
            } else {
                cx.propagate();
            }
            return;
        }
        let key = Keystroke::parse(if reverse { "shift-tab" } else { "tab" }).unwrap();
        self.route_key(&key, false, window, cx);
    }

    pub(super) fn capture_zoom(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = &event.keystroke;
        if self.overlay == Overlay::None
            && self.focus.is_focused(window)
            && self.playback.authenticated()
        {
            return;
        }
        if key.modifiers.control
            && let Some((_, command @ (Command::ZoomIn | Command::ZoomOut))) =
                self.bindings.lookup(key, &[Scope::Global])
        {
            cx.stop_propagation();
            window.prevent_default();
            self.step_zoom(command == Command::ZoomIn, window, cx);
        }
    }

    pub(super) fn on_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = &event.keystroke;
        if self.overlay != Overlay::None {
            if key.key == "escape" && key.modifiers == Default::default() && !event.is_held {
                self.close_overlay(cx);
                self.focus.focus(window, cx);
                cx.stop_propagation();
            }
            return;
        }
        if self.library.playlist_picker_open() {
            self.playlist_picker_key(event, window, cx);
            return;
        }
        if !self.focus.is_focused(window) {
            if self.queue_search_focused(window, cx) && key.key == "escape" {
                self.close_queue_search(window, cx);
                cx.stop_propagation();
            } else if self.library.search_focused(window, cx) && key.key == "escape" {
                self.focus.focus(window, cx);
                self.focus_section(Section::Main, window, cx);
                cx.stop_propagation();
            }
            return;
        }
        self.route_key(key, event.is_held, window, cx);
    }

    fn route_key(
        &mut self,
        key: &Keystroke,
        held: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use Command::*;
        let section = self.cursor.active.unwrap_or(Section::Main);
        let current = self.cursor.current();
        let moving = self.cursor.moving.is_some() || self.library.playlist_moving();
        let scopes = scopes(section, current, moving);
        let queue_command =
            (section == Section::Queue && !moving && !matches!(current, Some(Target::Entry(_))))
                .then(|| self.bindings.lookup(key, &[Scope::Queue]))
                .flatten()
                .filter(|(_, command)| *command == Undo);
        let Some((scope, command)) = queue_command.or_else(|| self.bindings.lookup(key, scopes))
        else {
            return;
        };
        cx.stop_propagation();
        window.prevent_default();
        if held
            && !matches!(
                command,
                Left | Right
                    | Up
                    | Down
                    | PageUp
                    | PageDown
                    | ZoomIn
                    | ZoomOut
                    | VolumeUp
                    | VolumeDown
                    | SeekBack
                    | SeekForward
            )
        {
            return;
        }
        if self.cursor.moving.is_some() {
            self.queue_key(command, cx);
            return;
        }
        if self.library.playlist_moving() {
            self.playlist_move_key(command, cx);
            return;
        }
        if self.cursor.visual.is_some()
            && !matches!(scope, Scope::Queue | Scope::Library | Scope::Cursor)
        {
            self.cursor.visual = None;
            cx.notify();
            if command == Cancel {
                return;
            }
        }
        match scope {
            Scope::Queue => self.queue_key(command, cx),
            Scope::Library => {
                if let Some(target) = current {
                    self.library_command(target, command, window, cx);
                }
            }
            Scope::Playback => self.player_key(command, window, cx),
            Scope::Tabs if section == Section::Main => {
                self.library_history(command == Next, window, cx)
            }
            Scope::Tabs => self.switch_shelf(window, cx),
            Scope::Cursor if command == Activate => self.activate(window, cx),
            Scope::Cursor => self.move_cursor(section, command, window, cx),
            Scope::Main | Scope::Global => match command {
                FocusLibrary => self.focus_section(Section::Library, window, cx),
                FocusMain => self.focus_section(Section::Main, window, cx),
                FocusQueue => self.focus_section(Section::Queue, window, cx),
                FocusPlayback => self.focus_section(Section::Playback, window, cx),
                FocusTitleBar => self.focus_section(Section::Title, window, cx),
                FocusStatusBar => self.focus_section(Section::Status, window, cx),
                ToggleLibrary => {
                    self.library_collapsed = !self.library_collapsed;
                    cx.notify();
                }
                ToggleQueue => {
                    self.queue_collapsed = !self.queue_collapsed;
                    cx.notify();
                }
                TogglePlayback => self.player_key(command, window, cx),
                Cancel if section == Section::Queue && self.queue_search.is_some() => {
                    self.close_queue_search(window, cx)
                }
                Cancel => {
                    self.cursor.active = None;
                    cx.notify();
                }
                ZoomIn | ZoomOut => self.step_zoom(command == ZoomIn, window, cx),
                OpenSettings => self.open_settings(window, cx),
                Search if section == Section::Queue => self.open_queue_search(window, cx),
                Search => self.open_library_search(window, cx),
                Back | Forward => self.library_history(command == Forward, window, cx),
                _ => unreachable!(),
            },
            Scope::QueueMove => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifted_history_keys_keep_their_playback_actions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("keybindings.toml");
        std::fs::write(
            &path,
            "[tabs]\nprevious=['shift-left']\nnext=['shift-right']",
        )
        .unwrap();
        let bindings =
            crate::config::keybindings::Bindings::load(Some(&path), gpui::OperatingSystem::Mac);
        assert!(bindings.error.is_none());
        for (key, history, playback) in [
            ("shift-h->H", Some(Command::Back), Command::Previous),
            ("shift-l->L", Some(Command::Forward), Command::Next),
            ("shift-j->J", None, Command::VolumeDown),
            ("shift-k->K", None, Command::VolumeUp),
        ] {
            let stroke = Keystroke::parse(key).unwrap();
            let lookup = |section, target| bindings.lookup(&stroke, scopes(section, target, false));
            for target in [None, Some(Target::Item(0)), Some(Target::Search)] {
                assert_eq!(
                    lookup(Section::Main, target),
                    history.map(|command| (Scope::Main, command))
                );
            }
            assert_eq!(
                lookup(Section::Playback, None),
                Some((Scope::Playback, playback))
            );
            assert_eq!(lookup(Section::Library, Some(Target::Saved(0))), None);
            assert_eq!(lookup(Section::Queue, Some(Target::Entry(0))), None);
        }
    }

    #[test]
    fn moving_is_modal_and_buttons_do_not_use_row_commands() {
        let entry = Some(Target::Entry(7));
        assert_eq!(
            scopes(Section::Queue, entry, true),
            &[Scope::QueueMove, Scope::Cursor]
        );
        assert_eq!(scopes(Section::Queue, entry, false)[0], Scope::Queue);
        assert!(!scopes(Section::Queue, Some(Target::Clear), false).contains(&Scope::Queue));
        assert_eq!(
            scopes(Section::Playback, Some(Target::Play), false)[0],
            Scope::Playback
        );
    }
}
