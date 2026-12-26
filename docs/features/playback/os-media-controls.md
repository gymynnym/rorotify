# OS Media Controls

[🇺🇸 English](os-media-controls.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](os-media-controls.ko-KR.md)

Rorotify integrates with the operating system's native media controls so hardware media keys, lock screens, control centers, and desktop widgets can display the current track and control playback.

## Platform Integration

- **macOS**: Publishes track metadata, artwork, playback state, elapsed position, and shuffle state to `MPNowPlayingInfoCenter` and handles commands from `MPRemoteCommandCenter`.
- **Windows**: Connects to System Media Transport Controls (SMTC) using the main application window handle to publish track metadata, artwork, playback state, and timeline position.
- **Linux**: Exposes an MPRIS D-Bus service (`org.mpris.MediaPlayer2.rorotify`, display name `Rorotify`) when a session bus is available, supporting playback commands, volume updates, window raising, and application quit.

If the operating system media service is unavailable (such as a headless session without a D-Bus session bus), Rorotify disables OS media integration without affecting playback. On application exit, Rorotify detaches its media controls so the system clears the now-playing entry.

## Published State

- While signed out or when no track is loaded, Rorotify publishes a `Stopped` state with empty metadata.
- When a track is active, Rorotify publishes its title, artist, album, HTTPS artwork URL, duration, playback state (`Playing` or `Paused`), and playback position.
- Metadata is republished only when track information changes, followed immediately by a playback position update. While playing steadily, Rorotify avoids redundant updates and republishes playback status only on state transitions, seeks, or significant position drift.

## Supported Commands and Permissions

All incoming OS media commands route through the same playback controller used by the UI and keyboard shortcuts, enforcing local queue rules, external device state, and [Gam participant permissions](../gam/queue-permissions.md):

- **Play / Pause / Toggle**: Starts, pauses, or toggles playback when playback control is available and permitted.
- **Next / Previous**: Advances or rewinds in the queue when permitted.
- **Stop**: Stops the local queue session when active outside Gam; otherwise pauses playback if permitted.
- **Seek / Set Position**: Seeks forward or backward (5 seconds by default for step commands, or the requested offset/position) clamped within the track duration when permitted.
- **Volume (Linux MPRIS)**: Adjusts volume within `0` to `100` when the active playback output supports volume control.
- **Shuffle (macOS)**: Toggles queue shuffle when permitted, and hides the remote shuffle control when shuffle is not permitted.
- **Raise / Quit (Linux MPRIS)**: Activates the Rorotify window or quits the application.
