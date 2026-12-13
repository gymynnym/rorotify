# Playback Queue

[🇺🇸 English](queue.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](queue.ko-KR.md)

Rorotify manages the playback queue independently. It does not query or import existing queues from Spotify or Soloist. When switching to or playing on an external device, Rorotify sends either the current track with the upcoming queue (default) or only the current track, according to `playback.external_device_queue`.

- Each entry receives a unique ID so adding the same track multiple times handles each occurrence as a separate entry.
- Play tracks immediately or append them to the end of the queue from library track lists and track search results. Play now preserves existing upcoming tracks.
- Playing an entire album or playlist replaces the queue, while adding all appends to the end of the existing queue. See [Library playback behavior](../library/details.md).
- Remove upcoming entries or reorder them via drag and drop. You can also use the [keyboard cursor](../settings/keybindings.md) to pick a destination and confirm or cancel the move. Dropping at the end of the list moves the entry to the last position.
- Double-clicking an entry starts playback from that track.
- Clear all keeps the currently selected track and removes the remaining entries.
- Manual reordering turns off shuffle and applies the new order.
- The current track is visually separated from upcoming entries and displays its title, artist, and album artwork.
- Only visible entries are rendered. The keyboard cursor tracks both the current row and the entry ID, relocating by ID if the order changes. Only the queue area in the right sidebar scrolls. Collapsing the sidebar with the arrow on the right of the center top header shows only the album artwork, and collapsing, expanding, or zooming scales the queue scroll offset proportionally to the changed row height so the visible position stays consistent.

While running, the local queue is managed in memory. Whenever entries, the selected track, order, shuffle, or repeat settings change, Rorotify saves the queue in the background to `~/.local/state/rorotify/queue.toml`. If multiple edits occur while a save is in progress, a follow-up save persists up to the latest change. On normal exit, the app waits for the final save to finish. Gam queues are not written to disk.

`queue.toml` is stored in the same directory as `~/.local/state/rorotify/credentials.toml` (which holds `spotify.session`), separate from user settings in `config.toml`. On relaunch, Rorotify restores the queue without automatically starting playback, and does not restore the playback position.

If the file format or queue entries are corrupted, an error is shown without overwriting the original file. Saves write to a temporary file first and replace the target atomically.

Actual local playback uses Soloist's single-track mode. When a track ends naturally, Rorotify selects the next entry and starts a new playback session. Early termination or playback failure displays an error without advancing to the next entry. With repeat off, playback stops after the last track ends. Because tracks transition across playback starts, gapless playback is not guaranteed. [Soloist Single-Track Mode](https://developer.spotify.com/documentation/soloist/features#single-track-mode)

The local queue plays on this computer by default, and even during playback you can select another Spotify Connect device from the status bar or the `Playback` tab in Settings to hand over the current track (and upcoming queue, depending on settings) and playback position. See [Device Selection](device-selection.md) for transfer details.
