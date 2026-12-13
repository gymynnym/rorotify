# Progress Bar

[🇺🇸 English](progress-bar.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](progress-bar.ko-KR.md)

The playback position is displayed with a GPUI Kit slider. Click the track, drag the thumb, or use the keyboard arrow keys to adjust the position. Once you finish adjusting, Rorotify sends a seek request to the selected position.

While playing, elapsed time is interpolated from the last received position. While dragging, incoming playback updates do not overwrite the thumb position. The slider is disabled when there is no track to play or while a command is being processed.

Set the width from 0 to 1 in the Settings dialog or via `playback.progress_bar_size` in `config.toml`. `1` spans the full area between the time labels, `0.5` centers the bar at half width, and `0` hides the bar. The elapsed and total time labels move with the ends of the bar. When the bar is hidden, the two time labels are shown side by side in the center.
