use super::{Queue, persistence};
use rorotify_core::{RepeatMode, Track};
use std::fs;

fn track(letter: char) -> Track {
    Track {
        uri: format!("spotify:track:{}", letter.to_string().repeat(22)),
        title: letter.to_string(),
        ..Default::default()
    }
}

fn queue(letters: &str) -> Queue {
    let mut queue = Queue::default();
    for letter in letters.chars() {
        queue.push(track(letter)).unwrap();
    }
    queue
}

fn pending(queue: &Queue) -> String {
    queue
        .upcoming()
        .map(|entry| entry.track.title.as_str())
        .collect()
}

#[test]
fn storage_round_trip_preserves_ids_position_and_modes_and_rejects_corruption() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory
        .path()
        .join(".local")
        .join("state")
        .join("rorotify")
        .join("queue.toml");
    assert!(persistence::load(&path).unwrap().is_empty());
    assert!(path.is_file());

    let mut queue = queue("aba");
    queue.start();
    queue.set_repeat(RepeatMode::Track);
    persistence::save(&queue, &path).unwrap();
    let restored = persistence::load(&path).unwrap();
    assert_eq!(restored.current(), queue.current());
    assert_eq!(pending(&restored), "ba");
    assert_eq!(restored.repeat(), RepeatMode::Track);

    persistence::save(&Queue::default(), &path).unwrap();
    assert!(persistence::load(&path).unwrap().is_empty());

    let mut value: toml::Value = toml::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    value["order"] = toml::Value::Array(vec![toml::Value::Integer(999)]);
    let corrupted = toml::to_string(&value).unwrap();
    fs::write(&path, &corrupted).unwrap();
    assert!(persistence::load(&path).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), corrupted);

    fs::write(&path, "[broken").unwrap();
    assert!(persistence::load(&path).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "[broken");
}

#[test]
fn loading_an_older_repeat_queue_restores_the_entire_cycle() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("queue.toml");
    let mut queue = queue("abc");
    queue.select(1);
    let mut saved = toml::Value::try_from(&queue).unwrap();
    saved["repeat"] = toml::Value::String("Context".into());
    fs::write(&path, toml::to_string(&saved).unwrap()).unwrap();
    let restored = persistence::load(&path).unwrap();
    assert_eq!(restored.visible_ids(), [1, 2, 0]);
    assert_eq!(restored.current(), queue.current());
    persistence::save(&restored, &path).unwrap();
    assert_eq!(persistence::load(&path).unwrap(), restored);
}
