use super::*;
fn urls(name: &str) -> Requests {
    let mut requests = Requests::default();
    requests.include(Some(name));
    requests
}

#[test]
fn simultaneous_requests_share_one_download_and_skip_obsolete_work() {
    let (tx, rx) = async_channel::unbounded();
    let mut cache = Cache::new(Artwork::default(), tx);
    cache.request(Region::Library, urls("cover"));
    cache.request(Region::Playback, urls("cover"));
    let ArtworkCommand::Load(_, wanted) = rx.try_recv().unwrap() else {
        panic!()
    };
    assert!(rx.is_empty());
    cache.request(Region::Library, Requests::default());
    assert!(wanted.load(Ordering::Relaxed));
    cache.request(Region::Playback, Requests::default());
    assert!(!wanted.load(Ordering::Relaxed));
}

fn entry() -> Entry {
    Entry {
        mips: ArtworkMips::empty(),
        size: MB,
        arrived: None,
        used: Instant::now(),
        reusable: true,
        validate: false,
        expires: u64::MAX,
    }
}

#[test]
fn returning_to_cached_artwork_refreshes_lru_without_io() {
    let (tx, rx) = async_channel::unbounded();
    let mut cache = Cache::new(
        Artwork {
            memory_size_mb: 2,
            ..Default::default()
        },
        tx,
    );
    cache.images.insert("a".into(), entry());
    cache.images.insert(
        "b".into(),
        Entry {
            used: Instant::now() - std::time::Duration::from_secs(1),
            ..entry()
        },
    );
    cache.request(Region::Library, urls("a"));
    cache.request(Region::Library, Requests::default());
    cache.request(Region::Playback, urls("a"));
    assert!(rx.is_empty());
    cache.images.insert("c".into(), entry());
    cache.trim();
    assert!(cache.images.contains_key("a") && cache.images.contains_key("c"));
    assert!(!cache.images.contains_key("b"));
    assert_eq!(cache.size(), 2 * MB);
}

#[test]
fn images_in_use_survive_a_small_budget_but_do_not_remain_cached() {
    let (tx, _) = async_channel::unbounded();
    let mut cache = Cache::new(
        Artwork {
            memory_size_mb: 1,
            ..Default::default()
        },
        tx,
    );
    cache.images.insert(
        "large".into(),
        Entry {
            size: 2 * MB,
            ..entry()
        },
    );
    cache.request(Region::Library, urls("large"));
    assert_eq!(cache.size(), 0);
    assert!(cache.images.contains_key("large"));
    assert_eq!(cache.request(Region::Library, Requests::default()).len(), 1);
}

fn loaded(url: &str, from_disk: bool) -> ArtworkEvent {
    ArtworkEvent::Loaded {
        generation: 0,
        url: url.to_owned(),
        picture: Some(artwork::sample()),
        pending: false,
        from_disk,
    }
}

fn window() -> Requests {
    let mut requests = Requests::default();
    requests.extend(&["a", "b", "c", "d", "e"], &(0..3), 2, |url| {
        Some(url.to_string())
    });
    requests
}

#[test]
fn visible_batch_precedes_prefetch_and_only_visible_images_trigger_paint() {
    let (tx, rx) = async_channel::unbounded();
    let mut cache = Cache::new(Artwork::default(), tx);
    cache.request(Region::Library, window());
    assert_eq!(rx.len(), 3);
    assert!(!cache.pending.contains_key("d"));
    cache.request(Region::Playback, urls("b"));
    let changes = cache.apply(
        [loaded("a", true), loaded("b", false), loaded("c", true)],
        Some("b"),
    );
    assert!(changes.library && changes.queue && changes.playback);
    assert!(cache.images["a"].arrived.is_none());
    assert!(cache.images["b"].arrived.is_some());
    assert_eq!(cache.pending.len(), 2);
    let changes = cache.apply([loaded("d", false), loaded("e", true)], Some("b"));
    assert!(!changes.library && !changes.queue && !changes.playback);
    assert!(cache.images["d"].arrived.is_none());
    cache.request(Region::Library, urls("d"));
    assert!(cache.pending.is_empty());
    assert_eq!(rx.len(), 5);
}

#[test]
fn prefetch_is_cancellable_and_never_pins_offscreen_covers() {
    let (tx, _rx) = async_channel::unbounded();
    let mut cache = Cache::new(Artwork::default(), tx);
    cache.request(Region::Library, window());
    cache.apply(
        [loaded("a", true), loaded("b", true), loaded("c", true)],
        None,
    );
    let pending = cache.pending["e"].clone();
    cache.apply([loaded("d", true)], None);
    cache.images.get_mut("d").unwrap().size = MB;
    cache.config.memory_size_mb = 1;
    assert_eq!(cache.trim().len(), 1);
    assert!(!cache.images.contains_key("d"));
    cache.request(Region::Library, urls("b"));
    assert!(!pending.load(Ordering::Relaxed));
}

#[test]
fn disabled_or_full_cache_skips_speculative_work() {
    for enabled in [false, true] {
        let (tx, rx) = async_channel::unbounded();
        let mut cache = Cache::new(
            Artwork {
                enabled,
                memory_size_mb: 1,
                ..Default::default()
            },
            tx,
        );
        if enabled {
            cache.images.insert("a".into(), entry());
        }
        cache.request(Region::Library, window());
        if enabled {
            assert_eq!(rx.len(), 2);
            cache.apply([loaded("b", true), loaded("c", true)], None);
        } else {
            assert_eq!(rx.len(), 3);
            cache.apply(
                [loaded("a", true), loaded("b", true), loaded("c", true)],
                None,
            );
        }
        assert!(cache.pending.is_empty());
    }
}

#[test]
fn revalidation_keeps_shared_textures_and_suppresses_duplicate_paint() {
    let (tx, _rx) = async_channel::unbounded();
    let mut cache = Cache::new(Artwork::default(), tx);
    cache.request(Region::Library, urls("a"));
    let picture = artwork::sample();
    let event = |pending| ArtworkEvent::Loaded {
        url: "a".into(),
        generation: 0,
        picture: Some(picture.clone()),
        pending,
        from_disk: pending,
    };
    assert!(cache.apply([event(true)], None).library);
    let changes = cache.apply([event(false)], None);
    assert!(changes.dropped.is_empty());
    assert!(!changes.library);
    assert!(cache.pending.is_empty());
}
