use super::*;
use std::fs;
use std::sync::atomic::AtomicUsize;

pub(crate) fn sample() -> Picture {
    let mut cursor = Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(8, 8)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .unwrap();
    let mut policy = Policy::default();
    policy.expires = now() + 3600;
    Picture::decode(cursor.into_inner(), policy).unwrap()
}

fn load(commands: &Sender<ArtworkCommand>, key: &str) {
    commands
        .try_send(ArtworkCommand::Load(
            key.into(),
            Arc::new(AtomicBool::new(true)),
        ))
        .unwrap();
}

fn next(events: &Receiver<ArtworkEvent>) -> ArtworkEvent {
    for _ in 0..500 {
        match events.try_recv() {
            Ok(event) => return event,
            Err(async_channel::TryRecvError::Closed) => panic!("worker disconnected"),
            _ => thread::sleep(std::time::Duration::from_millis(5)),
        }
    }
    panic!("timed out waiting for artwork")
}

fn loaded(events: &Receiver<ArtworkEvent>) -> (Picture, bool) {
    loop {
        match next(events) {
            ArtworkEvent::Loaded {
                picture: Some(picture),
                pending,
                ..
            } => return (picture, pending),
            ArtworkEvent::Usage { failed: false, .. } => {}
            _ => panic!("unexpected artwork event"),
        }
    }
}

#[test]
fn restart_hits_disk_and_corruption_fetches_a_replacement() {
    let dir = tempfile::tempdir().unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let picture = sample();
    for (run, expected) in [1, 1, 2].into_iter().enumerate() {
        let count = calls.clone();
        let cover = picture.clone();
        let (tx, rx) = start_in(Some(dir.path().to_owned()), Artwork::default(), move || {
            move |_, _| {
                count.fetch_add(1, Ordering::Relaxed);
                Some(cover.clone())
            }
        });
        load(&tx, "url");
        let (result, pending) = loaded(&rx);
        assert!(!pending);
        assert_eq!(result.bytes, picture.bytes);
        assert_eq!(calls.load(Ordering::Relaxed), expected);
        if run == 1 {
            let shard = fs::read_dir(dir.path())
                .unwrap()
                .flatten()
                .find(|e| e.path().is_dir())
                .unwrap();
            let file = fs::read_dir(shard.path())
                .unwrap()
                .flatten()
                .find(|e| e.path().extension().unwrap() == "png")
                .unwrap();
            fs::write(file.path(), b"bad data").unwrap();
        }
    }
}

#[test]
fn expired_cover_is_visible_during_background_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let path = Some(dir.path().to_owned());
    let mut stale = sample();
    stale.policy.expires = 0;
    Disk::open(path.clone()).save("a", &stale, MB).unwrap();
    let (tx, rx) = start_in(path, Artwork::default(), || {
        |_, previous: Option<Picture>| {
            assert!(previous.is_some());
            Some(sample())
        }
    });
    load(&tx, "a");
    assert!(loaded(&rx).1);
    let (fresh, pending) = loaded(&rx);
    assert!(!pending && fresh.expires() > now());
}

#[test]
fn clearing_during_download_prevents_late_disk_writes() {
    let dir = tempfile::tempdir().unwrap();
    let path = Some(dir.path().to_owned());
    Disk::open(path.clone())
        .save("existing", &sample(), MB)
        .unwrap();
    let (release, gate) = async_channel::bounded(1);
    let (tx, rx) = start_in(path.clone(), Artwork::default(), move || {
        move |_, _| {
            gate.recv_blocking().unwrap();
            Some(sample())
        }
    });
    assert!(matches!(next(&rx), ArtworkEvent::Usage { bytes: 1.., .. }));
    load(&tx, "new");
    tx.try_send(ArtworkCommand::Clear).unwrap();
    assert!(matches!(
        next(&rx),
        ArtworkEvent::Usage {
            bytes: 0,
            cleared: true,
            failed: false
        }
    ));
    release.try_send(()).unwrap();
    assert!(matches!(
        next(&rx),
        ArtworkEvent::Loaded { generation: 0, .. }
    ));
    assert_eq!(Disk::open(path).size, 0);
}

#[test]
fn disk_lru_evicts_old_images_and_preserves_unrelated_files() {
    let dir = tempfile::tempdir().unwrap();
    let mut disk = Disk::open(Some(dir.path().to_owned()));
    let art = sample();
    disk.save("a", &art, MB).unwrap();
    let size = disk.size;
    disk.save("b", &art, MB).unwrap();
    thread::sleep(std::time::Duration::from_millis(10));
    assert!(disk.load("a").is_some());
    disk.save("c", &art, 2 * size).unwrap();
    assert!(disk.load("a").is_some() && disk.load("b").is_none());
    let note = dir.path().join("keep.txt");
    fs::write(&note, b"test").unwrap();
    disk.trim(0).unwrap();
    assert!(note.exists() && disk.size == 0);
}

#[test]
fn no_store_and_disabled_cache_do_not_persist() {
    let dir = tempfile::tempdir().unwrap();
    let path = Some(dir.path().to_owned());
    let mut disk = Disk::open(path.clone());
    let mut cover = sample();
    cover.policy.no_store = true;
    disk.save("x", &cover, MB).unwrap();
    assert_eq!(disk.size, 0);
    let (tx, rx) = start_in(
        path.clone(),
        Artwork {
            enabled: false,
            ..Default::default()
        },
        || |_, _| Some(sample()),
    );
    load(&tx, "x");
    loaded(&rx);
    assert_eq!(Disk::open(path).size, 0);
}

#[test]
fn parallel_disk_hits_load_without_network_fetches() {
    let dir = tempfile::tempdir().unwrap();
    let path = Some(dir.path().to_owned());
    let mut disk = Disk::open(path.clone());
    let cover = sample();
    for i in 0..8 {
        disk.save(&format!("cover-{i}"), &cover, 4 * MB).unwrap();
    }
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let (tx, rx) = start_in(path, Artwork::default(), move || {
        move |_, _| {
            count.fetch_add(1, Ordering::Relaxed);
            None
        }
    });
    for i in 0..8 {
        load(&tx, &format!("cover-{i}"));
    }
    let mut seen = std::collections::HashSet::new();
    while seen.len() < 8 {
        match next(&rx) {
            ArtworkEvent::Loaded {
                url,
                picture: Some(_),
                pending: false,
                from_disk: true,
                ..
            } => {
                seen.insert(url);
            }
            ArtworkEvent::Usage { failed: false, .. } => {}
            _ => panic!("unexpected artwork event"),
        }
    }
    assert_eq!(calls.load(Ordering::Relaxed), 0);
}
