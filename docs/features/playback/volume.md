# Volume

[🇺🇸 English](volume.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](volume.ko-KR.md)

Hovering over the volume button in the bottom playback bar opens a popover with a vertical slider and percentage readout. Clicking the button toggles mute, and unmuting restores the last received pre-mute volume. While dragging the slider, the popover stays open even if the pointer leaves the bar or popover, updating the displayed value immediately based on vertical position and sending the latest volume at short intervals. Releasing the mouse button immediately flushes any remaining change. The final adjusted value is still applied even if the popover closes. Volume can be controlled with both mouse and keyboard.

Local playback binds to the `set_volume` command and `volume_changed` event of the [Soloist WebSocket API](https://developer.spotify.com/personal/documentation/soloist/reference/websocket-api). External devices use the [Spotify Volume API](https://developer.spotify.com/personal/documentation/web-api/reference/set-volume-for-users-playback) and display `device.volume_percent` from the playback state.

The slider is disabled on devices that do not report volume or do not support volume control. While another command is being processed, only the last selected volume is kept and sent once the command completes. Switching playback devices cancels any pending volume request for the previous device. On failure, Rorotify restores the last received state and shows an error in the bottom status bar.
