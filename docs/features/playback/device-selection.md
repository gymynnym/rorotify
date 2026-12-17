# Device Selection

[🇺🇸 English](device-selection.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](device-selection.ko-KR.md)

The current playback device is shown on the right side of the status bar, and you can also choose a playback device in the `Playback` tab of the Settings dialog. Clicking the device button or opening the `Playback` tab refreshes the list of available devices in real time, and unavailable devices cannot be selected.

## Local Pairing and Polling

When playing on this computer for the first time or after clearing Soloist connection data, [connect to Rorotify from the Spotify app](../integration/soloist.md). Requesting a switch to this computer before pairing completes does not pause playback on an external device.

Starting the app does not repeatedly poll remote playback state or the device list. The device list is fetched when the menu is opened, and remote playback state is fetched after an external device is selected. Local Soloist and Gam playback update based on local events.

## Switching Between Local and External Devices

Even while playing the local queue on this computer, you can switch directly to another Spotify Connect external device. Selecting an external device stops local playback and transfers the current track and playback position to that device. When `playback.external_device_queue` is enabled (default `true`), upcoming tracks in the queue after the current track (up to 100 tracks) are sent along with it; when disabled, only the current track is sent. If both the current track and the queue are empty, only the active device is switched.

While an external device is selected, playing a track, skipping to the next/previous track, or selecting a queue item sends the current track (and the queue, depending on the setting) to that external device instead of local Soloist. Resuming a paused external device continues from its current position, and when the external device advances to the next track in the transferred queue, the current track position in the local queue advances with it. Selecting `This computer / Rorotify` again while playing on an external device pauses the external device and resumes the current track and position on local Soloist; even during external device playback, the resident Soloist instance stays on standby so you can hand playback back to Rorotify from the Spotify app.

## Rate Limits and Backoff

Spotify HTTP 429 responses distinguish temporary rate limits from `QUOTA_EXCEEDED` quota errors. Requests are never retried earlier than `Retry-After`, and backoff state is shared across API connections. Quota limits halt polling for the affected endpoint without blocking unrelated features, and a successful query clears the previous error for that feature. [Spotify Rate Limits](https://developer.spotify.com/personal/documentation/web-api/concepts/rate-limits-personal)
