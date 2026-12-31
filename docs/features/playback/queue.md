# Playback Queue

[🇺🇸 English](queue.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](queue.ko-KR.md)

Rorotify manages the playback queue independently and never queries or imports existing queues from Spotify or Soloist.

## Queue Operations

- Each entry receives a unique ID so adding the same track multiple times handles each occurrence as a separate entry.
- Play tracks immediately, queue them next or append them to the end of the queue from library track lists and track search results. Play now preserves existing upcoming tracks, playing an entire album or playlist replaces the queue, and adding all appends to the end of the existing queue. See [Track List Details](../library/details.md).
- Double-clicking an entry starts playback from that track.
- Remove upcoming entries or reorder them via drag and drop (dropping at the end moves the entry to the last position), or use the [keyboard cursor](../settings/keybindings.md) to pick a destination and confirm or cancel the move.
- Manual reordering turns off shuffle and applies the new order.
- Clear all keeps the currently selected track and removes the remaining entries.
- [Range selection](../settings/keybindings.md#queue-and-playback) preserves display order. If the upcoming list changes during selection, Rorotify cancels the selection.
- Undo restores recent local additions, removals, moves, clears and shuffle changes one edit at a time. Each batch counts as one edit. Undo preserves playback and repeat mode. The history stays in memory and resets when the current entry changes, including when an external device advances to the next queued track. Gam does not support undo.

## Queue Search

Open the search field from the queue header or use the [search shortcut](../settings/keybindings.md#queue-and-playback). Search matches the current and upcoming tracks by title, artist or album, ignoring case. The cursor jumps to the first match and the counter shows the current match and total. If nothing matches, the search field keeps focus when you press `Enter`. Search keeps the entire queue visible and never changes playback or order. Gam searches stay on this device.

## Display and Sidebar Layout

The current track is visually separated from upcoming entries and displays its title, artist, and album artwork. Only visible entries are rendered, and the keyboard cursor tracks both the current row and the entry ID so it relocates by ID when the order changes.

Only the queue area in the right sidebar scrolls. Collapsing the sidebar with the arrow on the right of the center top header displays only album artwork, and collapsing, expanding, or zooming scales the queue scroll offset proportionally to the changed row height so the visible position stays consistent.

## Local Persistence

While running, the local queue is managed in memory. Whenever entries, the selected track, order, shuffle, or repeat settings change, Rorotify saves the queue in the background to `~/.local/state/rorotify/queue.toml` (the same state directory as `~/.local/state/rorotify/credentials.toml`, separate from user settings in `config.toml`). If multiple edits occur while a save is in progress, a follow-up save persists up to the latest change, and normal exit waits for the final save to finish. Gam queues are never written to disk.

Saves write to a temporary file first and replace the target atomically. On relaunch, Rorotify restores the queue without automatically starting playback or restoring the playback position. If the file format or queue entries are corrupted, an error is shown without overwriting the original file.

## Playback Execution

Actual local playback uses [Soloist single-track mode](../integration/soloist.md#launch-and-shutdown). When a track ends naturally, Rorotify selects the next entry and starts a new playback session. Unexpected exits and playback failures display an error without advancing the queue. A [timeout while paused](play-pause.md) preserves the session. Because tracks transition across playback starts, gapless playback is not guaranteed. [Soloist Single-Track Mode](https://developer.spotify.com/documentation/soloist/features#single-track-mode)

The local queue plays on this computer by default, and even during playback you can select another Spotify Connect device from the status bar or the `Playback` tab in Settings to hand over the current track (and upcoming queue, depending on settings) and playback position. See [Device Selection](device-selection.md) for transfer details.
