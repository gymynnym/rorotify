use super::{Section, Target, advance, page_rows};
use crate::{app::Client, config::keybindings::Command};
use gpui::{Context, ScrollStrategy, Window};

impl Client {
    pub(in crate::app) fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.cursor.current() else {
            return;
        };
        match target {
            // Row activation belongs to the library/queue binding, including an explicit unbind.
            Target::Item(_) | Target::Saved(_) | Target::Entry(_) => {}
            Target::Explore => self.explore(window, cx),
            Target::Albums | Target::Playlists => {
                use crate::integration::catalog::Location;
                self.navigate_library(
                    if target == Target::Albums {
                        Location::Albums
                    } else {
                        Location::Playlists
                    },
                    window,
                    cx,
                );
            }
            Target::Artist => self.activate_artist(window, cx),
            Target::Album => self.activate_album(window, cx),
            Target::Seek => self.player_key(Command::Toggle, window, cx),
            Target::Gam | Target::Devices => {
                let focus = if target == Target::Gam {
                    self.cursor.gam.clone()
                } else {
                    self.cursor.devices.clone()
                };
                window.defer(cx, move |window, cx| {
                    focus.dispatch_action(
                        &gpui_kit::base::actions::Confirm { secondary: false },
                        window,
                        cx,
                    );
                });
            }
            _ => self.cursor.invoke(target, window, cx),
        }
    }

    fn targets(&self, section: Section) -> Vec<Target> {
        let mut targets = self.cursor.controls(section);
        match section {
            Section::Library | Section::Main => {
                self.library.append_targets(section, &mut targets);
                targets.sort_unstable();
                targets.dedup();
            }
            Section::Queue => unreachable!("queue uses its indexed view"),
            Section::Playback | Section::Status => {
                self.playback.append_targets(
                    section,
                    self.config.value.playback.progress_bar_size > 0.,
                    &mut targets,
                );
                if matches!(section, Section::Playback | Section::Status) {
                    targets.sort_unstable();
                }
            }
            Section::Title => {
                targets.push(Target::Gam);
                targets.sort_unstable();
            }
        }
        targets
    }

    fn preferred(&self, section: Section, targets: &[Target]) -> Option<Target> {
        self.cursor
            .last(section)
            .filter(|t| targets.contains(t))
            .or_else(|| {
                targets
                    .iter()
                    .find(|t| {
                        matches!(
                            t,
                            Target::Item(_) | Target::Entry(_) | Target::Play | Target::Saved(_)
                        )
                    })
                    .copied()
            })
            .or_else(|| targets.first().copied())
    }

    pub(in crate::app) fn focus_section(
        &mut self,
        section: Section,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if section == Section::Queue {
            self.focus_queue();
            cx.notify();
            return;
        }
        let targets = self.targets(section);
        if let Some(target) = self.preferred(section, &targets) {
            self.select_target(target, window);
        } else {
            self.cursor.clear_target(section);
        }
        cx.notify();
    }

    pub(in crate::app) fn reconcile_cursor(&mut self, window: &Window) {
        let Some(section) = self.cursor.active else {
            return;
        };
        if section == Section::Queue {
            self.reconcile_queue_cursor();
            return;
        }
        let current = self.cursor.current();
        if matches!(current, Some(Target::Item(_))) && self.library.pending_page() {
            return;
        }
        let targets = self.targets(section);
        match self.preferred(section, &targets) {
            Some(target) if Some(target) != current => self.select_target(target, window),
            None => self.cursor.clear_target(section),
            _ => {}
        }
    }

    fn select_target(&mut self, target: Target, window: &Window) {
        self.cursor.remember(target);
        match target {
            Target::Item(index) => self.library.scroll_main_to(index, self.columns(window)),
            Target::Saved(index) => self
                .library
                .shelf_scroll()
                .scroll_to_item(index, ScrollStrategy::Nearest),
            _ => {}
        }
    }

    pub(in crate::app) fn move_cursor(
        &mut self,
        section: Section,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if section == Section::Queue {
            self.move_queue_cursor(command, cx);
            return;
        }
        let targets = self.targets(section);
        let Some(current) = self.cursor.current().filter(|t| targets.contains(t)) else {
            self.focus_section(section, window, cx);
            return;
        };
        if current == Target::Seek && matches!(command, Command::Left | Command::Right) {
            self.player_key(
                if command == Command::Left {
                    Command::SeekBack
                } else {
                    Command::SeekForward
                },
                window,
                cx,
            );
            return;
        }
        let (columns, rows) = match current {
            Target::Item(_) => {
                let columns = self.columns(window);
                (columns, self.library.main_page_rows(columns))
            }
            Target::Saved(_) => (
                1,
                page_rows(
                    self.library.shelf_scroll(),
                    self.library.row_count(section, 1),
                ),
            ),
            _ => (1, 1),
        };
        if let Some(target) = advance(&targets, current, command, columns, rows) {
            if self.cursor.song_span().is_some()
                && !matches!(target, Target::Item(index) if self.library.song_at(index).is_some())
            {
                return;
            }
            self.select_target(target, window);
            cx.notify();
        }
    }
}
