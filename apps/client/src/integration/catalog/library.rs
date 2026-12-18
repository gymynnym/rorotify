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
    SetSaved { uri: String, saved: bool },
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
