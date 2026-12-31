use crate::crypto::valid_id;
use anyhow::{Context, Result, ensure};
use rorotify_core::{EntryId, Queue, RepeatMode, Track};
use rust_i18n::t;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub username: String,
    pub avatar: Option<String>,
}
impl Profile {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            valid_id(&self.id) && !self.username.trim().is_empty() && self.username.len() <= 256,
            "{}",
            t!("gam.state.check_profile")
        );
        if let Some(avatar) = &self.avatar {
            ensure!(
                avatar.len() <= 512 * 1024,
                "{}",
                t!("gam.state.avatar_too_large")
            );
            ensure!(
                avatar.starts_with("data:image/png;base64,")
                    || avatar.starts_with("data:image/jpeg;base64,")
                    || (avatar.starts_with("https://") && url::Url::parse(avatar).is_ok()),
                "{}",
                t!("gam.state.check_avatar_format")
            );
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Permissions {
    pub add: bool,
    pub remove: bool,
    pub reorder: bool,
    pub shuffle: bool,
    pub play: bool,
    pub pause: bool,
    pub skip: bool,
    pub seek: bool,
    pub repeat: bool,
}
impl Default for Permissions {
    fn default() -> Self {
        Self::all()
    }
}
impl Permissions {
    pub fn none() -> Self {
        Self {
            add: false,
            remove: false,
            reorder: false,
            shuffle: false,
            play: false,
            pause: false,
            skip: false,
            seek: false,
            repeat: false,
        }
    }

    pub fn all() -> Self {
        Self {
            add: true,
            remove: true,
            reorder: true,
            shuffle: true,
            play: true,
            pause: true,
            skip: true,
            seek: true,
            repeat: true,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    Append {
        tracks: Vec<Track>,
    },
    EnqueueNext {
        tracks: Vec<Track>,
    },
    RemoveBlock {
        ids: Vec<EntryId>,
    },
    MoveBlock {
        ids: Vec<EntryId>,
        before: Option<EntryId>,
    },
    PlayNow {
        track: Track,
    },
    Replace {
        tracks: Vec<Track>,
    },
    Remove {
        id: EntryId,
    },
    Clear,
    Move {
        id: EntryId,
        before: Option<EntryId>,
    },
    Shuffle {
        enabled: bool,
    },
    Repeat {
        mode: RepeatMode,
    },
    Play,
    Pause,
    Next,
    Previous,
    Select {
        id: EntryId,
    },
    Seek {
        position_ms: u64,
    },
    SetPermissions {
        id: String,
        permissions: Permissions,
    },
    SetProfile {
        profile: Profile,
    },
    Ended {
        id: EntryId,
    },
}
impl Action {
    pub fn allowed(&self, permissions: Permissions, host: bool) -> bool {
        if host {
            return true;
        }
        match self {
            Self::Append { .. } | Self::EnqueueNext { .. } => permissions.add,
            Self::PlayNow { .. } => permissions.add && permissions.play && permissions.skip,
            Self::Replace { .. } => {
                permissions.add && permissions.remove && permissions.play && permissions.skip
            }
            Self::Remove { .. } | Self::RemoveBlock { .. } | Self::Clear => permissions.remove,
            Self::Move { .. } | Self::MoveBlock { .. } => permissions.reorder,
            Self::Shuffle { .. } => permissions.shuffle,
            Self::Repeat { .. } => permissions.repeat,
            Self::Play => permissions.play,
            Self::Pause => permissions.pause,
            Self::Next | Self::Previous | Self::Select { .. } => permissions.skip,
            Self::Seek { .. } => permissions.seek,
            Self::SetPermissions { .. } | Self::Ended { .. } => host,
            Self::SetProfile { .. } => true,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SharedState {
    pub queue: Queue,
    pub playing: bool,
    pub position_ms: u64,
    pub profiles: BTreeMap<String, Profile>,
    pub permissions: BTreeMap<String, Permissions>,
    #[serde(default)]
    pub default_permissions: Permissions,
    pub completed: VecDeque<String>,
}
impl SharedState {
    pub fn validate(&mut self, members: &[String]) -> Result<()> {
        self.queue.reindex();
        self.queue.validate()?;
        ensure!(
            self.profiles.len() <= 5 && self.permissions.len() <= 5 && self.completed.len() <= 128,
            "{}",
            t!("gam.state.state_limit_exceeded")
        );
        for (id, profile) in &self.profiles {
            ensure!(
                id == &profile.id && members.contains(id),
                "{}",
                t!("gam.state.member_list_mismatch")
            );
            profile.validate()?;
        }
        ensure!(
            self.permissions.keys().all(|id| members.contains(id)),
            "{}",
            t!("gam.state.permission_list_mismatch")
        );
        Ok(())
    }
    pub fn apply(&mut self, actor: &str, host: &str, request: &str, action: &Action) -> Result<()> {
        ensure!(valid_id(request), "{}", t!("gam.state.invalid_request_id"));
        ensure!(
            !self.completed.iter().any(|id| id == request),
            "{}",
            t!("gam.state.request_already_completed")
        );
        let is_host = actor == host;
        let permissions = if is_host {
            Permissions::all()
        } else {
            self.permissions
                .get(actor)
                .copied()
                .unwrap_or(self.default_permissions)
        };
        ensure!(
            action.allowed(permissions, is_host),
            "{}",
            t!("gam.state.no_permission")
        );
        match action {
            Action::Append { tracks } | Action::EnqueueNext { tracks } => {
                ensure!(
                    !tracks.is_empty() && tracks.len() <= 4096,
                    "{}",
                    t!("gam.state.check_track_list")
                );
                if matches!(action, Action::EnqueueNext { .. }) {
                    self.queue.enqueue_next(tracks.clone())?;
                } else {
                    self.queue.append(tracks.clone())?;
                }
            }
            Action::RemoveBlock { ids } => {
                ensure!(
                    self.queue.remove_block(ids),
                    "{}",
                    t!("gam.state.no_track_to_remove")
                );
            }
            Action::MoveBlock { ids, before } => {
                ensure!(
                    self.queue.move_block(ids, *before),
                    "{}",
                    t!("gam.state.cannot_reorder")
                );
            }
            Action::PlayNow { track } => {
                self.queue.play_now(track.clone())?;
                self.position_ms = 0;
                self.playing = true;
            }
            Action::Replace { tracks } => {
                ensure!(
                    tracks.len() <= 4096,
                    "{}",
                    t!("gam.state.track_list_too_large")
                );
                self.queue.replace(tracks.clone())?;
                self.position_ms = 0;
                self.playing = true;
            }
            Action::Remove { id } => {
                ensure!(
                    self.queue.remove_block(&[*id]),
                    "{}",
                    t!("gam.state.no_track_to_remove")
                );
            }
            Action::Clear => self.queue.clear(),
            Action::Move { id, before } => {
                ensure!(
                    self.queue.move_before(*id, *before),
                    "{}",
                    t!("gam.state.cannot_reorder")
                );
            }
            Action::Shuffle { enabled } => self.queue.set_shuffle(*enabled),
            Action::Repeat { mode } => self.queue.set_repeat(*mode),
            Action::Play => {
                ensure!(
                    self.queue.start().is_some(),
                    "{}",
                    t!("gam.state.queue_empty")
                );
                self.playing = true;
            }
            Action::Pause => self.playing = false,
            Action::Next => {
                ensure!(
                    self.queue.can_advance(),
                    "{}",
                    t!("gam.state.track_not_found")
                );
                self.queue.advance(false);
                self.position_ms = 0;
            }
            Action::Previous => {
                ensure!(
                    self.queue.previous(self.position_ms).is_some(),
                    "{}",
                    t!("gam.state.track_not_found")
                );
                self.position_ms = 0;
            }
            Action::Select { id } => {
                ensure!(
                    self.queue.select(*id).is_some(),
                    "{}",
                    t!("gam.state.track_not_found")
                );
                self.position_ms = 0;
            }
            Action::Seek { position_ms } => {
                let entry = self
                    .queue
                    .current()
                    .with_context(|| t!("gam.state.no_current_track"))?;
                ensure!(
                    *position_ms < entry.track.duration_ms,
                    "{}",
                    t!("gam.state.check_position")
                );
                self.position_ms = *position_ms;
            }
            Action::SetPermissions { id, permissions } => {
                ensure!(
                    self.permissions.contains_key(id),
                    "{}",
                    t!("gam.state.member_not_found")
                );
                self.permissions.insert(id.clone(), *permissions);
            }
            Action::SetProfile { profile } => {
                ensure!(
                    profile.id == actor,
                    "{}",
                    t!("gam.state.cannot_edit_other_profile")
                );
                profile.validate()?;
                self.profiles.insert(actor.into(), profile.clone());
            }
            Action::Ended { id } => {
                ensure!(
                    self.queue.current().is_some_and(|entry| entry.id == *id),
                    "{}",
                    t!("gam.state.ended_track_mismatch")
                );
                self.playing = self.queue.advance(true).is_some();
                self.position_ms = 0;
            }
        }
        self.queue.validate()?;
        self.completed.push_back(request.to_owned());
        if self.completed.len() > 128 {
            self.completed.pop_front();
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::identifier;

    #[test]
    fn shared_block_edits_check_permissions_and_preserve_playback() {
        let host = identifier();
        let member = identifier();
        let mut state = SharedState::default();
        let track = Track {
            uri: "spotify:track:aaaaaaaaaaaaaaaaaaaaaa".into(),
            ..Default::default()
        };
        state
            .queue
            .append(vec![track.clone(), track.clone()])
            .unwrap();
        state.queue.start();
        state.position_ms = 123;
        state.default_permissions = Permissions::none();
        let actions = [
            (
                Action::EnqueueNext {
                    tracks: vec![track.clone(), track],
                },
                Permissions {
                    add: true,
                    ..Permissions::none()
                },
                vec![2, 3, 1],
            ),
            (
                Action::MoveBlock {
                    ids: vec![2, 3],
                    before: None,
                },
                Permissions {
                    reorder: true,
                    ..Permissions::none()
                },
                vec![1, 2, 3],
            ),
            (
                Action::RemoveBlock { ids: vec![2, 3] },
                Permissions {
                    remove: true,
                    ..Permissions::none()
                },
                vec![1],
            ),
        ];
        for (action, permissions, expected) in actions {
            let before = state.clone();
            assert!(state.apply(&member, &host, &identifier(), &action).is_err());
            assert_eq!(state, before);
            state.permissions.insert(member.clone(), permissions);
            state.apply(&member, &host, &identifier(), &action).unwrap();
            assert_eq!(state.queue.pending_ids(), expected);
            assert!(!state.playing);
            assert_eq!(state.position_ms, 123);
            assert_eq!(state.queue.current().unwrap().id, 0);
        }
    }

    #[test]
    fn host_completion_rotates_the_shared_queue_exactly_once() {
        let host = identifier();
        let mut state = SharedState::default();
        let track = Track {
            uri: "spotify:track:aaaaaaaaaaaaaaaaaaaaaa".into(),
            ..Default::default()
        };
        let first = state.queue.push(track.clone()).unwrap();
        let second = state.queue.push(track).unwrap();
        state.queue.start();
        state.queue.set_repeat(RepeatMode::Context);
        state.position_ms = 900;
        let ended = Action::Ended { id: first };
        state.apply(&host, &host, &identifier(), &ended).unwrap();
        assert_eq!(state.queue.visible_ids(), [second, first]);
        assert!(state.playing);
        assert_eq!(state.position_ms, 0);
        assert!(state.apply(&host, &host, &identifier(), &ended).is_err());
        assert_eq!(state.queue.visible_ids(), [second, first]);
    }

    #[test]
    fn skipping_changes_the_item_without_changing_playback_intent() {
        let host = identifier();
        let member = identifier();
        let track = Track {
            uri: "spotify:track:aaaaaaaaaaaaaaaaaaaaaa".into(),
            duration_ms: 180_000,
            ..Default::default()
        };
        for playing in [false, true] {
            let mut state = SharedState::default();
            let first = state.queue.push(track.clone()).unwrap();
            let second = state.queue.push(track.clone()).unwrap();
            state.queue.start();
            state.playing = playing;
            state.permissions.insert(
                member.clone(),
                Permissions {
                    skip: true,
                    ..Permissions::none()
                },
            );
            for (action, expected) in [
                (Action::Next, second),
                (Action::Previous, first),
                (Action::Select { id: second }, second),
            ] {
                state.position_ms = 500;
                state.apply(&member, &host, &identifier(), &action).unwrap();
                assert_eq!(state.queue.current().unwrap().id, expected);
                assert_eq!(state.position_ms, 0);
                assert_eq!(state.playing, playing);
            }
            let before = state.clone();
            for action in [Action::Play, Action::Pause, Action::Next] {
                assert!(state.apply(&member, &host, &identifier(), &action).is_err());
                assert_eq!(state, before);
            }
            state
                .apply(&host, &host, &identifier(), &Action::Play)
                .unwrap();
            assert!(state.playing);
            assert_eq!(state.queue.current().unwrap().id, second);
        }
    }

    #[test]
    fn permissions_and_duplicate_requests_are_enforced_before_mutation() {
        let host = identifier();
        let member = identifier();
        let request = identifier();
        let mut state = SharedState {
            default_permissions: Permissions {
                add: true,
                ..Permissions::none()
            },
            ..Default::default()
        };
        assert!(
            state
                .apply(&member, &host, &request, &Action::Pause)
                .is_err()
        );
        let track = Track {
            uri: "spotify:track:aaaaaaaaaaaaaaaaaaaaaa".into(),
            ..Default::default()
        };
        state
            .apply(
                &member,
                &host,
                &request,
                &Action::Append {
                    tracks: vec![track],
                },
            )
            .unwrap();
        assert!(
            state
                .apply(&member, &host, &request, &Action::Clear)
                .is_err()
        );
        state
            .apply(&host, &host, &identifier(), &Action::Play)
            .unwrap();
        assert!(state.playing);
        assert!(
            !Action::PlayNow {
                track: Track::default()
            }
            .allowed(
                Permissions {
                    add: true,
                    play: true,
                    ..Permissions::none()
                },
                false
            )
        );
    }

    #[test]
    fn default_permissions_govern_members_without_explicit_entry() {
        let host = identifier();
        let member = identifier();
        let mut state = SharedState {
            default_permissions: Permissions {
                pause: true,
                ..Permissions::none()
            },
            ..Default::default()
        };
        state.playing = true;
        state
            .apply(&member, &host, &identifier(), &Action::Pause)
            .unwrap();
        assert!(!state.playing);
        assert!(
            state
                .apply(
                    &member,
                    &host,
                    &identifier(),
                    &Action::Append {
                        tracks: vec![Track {
                            uri: "spotify:track:aaaaaaaaaaaaaaaaaaaaaa".into(),
                            ..Default::default()
                        }],
                    },
                )
                .is_err()
        );
        let serialized = serde_json::to_string(&state).unwrap();
        let restored: SharedState = serde_json::from_str(&serialized).unwrap();
        assert_eq!(restored.default_permissions, state.default_permissions);
    }
}
