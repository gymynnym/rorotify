use rust_i18n::t;
mod disk;
mod http;
mod mips;

pub use mips::ArtworkMips;

use crate::config::Artwork;
use anyhow::{Result, ensure};
use async_channel::{Receiver, Sender};
use disk::Disk;
use http::Policy;
use image::ImageDecoder;
use std::{
    io::Cursor,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_BYTES: u64 = 4 * 1024 * 1024;
pub const MB: u64 = 1024 * 1024;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Clone)]
pub struct Picture {
    bytes: Vec<u8>,
    pub decoded_size: u64,
    pub png: bool,
    pub mips: ArtworkMips,
    policy: Policy,
}

impl Picture {
    fn decode(bytes: Vec<u8>, policy: Policy) -> Result<Self> {
        ensure!(
            bytes.len() as u64 <= MAX_BYTES,
            "{}",
            t!("integration.artwork.too_large")
        );
        let reader = image::ImageReader::new(Cursor::new(&bytes)).with_guessed_format()?;
        let format = reader.format();
        let png = format == Some(image::ImageFormat::Png);
        ensure!(
            png || format == Some(image::ImageFormat::Jpeg),
            "{}",
            t!("integration.artwork.unsupported_image")
        );
        let mut decoder = reader.into_decoder()?;
        let (w, h) = decoder.dimensions();
        let pixels = u64::from(w) * u64::from(h);
        ensure!(
            pixels <= 4096 * 4096,
            "{}",
            t!("integration.artwork.resolution_too_high")
        );
        let orientation = decoder.orientation()?;
        let mut decoded = image::DynamicImage::from_decoder(decoder)?;
        decoded.apply_orientation(orientation);
        let mips = ArtworkMips::from_image(decoded);
        let decoded_size = mips.decoded_size();
        Ok(Self {
            bytes,
            decoded_size,
            png,
            mips,
            policy,
        })
    }

    pub fn expires(&self) -> u64 {
        self.policy.expires
    }
    pub fn reusable(&self) -> bool {
        !self.policy.no_store
    }
    pub fn requires_validation(&self) -> bool {
        self.policy.validate
    }
}

#[cfg(test)]
pub(super) fn check_download(url: &str) -> Result<()> {
    http::fetch(&http::client()?, url, None).map(|_| ())
}

pub enum ArtworkCommand {
    Load(String, Arc<AtomicBool>),
    Configure(Artwork),
    Clear,
    DiskFallback {
        url: String,
        wanted: Arc<AtomicBool>,
        generation: u64,
    },
    Fetched {
        url: String,
        generation: u64,
        result: Option<Picture>,
    },
}

struct DiskJob {
    wanted: Arc<AtomicBool>,
    url: String,
    path: PathBuf,
    generation: u64,
}

struct NetJob {
    wanted: Arc<AtomicBool>,
    url: String,
    generation: u64,
    previous: Option<Picture>,
}

pub enum ArtworkEvent {
    Skipped(String),
    Loaded {
        generation: u64,
        url: String,
        picture: Option<Picture>,
        pending: bool,
        from_disk: bool,
    },
    Usage {
        bytes: u64,
        cleared: bool,
        failed: bool,
    },
}

pub fn start(config: Artwork) -> (Sender<ArtworkCommand>, Receiver<ArtworkEvent>) {
    let root = dirs::home_dir().map(|dir| dir.join(".cache/rorotify/artwork"));
    start_in(root, config, || {
        let http = http::client().ok();
        move |url, previous| http::fetch(http.as_ref()?, url, previous).ok()
    })
}

fn decode_worker_count() -> usize {
    thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(2)
        .clamp(2, 6)
}

fn start_in<F>(
    root: Option<PathBuf>,
    mut config: Artwork,
    make_fetch: impl FnOnce() -> F + Send + 'static,
) -> (Sender<ArtworkCommand>, Receiver<ArtworkEvent>)
where
    F: Fn(&str, Option<Picture>) -> Option<Picture> + Clone + Send + 'static,
{
    let (commands, requests) = async_channel::unbounded();
    let (events, updates) = async_channel::bounded(24);
    let results = commands.downgrade();
    thread::spawn(move || {
        let mut disk = Disk::open(root);
        let mut generation = 0u64;
        let active_generation = Arc::new(AtomicU64::new(0));
        let (disk_jobs, disk_queue) = async_channel::unbounded::<DiskJob>();
        let (net_jobs, net_queue) = async_channel::unbounded::<NetJob>();

        for _ in 0..decode_worker_count() {
            let disk_queue = disk_queue.clone();
            let net_jobs = net_jobs.clone();
            let results = results.clone();
            let updates = events.clone();
            let active_generation = active_generation.clone();
            thread::spawn(move || {
                while let Ok(job) = disk_queue.recv_blocking() {
                    if disk_queue.is_closed() || updates.is_closed() {
                        break;
                    }
                    if !job.wanted.load(Ordering::Relaxed) {
                        let _ = updates.send_blocking(ArtworkEvent::Skipped(job.url));
                        continue;
                    }
                    let current = || active_generation.load(Ordering::Acquire) == job.generation;
                    let picture = current()
                        .then(|| disk::read_cached_picture(&job.path).ok())
                        .flatten()
                        .filter(|_| current());
                    let Some(picture) = picture else {
                        let Some(results) = results.upgrade() else {
                            break;
                        };
                        let _ = results.try_send(ArtworkCommand::DiskFallback {
                            url: job.url,
                            wanted: job.wanted,
                            generation: job.generation,
                        });
                        continue;
                    };
                    if !job.wanted.load(Ordering::Relaxed) {
                        let _ = updates.send_blocking(ArtworkEvent::Skipped(job.url));
                        continue;
                    }
                    let fresh = picture.expires() > now();
                    let show = fresh || !picture.requires_validation();
                    let mut previous = Some(picture);
                    if show {
                        let _ = updates.send_blocking(ArtworkEvent::Loaded {
                            generation: job.generation,
                            url: job.url.clone(),
                            picture: if fresh {
                                previous.take()
                            } else {
                                previous.clone()
                            },
                            pending: !fresh,
                            from_disk: true,
                        });
                    }
                    if !fresh {
                        let _ = net_jobs.try_send(NetJob {
                            wanted: job.wanted,
                            url: job.url,
                            generation: job.generation,
                            previous,
                        });
                    }
                }
            });
        }

        let fetch = make_fetch();
        for _ in 0..4 {
            let fetch = fetch.clone();
            let net_queue = net_queue.clone();
            let results = results.clone();
            let updates = events.clone();
            thread::spawn(move || {
                while let Ok(job) = net_queue.recv_blocking() {
                    if net_queue.is_closed() || updates.is_closed() {
                        break;
                    }
                    if !job.wanted.load(Ordering::Relaxed) {
                        let _ = updates.send_blocking(ArtworkEvent::Skipped(job.url));
                        continue;
                    }
                    let result = fetch(&job.url, job.previous);
                    let Some(results) = results.upgrade() else {
                        break;
                    };
                    let _ = results.try_send(ArtworkCommand::Fetched {
                        url: job.url,
                        generation: job.generation,
                        result,
                    });
                }
            });
        }

        let usage = |disk: &Disk, cleared, failed| {
            let _ = events.send_blocking(ArtworkEvent::Usage {
                bytes: disk.size,
                cleared,
                failed,
            });
        };
        let limit = |config: Artwork| u64::from(config.disk_size_mb) * MB;
        let failed = config.enabled && disk.trim(limit(config)).is_err();
        usage(&disk, false, failed);
        while let Ok(command) = requests.recv_blocking() {
            if events.is_closed() {
                break;
            }
            match command {
                ArtworkCommand::Load(url, wanted) => {
                    if !wanted.load(Ordering::Relaxed) {
                        let _ = events.send_blocking(ArtworkEvent::Skipped(url));
                        continue;
                    }
                    if config.enabled
                        && let Some(path) = disk.lookup(&url)
                    {
                        let _ = disk_jobs.try_send(DiskJob {
                            wanted,
                            url,
                            path,
                            generation,
                        });
                        continue;
                    }
                    let _ = net_jobs.try_send(NetJob {
                        wanted,
                        url,
                        previous: None,
                        generation,
                    });
                }
                ArtworkCommand::DiskFallback {
                    url,
                    wanted,
                    generation: epoch,
                } => {
                    if epoch == generation {
                        disk.remove_url(&url);
                    }
                    if !wanted.load(Ordering::Relaxed) {
                        let _ = events.send_blocking(ArtworkEvent::Skipped(url));
                        continue;
                    }
                    let _ = net_jobs.try_send(NetJob {
                        wanted,
                        url,
                        previous: None,
                        generation: epoch,
                    });
                }
                ArtworkCommand::Fetched {
                    url,
                    generation: epoch,
                    result,
                } => {
                    if generation == epoch
                        && config.enabled
                        && let Some(picture) = &result
                    {
                        let failed = disk.save(&url, picture, limit(config)).is_err();
                        usage(&disk, false, failed);
                    }
                    let _ = events.send_blocking(ArtworkEvent::Loaded {
                        generation: epoch,
                        url,
                        picture: result,
                        pending: false,
                        from_disk: false,
                    });
                }
                ArtworkCommand::Configure(settings) => {
                    if !settings.enabled {
                        generation += 1;
                        active_generation.store(generation, Ordering::Release);
                    }
                    config = settings;
                    let failed = config.enabled && disk.trim(limit(config)).is_err();
                    usage(&disk, false, failed);
                }
                ArtworkCommand::Clear => {
                    generation += 1;
                    active_generation.store(generation, Ordering::Release);
                    let failed = disk.trim(0).is_err();
                    usage(&disk, true, failed);
                }
            }
        }
    });
    (commands, updates)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::sample;
