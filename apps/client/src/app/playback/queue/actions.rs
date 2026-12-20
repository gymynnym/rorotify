use super::{EntryId, Queue, QueueEntry};
use crate::{app::playback::Playback, integration::playback::PlaybackCommand};
use rorotify_core::Track;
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
        self.permits(&rorotify_gam::state::Action::Append { tracks: Vec::new() })
    }

    pub(in crate::app) fn play_now_available(&self) -> bool {
        self.permits(&rorotify_gam::state::Action::PlayNow {
            track: Default::default(),
        })
    }

    pub(in crate::app) fn enqueue_tracks(&mut self, tracks: Vec<Track>) -> anyhow::Result<usize> {
        if self.gam.is_some() {
            let count = tracks.len();
            self.request_gam(rorotify_gam::state::Action::Append { tracks })?;
            return Ok(count);
        }
        anyhow::ensure!(
            self.transition_backup.is_none(),
            "{}",
            t!("playback.error.transitioning")
        );
        anyhow::ensure!(
            !tracks.is_empty(),
            "{}",
            t!("playback.error.no_tracks_to_enqueue")
        );
        let count = self.queue.append(tracks)?;
        self.queue_store.save(&self.queue);
        Ok(count)
    }

    pub(in crate::app) fn play_track(&mut self, track: Track) -> anyhow::Result<()> {
        if self.gam.is_some() {
            return self.request_gam(rorotify_gam::state::Action::PlayNow { track });
        }
        self.transition_result(|queue| queue.play_now(track).map(Some))
    }

    pub(in crate::app) fn play_tracks(&mut self, tracks: Vec<Track>) -> anyhow::Result<()> {
        if self.gam.is_some() {
            return self.request_gam(rorotify_gam::state::Action::Replace { tracks });
        }
        self.transition_result(|queue| queue.replace(tracks).map(Some))
    }

    pub(in crate::app::playback) fn play_entry(&mut self, id: EntryId) {
        if self.gam.is_some() {
            if let Err(error) = self.request_gam(rorotify_gam::state::Action::Select { id }) {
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
        if self.gam.is_some() {
            if let Err(error) = self.request_gam(rorotify_gam::state::Action::Remove { id }) {
                self.error = Some(error.to_string());
            }
            return;
        }
        if self.queue_edit_available() && self.queue.remove(id) {
            self.queue_store.save(&self.queue);
        }
    }

    pub(in crate::app::playback) fn move_entry(&mut self, id: EntryId, before: Option<EntryId>) {
        if self.gam.is_some() {
            if let Err(error) = self.request_gam(rorotify_gam::state::Action::Move { id, before }) {
                self.error = Some(error.to_string());
            }
            return;
        }
        if self.queue_edit_available() && self.queue.move_before(id, before) {
            self.queue_store.save(&self.queue);
        }
    }

    pub(in crate::app::playback) fn clear_queue(&mut self) {
        if self.gam.is_some() {
            if let Err(error) = self.request_gam(rorotify_gam::state::Action::Clear) {
                self.error = Some(error.to_string());
            }
            return;
        }
        if self.queue_edit_available() {
            self.queue.clear();
            self.queue_store.save(&self.queue);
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
