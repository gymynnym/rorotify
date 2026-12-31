# Track List Details

[🇺🇸 English](details.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](details.ko-KR.md)

Selecting an album or playlist opens its detail view with cover art, title, artist or owner, playlist visibility and description (when present), and track table. Tracks in an album inherit the source album's name and cover art.

## Track Table and Pagination

The table displays each track's album artwork, title, artist, and duration, with track number and album name as secondary metadata. Removed tracks, local files, and inaccessible tracks are marked as unavailable while preserving original order and duplicate entries, and their action buttons are disabled.

Multi-disc albums display a regular-sized heading before the first track of each disc. The gap below the heading is smaller than the gap above it, and tracks are evenly spaced. A filtered list keeps the original disc numbers and shows headings only for discs with matching tracks. Single-disc albums, playlists, and global search results have no disc headings. Keyboard navigation skips headings, and queue actions preserve the track order.

If the first page of an album contains only the first disc and more pages exist, Rorotify checks the last page for additional discs and caches it for scrolling. If that request fails, the first page remains available and headings appear when a later page confirms another disc.

As you approach the end of the track list, the next page is fetched automatically and appended to the current list.

## Track Controls

Track rows and search cards show **More track actions** and a filled heart for liked tracks. Hover over an unliked track or select it with the keyboard to reveal an outline heart. The artwork stays unobstructed and the title and other columns stay in place.

Click **More track actions** or right-click the track to add it to the queue, play it next, play it now, add it to a playlist, or like or unlike it. Select a credited artist to open [Artist Details](artists.md). Only editable playlists show a separate removal option at the bottom of the menu. Both the menu and the playlist picker support [keyboard navigation](../settings/keybindings.md#queue-and-playback).

## Playback and Queue Actions

Double-click the track or select **Play now** from its menu to start playback. All playback actions operate through the [Rorotify local queue](../playback/queue.md) and never read or modify Spotify's queue. In Gam, [participant permissions](../gam/queue-permissions.md) determine which queue actions are available.

- **Play now**: Plays the selected track first while keeping existing upcoming tracks in the queue.
- **Play next** queues the track immediately after the current entry without interrupting playback. If there is no current entry, it goes first. The [keyboard shortcuts](../settings/keybindings.md#queue-and-playback) also support a range of tracks or a whole collection.
- **Add to queue**: Appends the selected track to the end of the local queue without starting playback.
- **Play all**: Replaces the local queue with all playable tracks across every page and plays the first track, preserving shuffle and repeat settings.
- **Add all to queue**: Appends all playable tracks across every page to the end of the existing queue.

Loading a full collection for **Play all**, **Play next** or **Add all to queue** runs on a worker thread separate from normal browsing and playback. All pages are fetched before applying the result at once, preserving duplicates and original order while excluding unavailable tracks (reported in a notification). Joining or leaving Gam or reconnecting Spotify cancels pending collection loads so tracks cannot enter a different queue. Cancellation or a failed fetch preserves the existing queue. A failed playback request restores the previous queue.

## Library Actions

- **Like / unlike track** is available on track rows, search cards, and the bottom playback bar. Hovering over the heart changes an outline to a filled heart or a filled heart to the unlike icon. The heart updates immediately while a dedicated library worker processes the request. A successful unlike removes the track from Liked Songs. A failed request restores the previous heart state.
- **Save / remove album**: Album detail headers and the bottom playback bar (beside the heart toggle) include a ghost bookmark toggle button with matching hover transitions (outline bookmark to filled bookmark when unsaved; filled bookmark to bookmark-off when saved). Saving or removing updates the Albums shelf and list cache immediately and rolls back on error.
- **Follow / unfollow playlist**: Detail headers for playlists owned by other users include the same ghost bookmark toggle button (outline bookmark to filled bookmark when unfollowed; filled bookmark to bookmark-off when followed). Following or unfollowing updates the Playlists shelf, saved list history, and playlist cache immediately and rolls back on error. User-owned playlists hide this button.
- **Create, edit, and delete playlists**: From the Playlists view header, click **New playlist** to create a playlist with a name, optional description, and public or private visibility, then open its detail view. For playlists you own, click **Edit playlist details** in the detail header to update the name, description, and visibility (collaborative playlists remain private per Spotify rules), or click **Delete playlist** and confirm in the dialog to remove the playlist from your library and return to the Playlists list. To manage tracks, choose **Add to playlist** from the track menu or bottom playback bar and select a playlist you own or collaborate on, choose **Remove from playlist** in the menu, or drag rows / use [keyboard shortcuts](../settings/keybindings.md#queue-and-playback) to reorder tracks while no filter is active. Track edits track Spotify `snapshot_id`, appear immediately, and roll back on failure.
