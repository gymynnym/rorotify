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

#[test]
fn undo_treats_each_batch_as_one_edit_including_clear_and_shuffle() {
    use crate::integration::playback::PlaybackCommand;
    let (mut player, requests) = super::super::shared::tests::playback();
    player.queue = queue("abcd");
    player.queue.start();
    player.enqueue_next(vec![track('e'), track('f')]).unwrap();
    player.move_entries(&[4, 5], None);
    player.remove_entries(&[2, 3]);
    player.remove_entries(&[2, 3]);
    assert_eq!(pending(&player.queue), "bef");
    player.send(PlaybackCommand::Shuffle(true));
    let shuffled = player.queue.clone();
    player.clear_queue();
    assert!(player.queue.pending_ids().is_empty());
    player.undo_queue_edit();
    assert_eq!(player.queue, shuffled);
    for order in ["bef", "bcdef", "efbcd", "bcd", "bcd"] {
        player.undo_queue_edit();
        assert_eq!(pending(&player.queue), order);
        assert!(!player.queue.shuffled());
    }
    assert!(requests.is_empty());
}

#[test]
fn successful_track_change_resets_undo_but_failed_transition_keeps_it() {
    use crate::integration::playback::PlaybackEvent;
    let (mut player, requests) = super::super::shared::tests::playback();
    player.queue = queue("abc");
    player.queue.start();
    player.remove_entry(2);
    player.play_entry(1);
    let id = requests.try_recv().unwrap().id;
    player.undo_queue_edit();
    assert!(player.queue.pending_ids().is_empty());
    player.apply(PlaybackEvent::CommandFailed {
        id,
        message: "Failed".into(),
    });
    player.undo_queue_edit();
    assert_eq!(pending(&player.queue), "bc");
    player.remove_entry(2);
    player.play_entry(1);
    player.apply(PlaybackEvent::CommandFinished(
        requests.try_recv().unwrap().id,
    ));
    assert!(player.queue_history.is_empty());
    player.undo_queue_edit();
    assert_eq!(player.queue.current().unwrap().id, 1);
}

#[test]
fn queue_search_uses_visible_titles_artists_and_albums() {
    use super::search::find_matches;
    let mut list = queue("aba");
    list.select(1);
    list.push(Track {
        artist: "Artist".into(),
        album: "Record".into(),
        ..track('a')
    })
    .unwrap();
    assert!(find_matches(&list, "  ").is_empty());
    assert!(find_matches(&list, "missing").is_empty());
    assert_eq!(find_matches(&list, " b "), [0]);
    assert_eq!(find_matches(&list, "ARTIST"), [2]);
    assert_eq!(find_matches(&list, "rec"), [2]);
    assert_eq!(find_matches(&list, "A"), [1, 2]);
}

#[test]
fn external_advance_starts_a_new_undo_history_without_losing_metadata_edits() {
    use crate::integration::playback::PlaybackEvent;
    use rorotify_core::{Device, PlaybackState};
    let (mut player, _) = super::super::shared::tests::playback();
    player.queue = queue("abc");
    player.queue.start();
    player.remove_entry(2);
    let report = |track| {
        PlaybackEvent::State(PlaybackState {
            track: Some(track),
            device: Some(Device {
                id: "external".into(),
                name: "Speaker".into(),
                active: true,
                restricted: false,
            }),
            ..Default::default()
        })
    };
    player.apply(report(Track {
        title: "Updated".into(),
        ..track('a')
    }));
    player.undo_queue_edit();
    assert_eq!(player.queue.current().unwrap().track.title, "Updated");
    assert_eq!(pending(&player.queue), "bc");
    player.remove_entry(2);
    player.apply(report(track('b')));
    assert_eq!(player.queue.current().unwrap().id, 1);
    assert!(player.queue_history.is_empty());
    player.enqueue_tracks(vec![track('d')]).unwrap();
    player.undo_queue_edit();
    assert!(player.queue.pending_ids().is_empty());
}

#[test]
fn gam_edits_do_not_consume_or_extend_local_undo_history() {
    use rorotify_gam::{
        session::GamCommand,
        state::{Action, Permissions, SharedState},
    };
    let (mut player, _requests) = super::super::shared::tests::playback();
    player.queue = queue("abc");
    player.remove_entry(0);
    let (sender, commands) = async_channel::bounded(8);
    player.enter_gam(sender).unwrap();
    let shared = SharedState {
        queue: queue("xyz"),
        ..Default::default()
    };
    player.gam_snapshot(&shared, Permissions::all(), false, true, true);
    player.undo_queue_edit();
    assert!(commands.is_empty());
    player.enqueue_next(vec![track('a')]).unwrap();
    player.move_entries(&[1, 2], Some(0));
    player.remove_entries(&[1, 2]);
    assert!(matches!(
        commands.try_recv().unwrap(),
        GamCommand::Request(Action::EnqueueNext { .. })
    ));
    assert!(
        matches!(commands.try_recv().unwrap(), GamCommand::Request(Action::MoveBlock { ids, before: Some(0) }) if ids == [1, 2])
    );
    assert!(
        matches!(commands.try_recv().unwrap(), GamCommand::Request(Action::RemoveBlock { ids }) if ids == [1, 2])
    );
    assert_eq!(player.queue, shared.queue);
    player.leave_gam();
    assert_eq!(pending(&player.queue), "bc");
    player.undo_queue_edit();
    assert_eq!(pending(&player.queue), "abc");
}
