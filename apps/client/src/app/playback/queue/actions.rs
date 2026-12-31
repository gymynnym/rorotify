use super::{EntryId, Queue, QueueEntry};
use crate::{app::playback::Playback, integration::playback::PlaybackCommand};
use rorotify_core::Track;
use rorotify_gam::state::Action;
use rust_i18n::t;

impl Playback {
    pub(in crate::app::playback) fn transition(
        &mut self,
        change: impl FnOnce(&mut Queue) -> Option<QueueEntry>,
    ) {
        if let Err(error) = self.transition_result(|queue| Ok(change(queue))) {
            self.error = Some(error.to_string());
        }
    }

    fn transition_result(
        &mut self,
        change: impl FnOnce(&mut Queue) -> anyhow::Result<Option<QueueEntry>>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(!self.busy, "{}", t!("playback.error.busy"));
        let backup = self.queue.clone();
        let entry = match change(&mut self.queue) {
            Ok(entry) => entry,
            Err(error) => {
                self.queue = backup;
                return Err(error);
            }
        };
        if let Some(entry) = entry {
            if self.gam.is_none()
                && let Some(device_id) = self.external_device_id()
            {
                let uris = self.external_playback_uris(Some(&entry.track));
                let command = PlaybackCommand::PlayExternal {
                    device_id,
                    uris,
                    position_ms: 0,
                };
                if let Some(id) = self.dispatch(command) {
                    self.transition_backup = Some((id, backup));
                    self.active_session_id = None;
                    self.deferred_end = None;
                } else {
                    self.queue = backup;
                    anyhow::bail!(
                        self.error
                            .clone()
                            .unwrap_or_else(
                                || t!("playback.error.play_request_failed").into_owned()
                            )
                    );
                }
            } else if let Some(id) = self.dispatch(PlaybackCommand::StartTrack(entry.track)) {
                self.transition_backup = Some((id, backup));
                self.active_session_id = Some(id);
            } else {
                self.queue = backup;
                anyhow::bail!(
                    self.error
                        .clone()
                        .unwrap_or_else(|| t!("playback.error.play_request_failed").into_owned())
                );
            }
        } else {
            self.queue_store.save(&self.queue);
            if self.active_session_id.take().is_some() {
                self.dispatch(PlaybackCommand::StopTrack);
            }
        }
        Ok(())
    }

    pub(in crate::app) fn queue_available(&self) -> bool {
        self.permits(&Action::Append { tracks: Vec::new() })
    }

    pub(in crate::app) fn play_now_available(&self) -> bool {
        self.permits(&Action::PlayNow {
            track: Default::default(),
        })
    }

    pub(in crate::app) fn enqueue_tracks(&mut self, tracks: Vec<Track>) -> anyhow::Result<usize> {
        self.add_tracks(tracks, false)
    }

    pub(in crate::app) fn enqueue_next(&mut self, tracks: Vec<Track>) -> anyhow::Result<usize> {
        self.add_tracks(tracks, true)
    }

    fn add_tracks(&mut self, tracks: Vec<Track>, next: bool) -> anyhow::Result<usize> {
        let count = tracks.len();
        anyhow::ensure!(count > 0, "{}", t!("playback.error.no_tracks_to_enqueue"));
        if self.gam.is_some() {
            self.request_gam(if next {
                Action::EnqueueNext { tracks }
            } else {
                Action::Append { tracks }
            })?;
            return Ok(count);
        }
        anyhow::ensure!(
            self.transition_backup.is_none(),
            "{}",
            t!("playback.error.transitioning")
        );
        let previous = self.queue.clone();
        if next {
            self.queue.enqueue_next(tracks)?;
        } else {
            self.queue.append(tracks)?;
        }
        self.record_queue_edit(previous);
        Ok(count)
    }

    pub(in crate::app::playback) fn record_queue_edit(&mut self, previous: Queue) {
        const HISTORY_LIMIT: usize = 32;
        if self.queue_history.len() >= HISTORY_LIMIT {
            self.queue_history.pop_front();
        }
        self.queue_history.push_back(previous);
        self.queue_store.save(&self.queue);
    }

    pub(super) fn undo_queue_edit(&mut self) {
        if self.gam.is_some() || !self.queue_edit_available() {
            return;
        }
        if let Some(previous) = self.queue_history.pop_back() {
            if self.queue.undo_edit(previous) {
                self.queue_store.save(&self.queue);
            } else {
                self.queue_history.clear();
            }
        }
    }

    pub(in crate::app) fn play_track(&mut self, track: Track) -> anyhow::Result<()> {
        if self.gam.is_some() {
            return self.request_gam(Action::PlayNow { track });
        }
        self.transition_result(|queue| queue.play_now(track).map(Some))
    }

    pub(in crate::app) fn play_tracks(&mut self, tracks: Vec<Track>) -> anyhow::Result<()> {
        if self.gam.is_some() {
            return self.request_gam(Action::Replace { tracks });
        }
        self.transition_result(|queue| queue.replace(tracks).map(Some))
    }

    pub(in crate::app::playback) fn play_entry(&mut self, id: EntryId) {
        if self.gam.is_some() {
            if let Err(error) = self.request_gam(Action::Select { id }) {
                self.error = Some(error.to_string());
            }
            return;
        }
        if self.queue.entry(id).is_none() {
            return;
        }
        self.transition(|queue| queue.select(id));
    }

    pub(in crate::app::playback) fn remove_entry(&mut self, id: EntryId) {
        self.remove_entries(&[id]);
    }

    pub(super) fn remove_entries(&mut self, ids: &[EntryId]) {
        let action = match ids {
            [id] => Action::Remove { id: *id },
            _ => Action::RemoveBlock { ids: ids.to_vec() },
        };
        self.edit_queue(action, |queue| queue.remove_block(ids));
    }

    pub(in crate::app::playback) fn move_entry(&mut self, id: EntryId, before: Option<EntryId>) {
        self.move_entries(&[id], before);
    }

    pub(super) fn move_entries(&mut self, ids: &[EntryId], before: Option<EntryId>) {
        let action = match ids {
            [id] => Action::Move { id: *id, before },
            _ => Action::MoveBlock {
                ids: ids.to_vec(),
                before,
            },
        };
        self.edit_queue(action, |queue| queue.move_block(ids, before));
    }

    pub(in crate::app::playback) fn clear_queue(&mut self) {
        self.edit_queue(Action::Clear, |queue| {
            if queue.pending_ids().is_empty() {
                return false;
            }
            queue.clear();
            true
        });
    }

    fn edit_queue(&mut self, action: Action, change: impl FnOnce(&mut Queue) -> bool) {
        if self.gam.is_some() {
            if let Err(error) = self.request_gam(action) {
                self.error = Some(error.to_string());
            }
        } else if self.queue_edit_available() {
            let previous = self.queue.clone();
            if change(&mut self.queue) {
                self.record_queue_edit(previous);
            }
        }
    }

    fn queue_edit_available(&mut self) -> bool {
        if self.transition_backup.is_none() {
            return true;
        }
        self.error = Some(t!("playback.error.transitioning").into_owned());
        false
    }
}
