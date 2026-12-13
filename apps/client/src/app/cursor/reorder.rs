use crate::config::keybindings::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) struct Reorder {
    pub id: u64,
    pub before: Option<u64>,
    pub gam: bool,
    source: usize,
    slot: usize,
}

impl Reorder {
    pub fn start(pending: &[u64], id: u64, gam: bool) -> Option<Self> {
        let index = pending.iter().position(|entry| *entry == id)?;
        Some(Self {
            id,
            before: pending.get(index + 1).copied(),
            gam,
            source: index,
            slot: index,
        })
    }

    pub fn sync(&mut self, pending: &[u64], gam: bool) -> bool {
        if self.gam != gam || pending.is_empty() {
            return false;
        }
        if pending.get(self.source) != Some(&self.id) {
            let Some(index) = pending.iter().position(|id| *id == self.id) else {
                return false;
            };
            self.source = index;
        }
        if let Some(before) = self.before {
            if pending.get(self.anchor()) != Some(&before) {
                let Some(index) = pending.iter().position(|id| *id == before) else {
                    return false;
                };
                self.slot = index - usize::from(index > self.source);
            }
        } else {
            self.slot = pending.len() - 1;
        }
        true
    }

    pub fn changed(self) -> bool {
        self.source != self.slot
    }

    pub fn anchor(self) -> usize {
        self.slot + usize::from(self.slot >= self.source)
    }

    pub fn shift(&mut self, pending: &[u64], command: Command, rows: usize) {
        use Command::*;
        let end = pending.len().saturating_sub(1);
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
    fn movement_keeps_stable_ids_without_modifying_the_queue() {
        let ids = [27, 3, 91, 2];
        let mut edit = Reorder::start(&ids, 3, true).unwrap();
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
        assert!(Reorder::start(&ids, 1, true).is_none());
    }
}
