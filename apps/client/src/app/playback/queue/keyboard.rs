use crate::{
    app::{
        Client, Overlay,
        cursor::{Cursor, Reorder, Section, Target, Visual, span},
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

fn selection<'a>(pending: &'a [u64], id: u64, visual: Option<&Visual>) -> Option<&'a [u64]> {
    let end = pending.iter().position(|entry| *entry == id)?;
    let start = match visual {
        None => end,
        Some(Visual::Queue {
            anchor,
            pending: snapshot,
            ..
        }) if snapshot.as_ref() == pending => pending.iter().position(|entry| entry == anchor)?,
        _ => return None,
    };
    Some(&pending[span(start, end)])
}

impl Cursor {
    pub(super) fn selected_entries<'a>(&self, pending: &'a [u64]) -> Option<&'a [u64]> {
        let Target::Entry(id) = self.current()? else {
            return None;
        };
        selection(pending, id, self.visual.as_ref())
    }
}

impl Client {
    fn clear_available(&self) -> bool {
        !self.queue_collapsed
            && !self.playback.queue.pending_ids().is_empty()
            && self.playback.permits(&Action::Clear)
    }

    pub(super) fn select_entry(&mut self, index: usize, scroll: bool) {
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
        if matches!(self.cursor.visual, Some(Visual::Queue { .. })) {
            let first = usize::from(self.playback.queue.current().is_some());
            if first < count {
                let next = step(
                    self.cursor.queue_index.saturating_sub(first),
                    count - first,
                    false,
                    self.playback.queue_page(),
                    key,
                );
                self.select_entry(first + next, true);
                self.notify_queue_cursor(cx);
            }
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
        if let Some(Visual::Queue { pending, gam, .. }) = &self.cursor.visual
            && (self.overlay != Overlay::None
                || *gam != self.gam.active()
                || pending.as_ref() != self.playback.queue.pending_ids())
        {
            self.cursor.visual = None;
        }
        if let Some(edit) = self.cursor.moving.as_mut()
            && (self.overlay != Overlay::None
                || !edit.sync(self.playback.queue.pending_ids(), self.gam.active())
                || !self.playback.permits(&Action::Move {
                    id: edit.ids[0],
                    before: edit.before,
                }))
        {
            self.cursor.moving = None;
        }
    }

    pub(in crate::app) fn queue_key(&mut self, command: Command, cx: &mut Context<Self>) {
        let editing = self.cursor.moving.is_some() || self.cursor.visual.is_some();
        self.validate_reorder();
        if editing && self.cursor.moving.is_none() && self.cursor.visual.is_none() {
            cx.notify();
            return;
        }
        if command == Command::Undo {
            self.cursor.visual = None;
            self.playback.undo_queue_edit();
            self.focus_queue();
            cx.notify();
            return;
        }
        let Some(Target::Entry(id)) = self.cursor.current() else {
            return;
        };
        let playback = &mut self.playback;
        if let Some(mut edit) = self.cursor.moving.take() {
            match command {
                Command::Cancel => {}
                Command::Confirm => {
                    if edit.changed() {
                        playback.move_entries(&edit.ids, edit.before);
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
                Command::Visual => {
                    let pending = playback.queue.pending_ids();
                    if self.cursor.visual.is_some() {
                        self.cursor.visual = None;
                    } else if let Some(&anchor) =
                        pending.iter().find(|entry| **entry == id).or_else(|| {
                            playback
                                .queue
                                .current()
                                .filter(|entry| entry.id == id)
                                .and_then(|_| pending.first())
                        })
                    {
                        self.cursor.visual = Some(Visual::Queue {
                            anchor,
                            pending: pending.into(),
                            gam: self.gam.active(),
                        });
                        if anchor != id {
                            self.select_entry(1, true);
                        }
                    }
                }
                Command::Play
                    if self.cursor.visual.is_none() && playback.permits(&Action::Select { id }) =>
                {
                    playback.play_entry(id)
                }
                Command::Remove if playback.permits(&Action::Remove { id }) => {
                    if let Some(ids) = self.cursor.selected_entries(playback.queue.pending_ids()) {
                        let ids = ids.to_vec();
                        self.cursor.queue_index = playback
                            .queue
                            .visible_ids()
                            .iter()
                            .position(|entry| *entry == ids[0])
                            .unwrap_or_default();
                        self.cursor.visual = None;
                        playback.remove_entries(&ids);
                        self.reconcile_queue_cursor();
                    }
                }
                Command::Move if playback.permits(&Action::Move { id, before: None }) => {
                    let pending = playback.queue.pending_ids();
                    if let Some(ids) = self.cursor.selected_entries(pending)
                        && let Some(edit) = Reorder::start(pending, ids, self.gam.active())
                    {
                        self.cursor.moving = Some(edit);
                        self.cursor.visual = None;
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
    fn reverse_selection_preserves_display_order_and_rejects_stale_ids() {
        let ids = [3, 8, 5, 2];
        let visual = Visual::Queue {
            anchor: 5,
            pending: ids.into(),
            gam: false,
        };
        assert_eq!(selection(&ids, 3, Some(&visual)), Some(&ids[..3]));
        assert_eq!(selection(&ids, 2, Some(&visual)), Some(&ids[2..]));
        assert_eq!(selection(&ids, 8, None), Some(&ids[1..2]));
        assert_eq!(selection(&[3, 5, 2], 3, Some(&visual)), None);
        assert_eq!(selection(&ids, 1, Some(&visual)), None);
    }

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
