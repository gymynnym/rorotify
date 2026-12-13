use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    thread,
};

use async_channel::{Receiver, Sender};

use super::{CatalogEvent, Location};
use crate::integration::{credentials::Credentials, spotify::Spotify};

struct Request {
    id: u64,
    location: Location,
}

pub(super) struct CollectionWorker {
    requests: Sender<Request>,
    pending: Receiver<Request>,
    active: Arc<AtomicU64>,
}

impl CollectionWorker {
    pub fn start(events: Sender<CatalogEvent>) -> Self {
        let (requests, pending) = async_channel::bounded::<Request>(1);
        let receiver = pending.clone();
        let active = Arc::new(AtomicU64::new(0));
        let current = active.clone();
        thread::spawn(move || {
            let mut api = None;
            while let Ok(request) = receiver.recv_blocking() {
                let cancelled =
                    || current.load(Ordering::Relaxed) != request.id || events.is_closed();
                if cancelled() {
                    continue;
                }
                let result = (|| -> anyhow::Result<_> {
                    if api.is_none() {
                        api = Some(Spotify::new(Credentials::load()?)?);
                    }
                    api.as_mut()
                        .unwrap()
                        .collection(&request.location, cancelled)
                })()
                .map_err(|error| error.to_string());
                if !cancelled()
                    && events
                        .send_blocking(CatalogEvent::CollectionLoaded {
                            id: request.id,
                            result,
                        })
                        .is_err()
                {
                    break;
                }
            }
        });
        Self {
            requests,
            pending,
            active,
        }
    }

    pub fn load(&self, id: u64, location: Location) -> bool {
        self.cancel();
        self.active.store(id, Ordering::Relaxed);
        self.requests.try_send(Request { id, location }).is_ok()
    }

    pub fn cancel(&self) {
        self.active.store(0, Ordering::Relaxed);
        let _ = self.pending.try_recv();
    }
}

impl Drop for CollectionWorker {
    fn drop(&mut self) {
        self.cancel();
        self.requests.close();
    }
}
