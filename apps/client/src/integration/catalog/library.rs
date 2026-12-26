use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use async_channel::{Receiver, Sender};

use crate::integration::{credentials::Credentials, spotify::Spotify};

pub enum LibraryAction {
    CheckSaved(Vec<String>),
    SetSaved {
        uri: String,
        saved: bool,
    },
    CreatePlaylist {
        name: String,
        description: String,
        public: bool,
    },
    UpdatePlaylistDetails {
        playlist_id: String,
        name: String,
        description: String,
        public: Option<bool>,
    },
    DeletePlaylist {
        playlist_id: String,
        playlist_title: String,
    },
    AddPlaylistTrack {
        playlist_id: String,
        playlist_title: String,
        uri: String,
    },
    RemovePlaylistTrack {
        playlist_id: String,
        uri: String,
        snapshot_id: Option<String>,
    },
    ReorderPlaylistTrack {
        playlist_id: String,
        from: usize,
        to: usize,
        snapshot_id: Option<String>,
    },
    LoadPlaylists,
}

pub enum LibraryActionEvent {
    SavedChecked {
        uris: Vec<String>,
        result: Result<Vec<bool>, String>,
    },
    SavedUpdated {
        uri: String,
        saved: bool,
        result: Result<(), String>,
    },
    PlaylistCreated(Result<super::Collection, String>),
    PlaylistUpdated {
        playlist_id: String,
        name: String,
        description: Option<String>,
        public: Option<bool>,
        result: Result<(), String>,
    },
    PlaylistDeleted {
        playlist_id: String,
        playlist_title: String,
        result: Result<(), String>,
    },
    PlaylistTrackAdded {
        playlist_id: String,
        playlist_title: String,
        result: Result<Option<String>, String>,
    },
    PlaylistTrackRemoved {
        playlist_id: String,
        result: Result<Option<String>, String>,
    },
    PlaylistTrackReordered {
        playlist_id: String,
        result: Result<Option<String>, String>,
    },
    PlaylistsLoaded(Result<Vec<super::Collection>, String>),
}

pub struct LibraryWorker {
    requests: Sender<LibraryAction>,
    stop: Arc<AtomicBool>,
    invalidate: Arc<AtomicBool>,
}

impl LibraryWorker {
    pub fn start() -> (Self, Receiver<LibraryActionEvent>) {
        let (requests, pending) = async_channel::bounded::<LibraryAction>(64);
        let (events, updates) = async_channel::bounded::<LibraryActionEvent>(64);
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let invalidate = Arc::new(AtomicBool::new(false));
        let invalidated = invalidate.clone();
        thread::spawn(move || {
            let mut api: Option<Spotify> = None;
            while !stopped.load(Ordering::Relaxed) && !events.is_closed() {
                let Ok(action) = pending.recv_blocking() else {
                    break;
                };
                if invalidated.swap(false, Ordering::Relaxed) {
                    api = None;
                }
                let event = match action {
                    LibraryAction::CheckSaved(uris) => {
                        let result = ensure_api(&mut api)
                            .and_then(|spotify| spotify.library_contains(&uris))
                            .map_err(|error| error.to_string());
                        LibraryActionEvent::SavedChecked { uris, result }
                    }
                    LibraryAction::SetSaved { uri, saved } => {
                        let uris = [uri.clone()];
                        let result = ensure_api(&mut api)
                            .and_then(|spotify| {
                                if saved {
                                    spotify.save_library_items(&uris)
                                } else {
                                    spotify.remove_library_items(&uris)
                                }
                            })
                            .map_err(|error| error.to_string());
                        LibraryActionEvent::SavedUpdated { uri, saved, result }
                    }
                    LibraryAction::CreatePlaylist {
                        name,
                        description,
                        public,
                    } => {
                        let result = ensure_api(&mut api)
                            .and_then(|spotify| {
                                spotify.create_playlist(&name, &description, public)
                            })
                            .map_err(|error| error.to_string());
                        LibraryActionEvent::PlaylistCreated(result)
                    }
                    LibraryAction::UpdatePlaylistDetails {
                        playlist_id,
                        name,
                        description,
                        public,
                    } => {
                        let result = ensure_api(&mut api)
                            .and_then(|spotify| {
                                spotify.update_playlist_details(
                                    &playlist_id,
                                    &name,
                                    &description,
                                    public,
                                )
                            })
                            .map_err(|error| error.to_string());
                        let trimmed_description = description.trim();
                        LibraryActionEvent::PlaylistUpdated {
                            playlist_id,
                            name: name.trim().to_owned(),
                            description: (!trimmed_description.is_empty())
                                .then(|| trimmed_description.to_owned()),
                            public,
                            result,
                        }
                    }
                    LibraryAction::DeletePlaylist {
                        playlist_id,
                        playlist_title,
                    } => {
                        let result = ensure_api(&mut api)
                            .and_then(|spotify| spotify.delete_playlist(&playlist_id))
                            .map_err(|error| error.to_string());
                        LibraryActionEvent::PlaylistDeleted {
                            playlist_id,
                            playlist_title,
                            result,
                        }
                    }
                    LibraryAction::AddPlaylistTrack {
                        playlist_id,
                        playlist_title,
                        uri,
                    } => {
                        let uris = [uri];
                        let result = ensure_api(&mut api)
                            .and_then(|spotify| spotify.add_playlist_items(&playlist_id, &uris))
                            .map_err(|error| error.to_string());
                        LibraryActionEvent::PlaylistTrackAdded {
                            playlist_id,
                            playlist_title,
                            result,
                        }
                    }
                    LibraryAction::RemovePlaylistTrack {
                        playlist_id,
                        uri,
                        snapshot_id,
                    } => {
                        let uris = [uri];
                        let result = ensure_api(&mut api)
                            .and_then(|spotify| {
                                spotify.remove_playlist_items(
                                    &playlist_id,
                                    &uris,
                                    snapshot_id.as_deref(),
                                )
                            })
                            .map_err(|error| error.to_string());
                        LibraryActionEvent::PlaylistTrackRemoved {
                            playlist_id,
                            result,
                        }
                    }
                    LibraryAction::ReorderPlaylistTrack {
                        playlist_id,
                        from,
                        to,
                        snapshot_id,
                    } => {
                        let result = ensure_api(&mut api)
                            .and_then(|spotify| {
                                spotify.reorder_playlist_item(
                                    &playlist_id,
                                    from,
                                    to,
                                    snapshot_id.as_deref(),
                                )
                            })
                            .map_err(|error| error.to_string());
                        LibraryActionEvent::PlaylistTrackReordered {
                            playlist_id,
                            result,
                        }
                    }
                    LibraryAction::LoadPlaylists => {
                        let result = ensure_api(&mut api)
                            .and_then(load_all_playlists)
                            .map_err(|error| error.to_string());
                        LibraryActionEvent::PlaylistsLoaded(result)
                    }
                };
                if events.send_blocking(event).is_err() {
                    break;
                }
            }
        });
        (
            Self {
                requests,
                stop,
                invalidate,
            },
            updates,
        )
    }

    pub fn invalidate(&self) {
        self.invalidate.store(true, Ordering::Relaxed);
    }

    pub fn check_saved(&self, uris: Vec<String>) -> bool {
        if uris.is_empty() {
            return true;
        }
        self.requests
            .try_send(LibraryAction::CheckSaved(uris))
            .is_ok()
    }

    pub fn set_saved(&self, uri: String, saved: bool) -> bool {
        self.requests
            .try_send(LibraryAction::SetSaved { uri, saved })
            .is_ok()
    }

    pub fn create_playlist(&self, name: String, description: String, public: bool) -> bool {
        self.requests
            .try_send(LibraryAction::CreatePlaylist {
                name,
                description,
                public,
            })
            .is_ok()
    }

    pub fn update_playlist_details(
        &self,
        playlist_id: String,
        name: String,
        description: String,
        public: Option<bool>,
    ) -> bool {
        self.requests
            .try_send(LibraryAction::UpdatePlaylistDetails {
                playlist_id,
                name,
                description,
                public,
            })
            .is_ok()
    }

    pub fn delete_playlist(&self, playlist_id: String, playlist_title: String) -> bool {
        self.requests
            .try_send(LibraryAction::DeletePlaylist {
                playlist_id,
                playlist_title,
            })
            .is_ok()
    }

    pub fn add_playlist_track(
        &self,
        playlist_id: String,
        playlist_title: String,
        uri: String,
    ) -> bool {
        self.requests
            .try_send(LibraryAction::AddPlaylistTrack {
                playlist_id,
                playlist_title,
                uri,
            })
            .is_ok()
    }

    pub fn remove_playlist_track(
        &self,
        playlist_id: String,
        uri: String,
        snapshot_id: Option<String>,
    ) -> bool {
        self.requests
            .try_send(LibraryAction::RemovePlaylistTrack {
                playlist_id,
                uri,
                snapshot_id,
            })
            .is_ok()
    }

    pub fn reorder_playlist_track(
        &self,
        playlist_id: String,
        from: usize,
        to: usize,
        snapshot_id: Option<String>,
    ) -> bool {
        self.requests
            .try_send(LibraryAction::ReorderPlaylistTrack {
                playlist_id,
                from,
                to,
                snapshot_id,
            })
            .is_ok()
    }

    pub fn load_playlists(&self) -> bool {
        self.requests.try_send(LibraryAction::LoadPlaylists).is_ok()
    }
}

fn load_all_playlists(spotify: &mut Spotify) -> anyhow::Result<Vec<super::Collection>> {
    let mut playlists = Vec::new();
    let mut offset = 0;
    for _ in 0..20 {
        let page = spotify.catalog(&super::Location::Playlists, offset)?;
        for item in page.items {
            if let super::Item::Collection(collection) = item {
                playlists.push(collection);
            }
        }
        let Some(next) = page.next else {
            break;
        };
        offset = next;
    }
    Ok(playlists)
}

fn ensure_api(slot: &mut Option<Spotify>) -> anyhow::Result<&mut Spotify> {
    if slot.is_none() {
        *slot = Some(Spotify::new(Credentials::load()?)?);
    }
    Ok(slot.as_mut().unwrap())
}

impl Drop for LibraryWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.requests.close();
    }
}
