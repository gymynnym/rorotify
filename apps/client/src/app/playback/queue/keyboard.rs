use crate::{
    app::{
        Client, Overlay,
        cursor::{Reorder, Section, Target},
    },
    config::keybindings::Command,
};
use gpui::{Context, ScrollStrategy};
use rorotify_gam::state::Action;

fn position(ids: &[u64], id: u64, hint: usize) -> Option<usize> {
    if ids.get(hint) == Some(&id) {
        Some(hint)
    } else {
        ids.iter().position(|entry| *entry == id)
    }
}

fn step(index: usize, len: usize, header: bool, rows: usize, key: Command) -> usize {
    use Command::*;
    let first = usize::from(header);
    let end = len - 1;
    match key {
        First => {
            if index == 0 {
                0
            } else {
                first
            }
        }
        Last => end,
        PageUp => {
            if index == 0 {
                0
            } else {
                index.saturating_sub(rows).max(first)
            }
        }
        PageDown => (index + rows).min(end),
        Up | Left => index.saturating_sub(1),
        Down | Right => (index + 1).min(end),
        Next => (index + 1) % len,
        Previous => {
            if index == 0 {
                end
            } else {
                index - 1
            }
        }
        _ => index,
    }
}

impl Client {
    fn clear_available(&self) -> bool {
        !self.queue_collapsed
            && !self.playback.queue.pending_ids().is_empty()
            && self.playback.permits(&Action::Clear)
    }

    fn select_entry(&mut self, index: usize, scroll: bool) {
        let ids = self.playback.queue.visible_ids();
        if ids.is_empty() {
            self.cursor.clear_target(Section::Queue);
            return;
        }
        let index = index.min(ids.len() - 1);
        self.cursor.queue_index = index;
        self.cursor.remember(Target::Entry(ids[index]));
        if scroll {
            self.playback
                .queue_scroll
                .scroll_to_item(index, ScrollStrategy::Nearest);
        }
    }

    pub(in crate::app) fn focus_queue(&mut self) {
        self.cursor.active = Some(Section::Queue);
        self.reconcile_queue_cursor();
        if let Some(Target::Entry(_)) = self.cursor.current() {
            self.playback
                .queue_scroll
                .scroll_to_item(self.cursor.queue_index, ScrollStrategy::Nearest);
        }
    }

    pub(in crate::app) fn reconcile_queue_cursor(&mut self) {
        let ids = self.playback.queue.visible_ids();
        let hint = self.cursor.queue_index;
        match self.cursor.current() {
            Some(Target::Clear) if self.clear_available() => {}
            Some(Target::Entry(id)) => {
                let index = position(ids, id, hint).unwrap_or(hint);
                self.select_entry(index, false);
            }
            _ => self.select_entry(0, false),
        }
    }

    pub(in crate::app) fn move_queue_cursor(&mut self, key: Command, cx: &mut Context<Self>) {
        self.reconcile_queue_cursor();
        let count = self.playback.queue.visible_ids().len();
        if count == 0 {
            return;
        }
        let header = self.clear_available();
        let offset = usize::from(header);
        let index = if self.cursor.current() == Some(Target::Clear) {
            0
        } else {
            self.cursor.queue_index + offset
        };
        let next = step(
            index,
            count + offset,
            header,
            self.playback.queue_page(),
            key,
        );
        if next < offset {
            self.cursor.remember(Target::Clear);
        } else {
            self.select_entry(next - offset, true);
        }
        self.notify_queue_cursor(cx);
    }

    pub(in crate::app) fn validate_reorder(&mut self) {
        if let Some(edit) = self.cursor.moving.as_mut()
            && (self.overlay != Overlay::None
                || !edit.sync(self.playback.queue.pending_ids(), self.gam.active())
                || !self.playback.permits(&Action::Move {
                    id: edit.id,
                    before: edit.before,
                }))
        {
            self.cursor.moving = None;
        }
    }

    pub(in crate::app) fn queue_key(&mut self, command: Command, cx: &mut Context<Self>) {
        self.validate_reorder();
        let Some(Target::Entry(id)) = self.cursor.current() else {
            return;
        };
        let playback = &mut self.playback;
        if let Some(mut edit) = self.cursor.moving {
            match command {
                Command::Cancel => self.cursor.moving = None,
                Command::Confirm => {
                    self.cursor.moving = None;
                    if edit.changed() {
                        playback.move_entry(edit.id, edit.before);
                    }
                }
                _ => {
                    let pending = playback.queue.pending_ids();
                    edit.shift(pending, command, playback.queue_page());
                    let index = edit.anchor().min(pending.len() - 1)
                        + usize::from(playback.queue.current().is_some());
                    playback
                        .queue_scroll
                        .scroll_to_item(index, ScrollStrategy::Nearest);
                    self.cursor.moving = Some(edit);
                    self.notify_queue_cursor(cx);
                    return;
                }
            }
            self.focus_queue();
        } else {
            match command {
                Command::Play if playback.permits(&Action::Select { id }) => {
                    playback.play_entry(id)
                }
                Command::Remove
                    if playback.permits(&Action::Remove { id })
                        && playback.queue.current().is_none_or(|entry| entry.id != id)
                        && playback.queue.visible_ids().get(self.cursor.queue_index)
                            == Some(&id) =>
                {
                    playback.remove_entry(id);
                    self.reconcile_queue_cursor();
                }
                Command::Move if playback.permits(&Action::Move { id, before: None }) => {
                    let pending = playback.queue.pending_ids();
                    if pending.len() > 1 {
                        self.cursor.moving = Reorder::start(pending, id, self.gam.active());
                    }
                }
                _ => {}
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn follows_entry_identity_after_order_changes() {
        assert_eq!(position(&[10, 20, 30], 20, 1), Some(1));
        assert_eq!(position(&[20, 10, 30], 20, 1), Some(0));
        assert_eq!(position(&[10, 30], 20, 1), None);
    }
    #[test]
    fn navigation_skips_header_for_page_keys_and_wraps_for_tab() {
        assert_eq!(step(3, 10, true, 8, Command::PageUp), 1);
        assert_eq!(step(3, 10, false, 8, Command::PageUp), 0);
        assert_eq!(step(9, 10, true, 4, Command::Next), 0);
        assert_eq!(step(0, 10, false, 4, Command::Previous), 9);
        assert_eq!(step(1, 10, true, 4, Command::Down), 2);
    }
}
