# Play/Pause

[🇺🇸 English](play-pause.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](play-pause.ko-KR.md)

Toggle playback and pause using the playback bar button or `Space`. The play triangle and pause bars in the playback bar are filled with the button's theme foreground color. During normal playback, the button icon updates immediately on input. If you press it again while waiting for a response, Rorotify remembers the last requested state and sends a follow-up command after the first succeeds only if needed. On failure, the button reverts to the last state confirmed by the device.

If Soloist times out while the local queue is paused, Rorotify keeps the current queue entry and position without displaying an interruption warning. You can still seek or adjust the volume. When you resume, Rorotify restarts Soloist and seeks to the saved position before restoring the volume. If the restart or seek fails, Rorotify reports the error and keeps the paused position for another attempt.

While a playback command is in flight, the progress bar, volume control, and device menu continue to reflect the device's state and permissions. In Gam, playback follows the state confirmed by the host.

When UI updates lag behind, Rorotify displays the latest playback state among consecutive received updates. Command successes, command failures, and track-end notifications are processed in the order they occur, keeping playback states before and after each notification distinct.
