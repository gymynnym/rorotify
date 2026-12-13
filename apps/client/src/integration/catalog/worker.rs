use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use async_channel::{Receiver, Sender};

use super::{CollectionTracks, Location, Page, collection};
use crate::integration::{credentials::Credentials, spotify::Spotify};

pub enum CatalogEvent {
    Filtering {
        id: u64,
        page: Page,
        scanned: usize,
        total: usize,
    },
    CollectionLoaded {
        id: u64,
        result: Result<CollectionTracks, String>,
    },
    Loaded {
        id: u64,
        result: Result<Page, String>,
    },
}

struct Request {
    id: u64,
    location: Location,
    offset: usize,
    refresh: bool,
    cancelled: Arc<AtomicBool>,
}

pub struct CatalogConnection {
    cancelled: Option<Arc<AtomicBool>>,
    collections: Option<collection::CollectionWorker>,
    events: Sender<CatalogEvent>,
    requests: Sender<Request>,
    pending: Receiver<Request>,
    stop: Arc<AtomicBool>,
    invalidate: Arc<AtomicBool>,
}

impl CatalogConnection {
    pub fn start() -> (Self, Receiver<CatalogEvent>) {
        let (requests, pending) = async_channel::bounded::<Request>(1);
        let (events, updates) = async_channel::bounded(64);
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let invalidate = Arc::new(AtomicBool::new(false));
        let invalidated = invalidate.clone();
        let receiver = pending.clone();
        let collection_events = events.clone();
        thread::spawn(move || {
            let mut api = None;
            let mut cache = super::filter::CatalogCache::default();
            while !stopped.load(Ordering::Relaxed) && !events.is_closed() {
                let Ok(request) = receiver.recv_blocking() else {
                    break;
                };
                let result = (|| -> anyhow::Result<Page> {
                    if invalidated.swap(false, Ordering::Relaxed) {
                        api = None;
                        cache = Default::default();
                    }
                    if api.is_none() {
                        api = Some(Spotify::new(Credentials::load()?)?);
                    }
                    cache.load(
                        &request.location,
                        request.offset,
                        request.refresh,
                        |location, offset| api.as_mut().unwrap().catalog(location, offset),
                        || {
                            stopped.load(Ordering::Relaxed)
                                || request.cancelled.load(Ordering::Relaxed)
                        },
                        |page, scanned, total| {
                            let _ = events.try_send(CatalogEvent::Filtering {
                                id: request.id,
                                page,
                                scanned,
                                total,
                            });
                        },
                    )
                })()
                .map_err(|error| error.to_string());
                if events
                    .send_blocking(CatalogEvent::Loaded {
                        id: request.id,
                        result,
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        (
            Self {
                cancelled: None,
                collections: None,
                events: collection_events,
                requests,
                pending,
                stop,
                invalidate,
            },
            updates,
        )
    }

    pub fn invalidate_cache(&self) {
        self.invalidate.store(true, Ordering::Relaxed);
    }

    pub fn cancel_load(&mut self) {
        if let Some(cancelled) = self.cancelled.take() {
            cancelled.store(true, Ordering::Relaxed);
        }
        let _ = self.pending.try_recv();
    }

    pub fn load(&mut self, id: u64, location: Location, offset: usize, refresh: bool) -> bool {
        self.cancel_load();
        let cancelled = Arc::new(AtomicBool::new(false));
        self.cancelled = Some(cancelled.clone());
        self.requests
            .try_send(Request {
                id,
                location,
                offset,
                refresh,
                cancelled,
            })
            .is_ok()
    }

    pub fn collection(&mut self, id: u64, location: Location) -> bool {
        self.collections
            .get_or_insert_with(|| collection::CollectionWorker::start(self.events.clone()))
            .load(id, location)
    }

    pub fn cancel_collection(&self) {
        if let Some(connection) = &self.collections {
            connection.cancel();
        }
    }
}

impl Drop for CatalogConnection {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.requests.close();
    }
}
