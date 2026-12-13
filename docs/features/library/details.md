# Track List Details

[🇺🇸 English](details.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](details.ko-KR.md)

Selecting an album or playlist displays its cover art, title, artist or owner, and detailed track list. Tracks in an album inherit the source album's name and cover art.

The table shows each track's album artwork, title, artist, and duration, with disc number, track number, and album name as secondary metadata. Removed tracks, local files, and inaccessible tracks are marked as unavailable while preserving the original order and duplicate entries.

As you approach the end of the track list, the next page is fetched automatically and appended to the current list. Play a track using its **Play now** / **Add to queue** buttons or by double-clicking it. Action buttons are disabled for unavailable tracks.

- **Play now** plays the selected track first while keeping existing upcoming tracks in the queue.
- **Add to queue** appends the selected track to the end of the local queue without starting playback.
- **Play all** replaces the local queue with all playable tracks across every page and plays the first track, preserving shuffle and repeat settings.
- **Add all to queue** appends all playable tracks across every page to the end of the existing queue.

Loading the full track list runs on a worker thread separate from normal browsing and playback. All pages are fetched before applying the result at once, preserving duplicates and original order. Unavailable tracks are excluded and reported in a notification. If cancelled or if fetching fails, the existing queue remains unchanged.

If the playback request fails, the previous queue is restored. The queue is managed exclusively through the [Rorotify local queue](../playback/queue.md) and never reads or modifies Spotify's queue.
