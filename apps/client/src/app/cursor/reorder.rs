use crate::config::keybindings::Command;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) struct Reorder {
    pub ids: Arc<[u64]>,
    pub before: Option<u64>,
    pub gam: bool,
    source: usize,
    slot: usize,
}

impl Reorder {
    pub fn start(pending: &[u64], ids: &[u64], gam: bool) -> Option<Self> {
        let first = ids.first()?;
        let index = pending.iter().position(|entry| entry == first)?;
        if ids.len() == pending.len() || !pending[index..].starts_with(ids) {
            return None;
        }
        Some(Self {
            ids: ids.into(),
            before: pending.get(index + ids.len()).copied(),
            gam,
            source: index,
            slot: index,
        })
    }

    pub fn sync(&mut self, pending: &[u64], gam: bool) -> bool {
        if self.gam != gam || pending.is_empty() {
            return false;
        }
        if pending.get(self.source) != Some(&self.ids[0]) {
            let Some(index) = pending.iter().position(|id| *id == self.ids[0]) else {
                return false;
            };
            self.source = index;
        }
        if !pending[self.source..].starts_with(&self.ids) {
            return false;
        }
        if let Some(before) = self.before {
            if pending.get(self.anchor()) != Some(&before) {
                let Some(index) = pending.iter().position(|id| *id == before) else {
                    return false;
                };
                self.slot = if index > self.source {
                    index - self.ids.len()
                } else {
                    index
                };
            }
        } else {
            self.slot = pending.len() - self.ids.len();
        }
        true
    }

    pub fn changed(&self) -> bool {
        self.source != self.slot
    }

    pub fn anchor(&self) -> usize {
        self.slot
            + if self.slot >= self.source {
                self.ids.len()
            } else {
                0
            }
    }

    pub fn shift(&mut self, pending: &[u64], command: Command, rows: usize) {
        use Command::*;
        let end = pending.len().saturating_sub(self.ids.len());
        self.slot = match command {
            First => 0,
            Last => end,
            Up | Left | Previous => self.slot.saturating_sub(1),
            Down | Right | Next => (self.slot + 1).min(end),
            PageUp => self.slot.saturating_sub(rows),
            PageDown => self.slot.saturating_add(rows).min(end),
            _ => return,
        };
        self.before = pending.get(self.anchor()).copied();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_a_block_skips_its_own_slots_and_rejects_a_split_block() {
        let ids = [4, 1, 6, 7, 3];
        let mut edit = Reorder::start(&ids, &[1, 6], false).unwrap();
        assert_eq!(edit.before, Some(7));
        edit.shift(&ids, Command::Down, 1);
        assert_eq!(edit.before, Some(3));
        edit.shift(&ids, Command::Up, 1);
        assert!(!edit.changed());
        edit.shift(&ids, Command::First, 1);
        assert_eq!(edit.before, Some(4));
        assert!(!edit.sync(&[4, 1, 7, 6, 3], false));
        assert!(Reorder::start(&ids, &ids, false).is_none());
    }

    #[test]
    fn movement_keeps_stable_ids_without_modifying_the_queue() {
        let ids = [27, 3, 91, 2];
        let mut edit = Reorder::start(&ids, &[3], true).unwrap();
        assert_eq!(edit.before, Some(91));
        edit.shift(&ids, Command::Down, 2);
        assert_eq!(edit.before, Some(2));
        edit.shift(&ids, Command::PageUp, 2);
        assert_eq!(edit.before, Some(27));
        assert!(!edit.sync(&[3, 91, 2], true));
        edit.shift(&ids, Command::Last, 2);
        assert_eq!(edit.before, None);
        assert!(!edit.sync(&[27, 91, 2], true));
        assert!(!edit.sync(&ids, false));
        assert!(edit.sync(&[27, 2, 3, 91], true));
        assert!(Reorder::start(&ids, &[1], true).is_none());
    }
}
