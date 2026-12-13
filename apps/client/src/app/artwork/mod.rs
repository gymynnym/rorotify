mod requests;

use super::{Client, Overlay, components};
use crate::appearance::ui_size;
use crate::{
    config::Artwork,
    integration::artwork::{self, ArtworkCommand, ArtworkEvent, ArtworkMips, MB},
};
use gpui::{AnyElement, App, Context, Global, ObjectFit, StyledImage, img, prelude::*};
use gpui_kit::component::ActiveTheme;
pub(super) use requests::Requests;
use rust_i18n::t;
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
pub(super) enum Region {
    Library,
    Playback,
}

struct Entry {
    mips: ArtworkMips,
    size: u64,
    arrived: Option<Instant>,
    used: Instant,
    expires: u64,
    validate: bool,
    reusable: bool,
}

struct Cache {
    config: Artwork,
    images: HashMap<String, Entry>,
    pending: HashMap<String, Arc<AtomicBool>>,
    wanted: [Requests; 2],
    commands: async_channel::Sender<ArtworkCommand>,
    generation: u64,
    disk_size: u64,
    clearing: bool,
    failed: bool,
}

impl Global for Cache {}

impl Cache {
    fn new(config: Artwork, commands: async_channel::Sender<ArtworkCommand>) -> Self {
        Self {
            config,
            commands,
            images: Default::default(),
            pending: Default::default(),
            wanted: Default::default(),
            generation: 0,
            disk_size: 0,
            clearing: false,
            failed: false,
        }
    }

    fn active(&self, url: &str) -> bool {
        self.wanted
            .iter()
            .any(|requests| requests.visible.contains(url))
    }

    fn size(&self) -> u64 {
        self.images
            .values()
            .filter(|e| e.reusable)
            .map(|e| e.size)
            .sum()
    }

    fn trim(&mut self) -> Vec<ArtworkMips> {
        let mut total = self.size();
        let limit = u64::from(self.config.memory_size_mb) * MB;
        let mut evictable: Vec<_> = self
            .images
            .iter()
            .filter(|(url, entry)| {
                (total > limit || !entry.reusable || !self.config.enabled) && !self.active(url)
            })
            .map(|(url, entry)| {
                (
                    entry.reusable && self.config.enabled,
                    entry.used,
                    url.clone(),
                )
            })
            .collect();
        evictable.sort_unstable();
        let mut dropped = Vec::new();
        for (retain, _, url) in evictable {
            if retain && total <= limit {
                break;
            }
            if let Some(entry) = self.images.remove(&url) {
                if entry.reusable {
                    total -= entry.size;
                }
                dropped.push(entry.mips);
            }
        }
        if total > limit {
            let mut displayed: Vec<_> = self.images.values_mut().filter(|e| e.reusable).collect();
            displayed.sort_unstable_by_key(|e| e.used);
            for entry in displayed {
                entry.reusable = false;
                total -= entry.size;
                if total <= limit {
                    break;
                }
            }
        }
        dropped
    }

    fn load(&mut self, url: &str) {
        if !self.pending.contains_key(url) {
            let wanted = Arc::new(AtomicBool::new(true));
            let _ = self
                .commands
                .try_send(ArtworkCommand::Load(url.into(), wanted.clone()));
            self.pending.insert(url.into(), wanted);
        }
    }

    fn update_pending(&self) {
        for (url, wanted) in &self.pending {
            let needed =
                self.active(url) || self.wanted.iter().any(|requests| requests.nearby(url));
            wanted.store(needed, Ordering::Relaxed);
        }
    }

    fn cancel_prefetch(&mut self) {
        for requests in &mut self.wanted {
            requests.cancel_prefetch();
        }
        self.update_pending();
    }

    fn prefetch(&mut self) {
        const MAX_PENDING: usize = 3;
        if !self.config.enabled || self.clearing || self.pending.len() >= MAX_PENDING {
            return;
        }
        let [library, playback] = &self.wanted;
        let displayed: u64 = library
            .visible
            .union(&playback.visible)
            .filter_map(|url| self.images.get(url))
            .map(|entry| entry.size)
            .sum();
        if displayed >= u64::from(self.config.memory_size_mb) * MB {
            return;
        }
        while self.pending.len() < MAX_PENDING {
            let Some(url) = self.wanted.iter_mut().find_map(Requests::next_prefetch) else {
                break;
            };
            if !self.active(&url) && !self.images.contains_key(&url) {
                self.load(&url);
            }
        }
    }

    fn request(&mut self, region: Region, mut requests: Requests) -> Vec<ArtworkMips> {
        let now = artwork::now();
        let mut dropped = Vec::new();
        for url in &requests.visible {
            if let Some(entry) = self.images.get_mut(url) {
                entry.used = Instant::now();
                if !entry.reusable || entry.expires > now {
                    continue;
                }
                if entry.validate
                    && let Some(old) = self.images.remove(url)
                {
                    dropped.push(old.mips);
                }
            }
            self.load(url);
        }
        if !self.config.enabled || self.clearing {
            requests.cancel_prefetch();
        }
        self.wanted[region as usize] = requests;
        self.update_pending();
        dropped.extend(self.trim());
        self.prefetch();
        dropped
    }

    fn apply(
        &mut self,
        events: impl IntoIterator<Item = ArtworkEvent>,
        current: Option<&str>,
    ) -> Changes {
        let mut changes = Changes::default();
        let mut needs_trim = false;
        for event in events {
            match event {
                ArtworkEvent::Skipped(url) => {
                    self.pending.remove(&url);
                    if self.active(&url) {
                        self.load(&url);
                    }
                }
                ArtworkEvent::Usage {
                    bytes,
                    cleared,
                    failed,
                } => {
                    self.disk_size = bytes;
                    self.failed = failed;
                    if cleared {
                        self.clearing = false;
                    }
                    changes.usage = true;
                }
                ArtworkEvent::Loaded {
                    generation,
                    url,
                    picture,
                    pending,
                    from_disk,
                } => {
                    if !pending {
                        self.pending.remove(&url);
                    }
                    let Some(picture) = picture else { continue };
                    let library = self.wanted[Region::Library as usize].visible.contains(&url);
                    let queue = self.wanted[Region::Playback as usize]
                        .visible
                        .contains(&url);
                    let visible = library || queue;
                    let reusable =
                        self.generation == generation && self.config.enabled && picture.reusable();
                    if !visible && !reusable {
                        if let Some(old) = self.images.remove(&url) {
                            changes.dropped.push(old.mips);
                            changes.usage = true;
                        }
                        continue;
                    }
                    changes.usage = true;
                    needs_trim = true;
                    let now = Instant::now();
                    let entry = Entry {
                        expires: picture.expires(),
                        validate: picture.requires_validation(),
                        reusable,
                        size: picture.decoded_size,
                        mips: picture.mips,
                        arrived: (visible && !from_disk && !self.images.contains_key(&url))
                            .then_some(now),
                        used: now,
                    };
                    if let Some(old) = self.images.get_mut(&url)
                        && old.mips.shares_pixels(&entry.mips)
                    {
                        old.expires = entry.expires;
                        old.validate = entry.validate;
                        old.reusable = entry.reusable;
                        continue;
                    }
                    changes.library |= library;
                    changes.queue |= queue;
                    changes.playback |= current == Some(url.as_str());
                    if let Some(old) = self.images.insert(url, entry) {
                        changes.dropped.push(old.mips);
                    }
                }
            }
        }
        if needs_trim {
            changes.dropped.extend(self.trim());
        }
        self.prefetch();
        changes
    }
}

#[derive(Default)]
struct Changes {
    dropped: Vec<ArtworkMips>,
    usage: bool,
    library: bool,
    queue: bool,
    playback: bool,
}

fn release(dropped: Vec<ArtworkMips>, cx: &mut App) {
    for mips in dropped {
        for image in mips.images() {
            cx.drop_image(image.clone(), None);
        }
    }
}

pub(super) fn init(config: Artwork, cx: &mut Context<Client>) {
    let (commands, events) = artwork::start(config);
    cx.set_global(Cache::new(config, commands));
    cx.spawn(async move |client, cx| {
        while let Ok(first) = events.recv().await {
            cx.background_executor()
                .timer(Duration::from_millis(4))
                .await;
            let batch = std::iter::once(first)
                .chain(std::iter::from_fn(|| events.try_recv().ok()))
                .take(32);
            if client
                .update(cx, |client, cx| {
                    let changes = cx
                        .global_mut::<Cache>()
                        .apply(batch, client.playback.artwork_url());
                    release(changes.dropped, cx);
                    if changes.usage && client.overlay == Overlay::Settings {
                        cx.notify();
                    } else if changes.library {
                        client.library_region.update(cx, |_, cx| cx.notify());
                    }
                    if changes.queue {
                        client.queue_region.update(cx, |_, cx| cx.notify());
                    }
                    if changes.playback {
                        client.notify_playback(cx);
                    }
                })
                .is_err()
            {
                break;
            }
        }
    })
    .detach();
}

pub(super) fn request(region: Region, requests: Requests, cx: &mut App) {
    let dropped = cx.global_mut::<Cache>().request(region, requests);
    release(dropped, cx);
}

pub(super) fn render(url: Option<&str>, edge: f32, cx: &App) -> AnyElement {
    if let Some(entry) = url.and_then(|url| cx.global::<Cache>().images.get(url)) {
        return Cover {
            mips: entry.mips.clone(),
            edge,
            arrived: entry.arrived,
        }
        .into_any_element();
    }
    components::artwork(edge, cx).into_any_element()
}

#[derive(IntoElement)]
struct Cover {
    mips: ArtworkMips,
    edge: f32,
    arrived: Option<Instant>,
}

impl gpui::RenderOnce for Cover {
    fn render(self, window: &mut gpui::Window, cx: &mut App) -> impl IntoElement {
        let logical_px = f32::from(ui_size(self.edge).to_pixels(window.rem_size()));
        let target_px = (logical_px * window.scale_factor()).ceil().max(1.) as u32;
        let cover = img(self.mips.select(target_px))
            .size(ui_size(self.edge))
            .flex_shrink_0()
            .rounded(crate::appearance::small_radius(cx.theme().radius))
            .object_fit(ObjectFit::Contain);
        let Some(arrived) = self.arrived else {
            return cover;
        };
        let tokens = cx.theme().motion_tokens();
        let elapsed = arrived.elapsed();
        if cx.reduce_motion() || elapsed >= tokens.duration_fast {
            return cover;
        }
        window.request_animation_frame();
        let fraction = elapsed.as_secs_f32() / tokens.duration_fast.as_secs_f32();
        cover.opacity(0.55 + 0.45 * tokens.easing_enter.sample(fraction))
    }
}

pub(super) fn usage(cx: &App) -> (String, bool) {
    let cache = cx.global::<Cache>();
    let status = if cache.failed {
        t!("artwork.disk_error_suffix")
    } else {
        std::borrow::Cow::Borrowed("")
    };
    (
        t!(
            "artwork.usage",
            memory = format!("{:.1}", cache.size() as f64 / MB as f64),
            disk = format!("{:.1}", cache.disk_size as f64 / MB as f64),
            status = status
        )
        .into_owned(),
        cache.clearing,
    )
}

pub(super) fn configure(config: Artwork, cx: &mut App) {
    let cache = cx.global_mut::<Cache>();
    if config == cache.config {
        return;
    }
    if !config.enabled {
        cache.generation += 1;
        cache.cancel_prefetch();
        for entry in cache.images.values_mut() {
            entry.reusable = false;
        }
    }
    cache.config = config;
    let _ = cache.commands.try_send(ArtworkCommand::Configure(config));
    let dropped = cache.trim();
    release(dropped, cx);
}

pub(super) fn clear(cx: &mut App) {
    let cache = cx.global_mut::<Cache>();
    cache.generation += 1;
    cache.clearing = true;
    cache.cancel_prefetch();
    for entry in cache.images.values_mut() {
        entry.reusable = false;
    }
    let _ = cache.commands.try_send(ArtworkCommand::Clear);
    let dropped = cache.trim();
    release(dropped, cx);
}

#[cfg(test)]
mod tests;
