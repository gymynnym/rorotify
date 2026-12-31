use super::*;
use rand::{SeedableRng, rngs::StdRng};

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
fn snapshots_isolate_edits_and_recognize_equivalent_deserialized_queues() {
    let mut queue = queue("abcd");
    let unstarted = queue.clone();
    queue.start();
    assert!(!queue.same_visible_entries(&unstarted));
    let mut restored: Queue =
        serde_json::from_value(serde_json::to_value(&queue).unwrap()).unwrap();
    assert!(!restored.remove(2));
    assert!(!restored.move_before(3, Some(1)));
    restored.reindex();
    assert!(queue.same_visible_entries(&restored));
    let original = queue.clone();
    assert!(std::ptr::eq(
        original.current().unwrap(),
        queue.current().unwrap()
    ));
    queue.set_repeat(RepeatMode::Track);
    assert!(queue.same_visible_entries(&original));
    assert!(!queue.move_before(1, Some(2)));
    assert!(!queue.move_before(3, None));
    assert!(queue.move_before(3, Some(1)));
    assert_eq!(pending(&queue), "dbc");
    assert!(!queue.same_visible_entries(&original));
    assert!(queue.remove(2));
    assert!(queue.update_current(&Track {
        title: "Changed".into(),
        ..track('a')
    }));
    assert_eq!(original.current().unwrap().track.title, "a");
    assert_eq!(pending(&original), "bcd");
    assert_eq!(original, restored);
}

#[test]
fn duplicate_tracks_have_distinct_identity_and_only_requested_occurrence_is_removed() {
    let mut queue = queue("aba");
    let ids: Vec<_> = queue.upcoming().map(|entry| entry.id).collect();
    assert_ne!(ids[0], ids[2]);
    queue.remove(ids[2]);
    assert_eq!(pending(&queue), "ab");
    assert_eq!(queue.entry(ids[0]).unwrap().track.uri, track('a').uri);
}

#[test]
fn dragging_in_both_directions_and_to_end_preserves_every_occurrence() {
    let mut queue = queue("abcd");
    let ids: Vec<_> = queue.upcoming().map(|entry| entry.id).collect();
    assert!(queue.move_before(ids[3], Some(ids[1])));
    assert_eq!(pending(&queue), "adbc");
    assert!(queue.move_before(ids[3], None));
    assert_eq!(pending(&queue), "abcd");
    assert!(queue.move_before(ids[0], Some(ids[3])));
    assert_eq!(pending(&queue), "bcad");
}

#[test]
fn stale_drag_targets_and_current_track_cannot_be_moved() {
    let mut queue = queue("abc");
    let current = queue.start().unwrap();
    let first = queue.upcoming().next().unwrap().id;
    assert!(!queue.move_before(current.id, Some(first)));
    assert!(!queue.move_before(first, Some(current.id)));
    assert!(!queue.move_before(first, Some(999)));
    assert!(!queue.move_before(first, Some(first)));
    assert_eq!(pending(&queue), "bc");
}

#[test]
fn removal_and_reordering_do_not_interrupt_current_song() {
    let mut queue = queue("abcd");
    let current = queue.start().unwrap();
    let ids: Vec<_> = queue.upcoming().map(|entry| entry.id).collect();
    assert!(queue.remove(ids[1]));
    assert!(queue.move_before(ids[2], Some(ids[0])));
    assert_eq!(queue.current(), Some(&current));
    assert_eq!(pending(&queue), "db");
    assert_eq!(queue.advance(false).unwrap().track.title, "d");
}

#[test]
fn clearing_pending_items_preserves_current_and_never_reuses_ids() {
    let mut queue = queue("abc");
    let current = queue.start().unwrap();
    let previous_max = queue.upcoming().map(|entry| entry.id).max().unwrap();
    queue.clear();
    assert_eq!(queue.current(), Some(&current));
    assert_eq!(pending(&queue), "");
    assert!(queue.push(track('d')).unwrap() > previous_max);
    assert_eq!(queue.advance(false).unwrap().track.title, "d");
}

#[test]
fn no_repeat_stops_after_last_item_and_play_restarts_the_sequence() {
    let mut queue = queue("ab");
    queue.start();
    queue.advance(true);
    assert!(queue.advance(true).is_none());
    assert_eq!(queue.current().unwrap().track.title, "b");
    assert_eq!(queue.start().unwrap().track.title, "a");
}

#[test]
fn single_track_repeat_applies_to_natural_completion_but_not_manual_skip() {
    let mut queue = queue("ab");
    let current = queue.start().unwrap();
    queue.set_repeat(RepeatMode::Track);
    assert_eq!(queue.advance(true), Some(current));
    assert_eq!(queue.advance(false).unwrap().track.title, "b");
}

#[test]
fn context_repeat_rotates_finished_entries_without_duplicating_tracks() {
    let mut queue = queue("aba");
    queue.set_repeat(RepeatMode::Context);
    queue.start();
    let original = queue.clone();
    for expected in [[1, 2, 0], [2, 0, 1], [0, 1, 2]] {
        queue.advance(true).unwrap();
        assert_eq!(queue.visible_ids(), expected);
        assert_eq!(queue.pending_ids(), &expected[1..]);
        queue.validate().unwrap();
    }
    assert_eq!(queue, original);
    assert_eq!(queue.push(track('d')).unwrap(), 3);
}

#[test]
fn enabling_repeat_midway_keeps_the_current_track_and_allows_editing_the_tail() {
    let mut queue = queue("abcd");
    queue.select(2);
    queue.set_repeat(RepeatMode::Context);
    assert_eq!(queue.visible_ids(), [2, 3, 0, 1]);
    queue.advance(false);
    assert_eq!(queue.visible_ids(), [3, 0, 1, 2]);
    queue.previous(0);
    assert_eq!(queue.visible_ids(), [2, 3, 0, 1]);
    queue.select(1);
    assert_eq!(queue.visible_ids(), [1, 2, 3, 0]);
    assert!(queue.move_before(0, Some(2)));
    assert!(queue.remove(3));
    queue.set_repeat(RepeatMode::Off);
    queue.advance(true);
    assert_eq!(queue.visible_ids(), [0, 2]);
}

#[test]
fn repeat_keeps_a_single_item_and_follows_the_shuffled_sequence() {
    let mut single = queue("a");
    single.set_repeat(RepeatMode::Context);
    assert_eq!(single.start(), single.advance(true));
    assert_eq!(single.visible_ids(), [0]);
    let mut shuffled = queue("abcd");
    shuffled.start();
    shuffled.set_repeat(RepeatMode::Context);
    shuffled.set_shuffle_with(true, &mut StdRng::seed_from_u64(7));
    let mut expected = shuffled.visible_ids().to_vec();
    expected.rotate_left(1);
    shuffled.advance(true);
    assert_eq!(shuffled.visible_ids(), expected);
    assert!(shuffled.shuffled());
}

#[test]
fn shuffle_preserves_current_history_and_restores_unplayed_order() {
    let mut queue = queue("abcdefg");
    queue.start();
    queue.advance(false);
    let current = queue.current().cloned();
    queue.set_shuffle_with(true, &mut StdRng::seed_from_u64(7));
    assert_eq!(queue.current().cloned(), current);
    let mut letters: Vec<_> = pending(&queue).chars().collect();
    letters.sort();
    assert_eq!(letters.into_iter().collect::<String>(), "cdefg");
    queue.set_shuffle(false);
    assert_eq!(pending(&queue), "cdefg");
    assert_eq!(queue.previous(0).unwrap().track.title, "a");
}

#[test]
fn previous_restarts_current_after_progress_otherwise_selects_previous_entry() {
    let mut queue = queue("ab");
    queue.start();
    queue.advance(false);
    assert_eq!(queue.previous(4000).unwrap().track.title, "b");
    assert_eq!(queue.previous(0).unwrap().track.title, "a");
}

#[test]
fn empty_queue_operations_are_safe() {
    let mut queue = Queue::default();
    assert!(queue.start().is_none());
    assert!(queue.advance(true).is_none());
    assert!(queue.previous(0).is_none());
    assert!(!queue.remove(0));
    assert!(!queue.move_before(0, None));
    queue.clear();
    assert!(queue.is_empty());
    assert!(
        queue
            .push(Track {
                uri: "spotify:playlist:example".into(),
                ..Default::default()
            })
            .is_err()
    );
}

#[test]
fn appending_after_queue_finished_plays_new_items_before_restarting() {
    let mut queue = queue("a");
    queue.start();
    queue.advance(true);
    queue.push(track('b')).unwrap();
    assert_eq!(queue.start().unwrap().track.title, "b");
}

#[test]
fn partial_playback_metadata_updates_current_without_overwriting_other_occurrences() {
    let mut queue = queue("aa");
    let current = queue.start().unwrap();
    let mut metadata = current.track.clone();
    metadata.artist = "Artist".into();
    metadata.album = "Album".into();
    metadata.duration_ms = 120000;
    metadata.artwork_url = Some("https://i.scdn.co/image/example".into());
    assert!(queue.update_current(&metadata));
    let partial = Track {
        uri: current.track.uri,
        title: "Updated".into(),
        ..Default::default()
    };
    assert!(queue.update_current(&partial));
    let current = queue.current().unwrap();
    assert_eq!(current.track.artist, "Artist");
    assert_eq!(current.track.duration_ms, 120000);
    assert_eq!(queue.upcoming().next().unwrap().track.title, "a");
}

#[test]
fn mixed_edits_preserve_identity_and_cursor_invariants() {
    use rand::Rng;
    let mut rng = StdRng::seed_from_u64(42);
    let mut queue = queue("abac");
    for _ in 0..400 {
        let pending_ids: Vec<_> = queue.upcoming().map(|entry| entry.id).collect();
        match rng.random_range(0..7) {
            0 => {
                queue.push(track('a')).unwrap();
            }
            1 if !pending_ids.is_empty() => {
                queue.remove(pending_ids[rng.random_range(0..pending_ids.len())]);
            }
            2 if pending_ids.len() >= 2 => {
                queue.move_before(pending_ids[0], pending_ids.last().copied());
            }
            3 => {
                queue.advance(false);
            }
            4 => {
                queue.previous(0);
            }
            5 => {
                queue.set_shuffle(!queue.shuffled());
            }
            _ => queue.clear(),
        }
        queue.validate().unwrap();
        let restored: Queue = serde_json::from_slice(&serde_json::to_vec(&queue).unwrap()).unwrap();
        let mut restored = restored;
        restored.reindex();
        restored.validate().unwrap();
        assert_eq!(restored.current(), queue.current());
        assert_eq!(pending(&restored), pending(&queue));
    }
}

#[test]
fn playing_a_library_track_preserves_pending_tracks_and_duplicate_identity() {
    let mut queue = queue("abc");
    let original = queue.start().unwrap();
    let next = queue.play_now(track('b')).unwrap();
    assert_eq!(queue.current(), Some(&next));
    assert_eq!(pending(&queue), "bc");
    assert_eq!(queue.previous(0).unwrap(), original);
    assert_eq!(pending(&queue), "bbc");
    queue.validate().unwrap();
}

#[test]
fn append_never_starts_playback_and_rejected_batches_are_atomic() {
    let mut queue = queue("a");
    assert_eq!(queue.append(vec![track('b'), track('b')]).unwrap(), 2);
    assert!(queue.current().is_none());
    assert_eq!(pending(&queue), "abb");
    let before = serde_json::to_value(&queue).unwrap();
    assert!(queue.append(vec![track('c'), Track::default()]).is_err());
    assert_eq!(serde_json::to_value(&queue).unwrap(), before);
    let mut data = serde_json::to_value(&queue).unwrap();
    data["next_id"] = serde_json::json!(u64::MAX - 1);
    queue = serde_json::from_value(data).unwrap();
    queue.reindex();
    let before = serde_json::to_value(&queue).unwrap();
    assert!(queue.append(vec![track('c'), track('d')]).is_err());
    assert_eq!(serde_json::to_value(&queue).unwrap(), before);
}

#[test]
fn replacing_a_queue_preserves_modes_and_ids_and_rejects_invalid_batches() {
    let mut queue = queue("abc");
    queue.start();
    queue.set_repeat(RepeatMode::Context);
    queue.set_shuffle(true);
    let before = serde_json::to_value(&queue).unwrap();
    assert!(queue.replace(Vec::new()).is_err());
    assert!(queue.replace(vec![Track::default()]).is_err());
    assert_eq!(serde_json::to_value(&queue).unwrap(), before);
    let maximum = queue.upcoming().map(|entry| entry.id).max().unwrap();
    let current = queue
        .replace(vec![track('d'), track('e'), track('d')])
        .unwrap();
    assert!(current.id > maximum);
    assert_eq!(current.track.title, "d");
    assert_eq!(queue.repeat(), RepeatMode::Context);
    assert!(queue.shuffled());
    queue.set_shuffle(false);
    assert_eq!(pending(&queue), "ed");
    queue.validate().unwrap();
}

#[test]
fn enqueue_next_preserves_playback_and_restores_insertion_order_after_shuffle() {
    let mut list = queue("abc");
    list.enqueue_next(vec![track('d'), track('a')]).unwrap();
    assert!(list.current().is_none());
    assert_eq!(pending(&list), "daabc");
    let current = list.start().unwrap();
    list.set_shuffle_with(true, &mut StdRng::seed_from_u64(9));
    let rest = pending(&list);
    let before = list.clone();
    assert!(
        list.enqueue_next(vec![track('e'), Track::default()])
            .is_err()
    );
    assert_eq!(list, before);
    list.enqueue_next(vec![track('e'), track('f')]).unwrap();
    assert_eq!(list.current(), Some(&current));
    assert!(list.shuffled());
    assert_eq!(pending(&list), format!("ef{rest}"));
    list.set_shuffle(false);
    assert_eq!(pending(&list), "efaabc");
    list.validate().unwrap();
}

#[test]
fn block_edits_require_exact_upcoming_entries_and_apply_once() {
    let mut list = queue("abcbd");
    list.start();
    let before = list.clone();
    for ids in [&[][..], &[0, 1], &[1, 3], &[3, 2], &[2, 2], &[3, 99]] {
        assert!(!list.remove_block(ids));
        assert!(!list.move_block(ids, None));
    }
    for target in [0, 1, 2, 3, 99] {
        assert!(!list.move_block(&[1, 2], Some(target)));
    }
    assert_eq!(list, before);
    assert!(list.move_block(&[1, 2], None));
    assert_eq!(list.pending_ids(), [3, 4, 1, 2]);
    assert!(list.move_block(&[1, 2], Some(3)));
    assert_eq!(list.pending_ids(), [1, 2, 3, 4]);
    assert!(list.remove_block(&[2, 3]));
    assert_eq!(list.pending_ids(), [1, 4]);
    assert_eq!(pending(&list), "bd");
    assert_eq!(list.current(), before.current());
    list.validate().unwrap();
}

#[test]
fn undo_preserves_current_metadata_modes_and_unique_ids() {
    let mut list = queue("abc");
    list.start();
    let before = list.clone();
    let id = list.push(track('d')).unwrap();
    list.update_current(&Track {
        title: "Updated".into(),
        ..track('a')
    });
    list.set_repeat(RepeatMode::Track);
    assert!(list.undo_edit(before.clone()));
    assert_eq!(list.current().unwrap().track.title, "Updated");
    assert_eq!(list.repeat(), RepeatMode::Track);
    assert!(list.push(track('e')).unwrap() > id);
    list.advance(false);
    assert!(!list.undo_edit(before));
    assert_eq!(pending(&list), "ce");
    list.validate().unwrap();
}
