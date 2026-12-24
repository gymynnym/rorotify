# Soloist Integration

[🇺🇸 English](soloist.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](soloist.ko-KR.md)

## Installation and Updates

Check the installation status under **Settings → Playback → Spotify Soloist**. Opening the tab determines Soloist's installation status solely from local files. Rorotify does not bundle Soloist and only sends a direct request from your device to Spotify's official HTTPS distribution server when you click **Install** or **Update**. Saving settings is not required.

- In-app installation is supported on macOS Apple Silicon, Windows x86_64, and Linux x86_64/ARM64/ARMv7. On other platforms, the app points you to the [official downloads page](https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates).
- Download requests do not follow redirects. Only the target executable is extracted into a temporary file in the same directory. If the download or archive verification fails, the existing file is preserved.
- The installer first attempts an atomic replacement. On Windows it retries access and sharing errors. If access is still denied, it renames the old executable to `.rorotify-soloist.exe.old` and installs the new one. It attempts to restore the backup on failure and to remove it after each successful update.
- You can update after stopping any local queue playback session and leaving Gam. An idle app-owned process is terminated right before replacement. If an API key is configured, the app reconnects after replacement.
- If file preparation or executable replacement fails, the error message identifies the failed step and includes the operating system error code when available.
- When a build expires, update it from the Playback tab. The app does not check for or download updates periodically.

## Pairing with Spotify and Reinstalling

After the initial installation, keep Rorotify running, open the Spotify app on the same network, and select `Rorotify` from the device list. Once [Spotify Connect authentication](https://developer.spotify.com/personal/documentation/soloist/concepts/authentication) completes, the pairing prompt in the Playback tab disappears, and you can play tracks from the local queue.

- In-app updates replace only the executable. On Windows, deleting the entire `%LOCALAPPDATA%\rorotify\soloist` folder also removes the pairing state stored in `state`, so you must pair again after reinstalling.
- If you request playback or a device switch before pairing with Spotify, the app keeps the waiting process running and explains how to select the device. If a single-track playback process fails to start, it returns to pairing wait mode.
- If Rorotify does not appear in the device list, follow [Spotify's device discovery guide](https://developer.spotify.com/personal/documentation/soloist/tutorials/getting-started) to check that both devices are on the same local network and that no VPN or firewall is blocking device discovery.
- Soloist startup errors display diagnostic messages from `state/soloist.log` excluding shutdown notices. Redact API keys and account information before sharing logs.

## Manual Installation

You can also place the executable manually in one of the following locations:

- **Windows**: `%LOCALAPPDATA%\rorotify\soloist\soloist.exe` (or in the same folder as `rorotify.exe`)
- **macOS**: `~/Library/Application Support/rorotify/soloist/soloist` (or in the same folder as the `rorotify` executable)
- **Linux**: `~/.local/share/rorotify/soloist/soloist` (or in the same folder as the `rorotify` executable)

Setting `ROROTIFY_SOLOIST_BIN` hides the in-app installation button. If the executable is found only in the application's directory or on `PATH`, it is shown as an external installation. Clicking **Install** installs a new copy into the app data folder while keeping the existing external binary.

## Audio Quality

The option selected under **Settings → Playback → Audio quality** is saved to `audio_quality` under `[playback]` in `config.toml`. Existing configurations that omit this key also default to Lossless.

| Option | Config value | Requested quality |
| --- | --- | --- |
| Lossless | `lossless` | Requests lossless playback on supported tracks. Default in Rorotify. |
| Very high | `very_high` | Approx. 320 kbps |
| High | `high` | Approx. 160 kbps |
| Normal | `normal` | Approx. 96 kbps |
| Spotify default | `default` | Restores quality keys overwritten by Rorotify and follows Spotify's settings. |

Changes saved in Settings or edited in the config file take effect the next time Rorotify starts Soloist. The currently playing track is not interrupted, and the local queue applies the new setting starting with the next track. External Spotify Connect devices and already-running external Soloist instances are not modified. Each Gam participant chooses their own audio quality on their device.

To prevent reusing previously cached audio when playing the same track at a different quality, audio cache paths are separated per quality tier. Before starting Soloist, Rorotify backs up `cache/Storage/index.dat` from the state directory into `rorotify-audio-indexes` per quality and restores the index for the selected quality. Selecting Spotify default reuses the original cache path and index. Switching between multiple quality settings can increase disk usage for cached audio.

This feature is experimental and relies on Soloist's unofficial settings format, so its behavior may change with Soloist updates. The displayed option represents the requested quality; actual stream quality depends on [track availability, plan, network, and device support](https://support.spotify.com/kr-ko/article/lossless-audio-quality/). Even with Lossless selected, a lossy stream may still play.

Rorotify modifies only audio quality keys in Soloist's `state/settings/prefs` and `state/settings/Users/*/prefs`. It records the original values and the last requested quality in `rorotify-audio-quality.json` in the same directory as each prefs file. All other settings are preserved and each file is replaced atomically. When Spotify default is selected, keys that did not originally exist are removed on the next start, while values subsequently changed manually are preserved.

## Launch and Shutdown

Soloist is launched using `soloist.api_key` from `~/.config/rorotify/credentials.toml`. `config.toml` and `themes.toml` control the client's display settings; Soloist launch options cannot be changed through config files.

- The executable is searched in this order: `ROROTIFY_SOLOIST_BIN`, `rorotify/soloist/soloist` (`soloist.exe` on Windows) inside the app data directory, the directory containing the `rorotify` executable, and `PATH`.
- Pairing sessions are stored in `rorotify/soloist/state` under the app data directory, and audio plays through the system default output device.
- The local WebSocket connects over a loopback address using an OS-assigned port.
- Initial pairing and state queries use Spotify Connect mode.
- During local queue playback, Soloist plays only the selected track with `--single-track`. The full queue is not sent to Soloist.
- Rorotify selects the next item when the process exits successfully near the end of the track. After Soloist acknowledges a pause, Rorotify checks the process log for a playback progress timeout on exit. A matching diagnostic enables [resume after a timeout](../playback/play-pause.md).
- Pause, resume, and seek commands wait for acknowledgements and preserve playback events to update the UI.
- When the last window closes or the app exits normally, playback tasks stop and the app waits for any Soloist process it spawned to terminate. Externally launched Soloist instances keep running. If connected to an external process, the app does not start local queue playback and notifies the user.

Single-track mode does not support Spotify remote control or playback transfer. Stop local queue playback to select a device again. See [Single-Track Mode](https://developer.spotify.com/documentation/soloist/features#single-track-mode).
