# Track List Details

[🇺🇸 English](details.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](details.ko-KR.md)

Selecting an album or playlist opens its detail view with cover art, title, artist or owner, and track table. Tracks in an album inherit the source album's name and cover art.

## Track Table and Pagination

The table displays each track's album artwork, title, artist, and duration, with disc number, track number, and album name as secondary metadata. Removed tracks, local files, and inaccessible tracks are marked as unavailable while preserving original order and duplicate entries, and their action buttons are disabled.

As you approach the end of the track list, the next page is fetched automatically and appended to the current list.

## Playback and Queue Actions

Play a track using its **Play now** / **Add to queue** buttons or by double-clicking it. All playback actions operate exclusively through the [Rorotify local queue](../playback/queue.md) and never read or modify Spotify's queue.

- **Play now**: Plays the selected track first while keeping existing upcoming tracks in the queue.
- **Add to queue**: Appends the selected track to the end of the local queue without starting playback.
- **Play all**: Replaces the local queue with all playable tracks across every page and plays the first track, preserving shuffle and repeat settings.
- **Add all to queue**: Appends all playable tracks across every page to the end of the existing queue.

Loading the full track list for **Play all** or **Add all to queue** runs on a worker thread separate from normal browsing and playback. All pages are fetched before applying the result at once, preserving duplicates and original order while excluding unavailable tracks (reported in a notification). If cancelled or if fetching fails, the existing queue remains unchanged; if the playback request itself fails, the previous queue is restored.

## Library Actions

- **Like / unlike track**: Track rows, track search cards, and the bottom playback bar include a ghost heart toggle button. Unliked tracks display an outline heart that switches to a filled heart on hover; liked tracks display a filled heart that switches to heart-off on hover. Toggles apply optimistically on a dedicated library worker, remove unliked tracks immediately from the Liked Songs view, and roll back with an error notice on failure.
- **Save / remove album**: Album detail headers and the bottom playback bar (beside the heart toggle) include a ghost bookmark toggle button with matching hover transitions (outline bookmark to filled bookmark when unsaved; filled bookmark to bookmark-off when saved). Saving or removing updates the Albums shelf and list cache immediately and rolls back on error.
- **Edit playlists**: Track rows, track search cards, and the bottom playback bar include an **Add to playlist** button that opens a picker listing editable (user-owned or collaborative) playlists. Inside an editable playlist detail view, remove tracks with the **Remove from playlist** button and reorder tracks by dragging rows (disabled while filtering) or with [keyboard shortcuts](../settings/keybindings.md#queue-and-playback). Mutations track Spotify `snapshot_id`, apply optimistically, and roll back on failure.
