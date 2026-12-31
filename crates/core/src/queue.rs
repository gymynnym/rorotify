#[cfg(test)]
mod tests;

use anyhow::{Result, ensure};
use rand::{Rng, seq::SliceRandom};
use rust_i18n::t;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

use crate::{RepeatMode, Track};

pub type EntryId = u64;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct QueueEntry {
    pub id: EntryId,
    pub track: Track,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Queue {
    entries: Arc<Vec<Arc<QueueEntry>>>,
    #[serde(skip)]
    indices: Arc<HashMap<EntryId, usize>>,
    order: Arc<Vec<EntryId>>,
    cursor: Option<usize>,
    next_id: EntryId,
    shuffle: bool,
    repeat: RepeatMode,
    finished: bool,
}

impl Queue {
    pub fn push(&mut self, track: Track) -> Result<EntryId> {
        ensure!(
            is_playable(&track.uri),
            "{}",
            t!("queue.playable_uri_required")
        );
        let id = self.next_id;
        self.next_id = id
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("{}", t!("queue.id_generation_failed")))?;
        Arc::make_mut(&mut self.entries).push(Arc::new(QueueEntry { id, track }));
        Arc::make_mut(&mut self.indices).insert(id, self.entries.len() - 1);
        Arc::make_mut(&mut self.order).push(id);
        Ok(id)
    }

    pub fn append(&mut self, tracks: Vec<Track>) -> Result<usize> {
        ensure!(
            tracks.iter().all(|track| is_playable(&track.uri)),
            "{}",
            t!("queue.playable_uri_required")
        );
        ensure!(
            self.next_id.checked_add(tracks.len() as u64).is_some(),
            "{}",
            t!("queue.id_generation_failed")
        );
        let count = tracks.len();
        for track in tracks {
            self.push(track)?;
        }
        Ok(count)
    }

    pub fn enqueue_next(&mut self, tracks: Vec<Track>) -> Result<usize> {
        let start = self.order.len() - self.pending_ids().len();
        let insert = self
            .pending_ids()
            .iter()
            .filter_map(|id| self.indices.get(id).copied())
            .min()
            .unwrap_or(self.entries.len());
        let count = self.append(tracks)?;
        Arc::make_mut(&mut self.order)[start..].rotate_right(count);
        Arc::make_mut(&mut self.entries)[insert..].rotate_right(count);
        self.reindex();
        Ok(count)
    }

    pub fn undo_edit(&mut self, mut previous: Self) -> bool {
        if self.current().map(|entry| entry.id) != previous.current().map(|entry| entry.id) {
            return false;
        }
        if let Some(current) = self.current() {
            let index = previous.indices[&current.id];
            Arc::make_mut(&mut previous.entries)[index] =
                self.entries[self.indices[&current.id]].clone();
        }
        previous.next_id = previous.next_id.max(self.next_id);
        previous.finished = self.finished;
        previous.set_repeat(self.repeat);
        *self = previous;
        true
    }

    pub fn play_now(&mut self, track: Track) -> Result<QueueEntry> {
        let id = self.push(track)?;
        let order = Arc::make_mut(&mut self.order);
        order.pop();
        let next = self.cursor.map_or(0, |index| index + 1);
        order.insert(next, id);
        self.activate(next);
        Ok(self.current().expect("the inserted entry exists").clone())
    }

    pub fn replace(&mut self, tracks: Vec<Track>) -> Result<QueueEntry> {
        ensure!(!tracks.is_empty(), "{}", t!("queue.no_playable_tracks"));
        let mut next = Self {
            next_id: self.next_id,
            repeat: self.repeat,
            ..Default::default()
        };
        next.append(tracks)?;
        let current = next.start().expect("the replacement queue is not empty");
        next.set_shuffle(self.shuffle);
        *self = next;
        Ok(current)
    }

    pub fn current(&self) -> Option<&QueueEntry> {
        self.cursor
            .and_then(|index| self.order.get(index))
            .and_then(|id| self.entry(*id))
    }

    pub fn visible_ids(&self) -> &[EntryId] {
        self.order
            .get(self.cursor.unwrap_or(0)..)
            .unwrap_or_default()
    }

    pub fn same_visible_entries(&self, other: &Self) -> bool {
        if self.cursor.is_some() != other.cursor.is_some() {
            return false;
        }
        let same_order = self.cursor == other.cursor && Arc::ptr_eq(&self.order, &other.order);
        (same_order || self.visible_ids() == other.visible_ids())
            && (Arc::ptr_eq(&self.entries, &other.entries)
                || self
                    .visible_ids()
                    .iter()
                    .all(|id| self.entry(*id) == other.entry(*id)))
    }

    pub fn pending_ids(&self) -> &[EntryId] {
        self.visible_ids()
            .get(usize::from(self.cursor.is_some())..)
            .unwrap_or_default()
    }

    pub fn upcoming(&self) -> impl Iterator<Item = &QueueEntry> {
        self.pending_ids().iter().filter_map(|id| self.entry(*id))
    }

    pub fn entry(&self, id: EntryId) -> Option<&QueueEntry> {
        self.indices
            .get(&id)
            .and_then(|index| self.entries.get(*index))
            .map(Arc::as_ref)
    }

    pub fn start(&mut self) -> Option<QueueEntry> {
        let index = match self.cursor {
            Some(index) if !self.finished => index,
            Some(index) if index + 1 < self.order.len() => index + 1,
            _ if self.order.is_empty() => return None,
            _ => 0,
        };
        self.activate(index);
        self.current().cloned()
    }

    fn activate(&mut self, index: usize) {
        self.cursor = Some(index);
        self.finished = false;
        self.align_repeat_order();
    }

    fn align_repeat_order(&mut self) {
        if self.repeat == RepeatMode::Context
            && let Some(index) = self.cursor
            && index > 0
        {
            Arc::make_mut(&mut self.order).rotate_left(index);
            self.cursor = Some(0);
        }
    }

    pub fn select(&mut self, id: EntryId) -> Option<QueueEntry> {
        let index = self.order.iter().position(|candidate| *candidate == id)?;
        self.activate(index);
        self.current().cloned()
    }

    pub fn advance(&mut self, automatic: bool) -> Option<QueueEntry> {
        if automatic && self.repeat == RepeatMode::Track && self.current().is_some() {
            self.finished = false;
            return self.current().cloned();
        }
        let next = self.cursor.map_or(0, |index| index + 1);
        if next < self.order.len() {
            self.activate(next);
        } else if self.repeat == RepeatMode::Context && !self.order.is_empty() {
            self.activate(0);
        } else {
            self.finished = true;
            return None;
        }
        self.current().cloned()
    }

    pub fn previous(&mut self, position_ms: u64) -> Option<QueueEntry> {
        let index = self.cursor?;
        let previous = if position_ms >= 3000 {
            index
        } else if index > 0 {
            index - 1
        } else if self.repeat == RepeatMode::Context {
            self.order.len().saturating_sub(1)
        } else {
            0
        };
        self.activate(previous);
        self.current().cloned()
    }

    pub fn remove(&mut self, id: EntryId) -> bool {
        if self.current().is_some_and(|entry| entry.id == id) {
            return false;
        }
        let Some(&entry_index) = self.indices.get(&id) else {
            return false;
        };
        let Some(index) = self.order.iter().position(|candidate| *candidate == id) else {
            return false;
        };
        Arc::make_mut(&mut self.order).remove(index);
        Arc::make_mut(&mut self.entries).remove(entry_index);
        self.reindex();
        if let Some(cursor) = &mut self.cursor
            && index < *cursor
        {
            *cursor -= 1;
        }
        true
    }

    fn block_start(&self, ids: &[EntryId]) -> Option<usize> {
        if self.indices.len() != self.order.len() {
            return None;
        }
        let pending = self.pending_ids();
        let first = ids.first()?;
        let start = pending.iter().position(|id| id == first)?;
        pending[start..].starts_with(ids).then_some(start)
    }

    pub fn remove_block(&mut self, ids: &[EntryId]) -> bool {
        let Some(start) = self.block_start(ids) else {
            return false;
        };
        let index = self.order.len() - self.pending_ids().len() + start;
        Arc::make_mut(&mut self.order).drain(index..index + ids.len());
        let removed: std::collections::HashSet<_> = ids.iter().copied().collect();
        Arc::make_mut(&mut self.entries).retain(|entry| !removed.contains(&entry.id));
        self.reindex();
        true
    }

    pub fn move_before(&mut self, id: EntryId, before: Option<EntryId>) -> bool {
        self.move_block(&[id], before)
    }

    pub fn move_block(&mut self, ids: &[EntryId], before: Option<EntryId>) -> bool {
        let Some(from) = self.block_start(ids) else {
            return false;
        };
        let pending = self.pending_ids();
        let to = match before {
            Some(target) => {
                let Some(index) = pending.iter().position(|candidate| *candidate == target) else {
                    return false;
                };
                index
            }
            None => pending.len(),
        };
        if (from..=from + ids.len()).contains(&to) {
            return false;
        }
        let start = self.order.len() - pending.len();
        let pending = &mut Arc::make_mut(&mut self.order)[start..];
        if from < to {
            pending[from..to].rotate_left(ids.len());
        } else {
            pending[to..from + ids.len()].rotate_right(ids.len());
        }
        self.entries = self
            .order
            .iter()
            .map(|id| self.entries[self.indices[id]].clone())
            .collect::<Vec<_>>()
            .into();
        self.reindex();
        self.shuffle = false;
        true
    }

    pub fn clear(&mut self) {
        let current = self
            .current()
            .map(|entry| self.entries[self.indices[&entry.id]].clone());
        self.entries = Default::default();
        self.order = Default::default();
        self.cursor = None;
        if let Some(current) = current {
            Arc::make_mut(&mut self.order).push(current.id);
            Arc::make_mut(&mut self.entries).push(current);
            self.cursor = Some(0);
        }
        self.reindex();
    }

    pub fn set_shuffle(&mut self, enabled: bool) {
        self.set_shuffle_with(enabled, &mut rand::rng());
    }

    pub fn set_shuffle_with(&mut self, enabled: bool, rng: &mut impl Rng) {
        if enabled == self.shuffle {
            return;
        }
        let start = self.cursor.map_or(0, |index| index + 1);
        let pending = &mut Arc::make_mut(&mut self.order)[start..];
        if enabled {
            pending.shuffle(rng);
        } else {
            pending.sort_by_key(|id| self.indices[id]);
        }
        self.shuffle = enabled;
    }

    pub fn set_repeat(&mut self, repeat: RepeatMode) {
        self.repeat = repeat;
        self.align_repeat_order();
    }

    pub fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub fn shuffled(&self) -> bool {
        self.shuffle
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn can_advance(&self) -> bool {
        self.upcoming().next().is_some()
            || self.repeat == RepeatMode::Context && !self.order.is_empty()
    }

    pub fn update_current(&mut self, track: &Track) -> bool {
        let Some(current) = self.current() else {
            return false;
        };
        if current.track.uri != track.uri || current.track == *track {
            return false;
        }
        let index = self.indices[&current.id];
        let mut entry = current.track.clone();
        if !track.title.is_empty() {
            entry.title.clone_from(&track.title);
        }
        if !track.artist.is_empty() {
            entry.artist.clone_from(&track.artist);
        }
        if !track.album.is_empty() {
            entry.album.clone_from(&track.album);
        }
        if track.album_id.is_some() {
            entry.album_id.clone_from(&track.album_id);
        }
        if track.duration_ms > 0 {
            entry.duration_ms = track.duration_ms;
        }
        if track.artwork_url.is_some() {
            entry.artwork_url.clone_from(&track.artwork_url);
        }
        if entry == current.track {
            return false;
        }
        let updated = QueueEntry {
            id: current.id,
            track: entry,
        };
        Arc::make_mut(&mut self.entries)[index] = Arc::new(updated);
        true
    }

    pub fn restore(&mut self) -> Result<()> {
        self.validate()?;
        self.reindex();
        self.align_repeat_order();
        Ok(())
    }

    pub fn reindex(&mut self) {
        self.indices = self
            .entries
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.id, index))
            .collect::<HashMap<_, _>>()
            .into();
    }

    pub fn validate(&self) -> Result<()> {
        use std::collections::HashSet;
        let entries: HashSet<_> = self.entries.iter().map(|entry| entry.id).collect();
        let order: HashSet<_> = self.order.iter().copied().collect();
        ensure!(
            entries.len() == self.entries.len()
                && order.len() == self.order.len()
                && entries == order,
            "{}",
            t!("queue.stored_items_mismatch")
        );
        ensure!(
            self.cursor.is_none_or(|index| index < self.order.len()),
            "{}",
            t!("queue.stored_cursor_invalid")
        );
        ensure!(
            self.entries
                .iter()
                .all(|entry| entry.id < self.next_id && is_playable(&entry.track.uri)),
            "{}",
            t!("queue.stored_items_invalid")
        );
        Ok(())
    }
}

fn is_playable(uri: &str) -> bool {
    let mut parts = uri.split(':');
    matches!((parts.next(), parts.next(), parts.next(), parts.next()), (Some("spotify"), Some("track" | "episode"), Some(id), None)
        if id.len() == 22 && id.bytes().all(|byte| byte.is_ascii_alphanumeric()))
}
