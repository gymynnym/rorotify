# Configuration Files

[🇺🇸 English](config-files.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](config-files.ko-KR.md)

Rorotify stores user configuration as TOML files under `~/.config/rorotify/` and runtime state under `~/.local/state/rorotify/`. You can override the `config.toml` path with the `ROROTIFY_CONFIG` environment variable; `keybindings.toml` and `themes.toml` are resolved from the same directory. See the [example configuration](../../../apps/client/config/config.example.toml) for the full layout.

## File Locations and Startup

| Path | Role | Live Reload |
| --- | --- | --- |
| `~/.config/rorotify/config.toml` | General appearance, window, library, playback, cache, Gam, and update settings | Yes |
| `~/.config/rorotify/themes.toml` | Custom light and dark theme presets | Yes |
| `~/.config/rorotify/keybindings.toml` | Custom [cursor and keybindings](keybindings.md) | Yes |
| `~/.config/rorotify/credentials.toml` | Static credentials (`spotify.client_id`, `soloist.api_key`) | No |
| `~/.local/state/rorotify/credentials.toml` | Refreshed `spotify.session` tokens | Managed by app |
| `~/.local/state/rorotify/queue.toml` | Persisted [playback queue](../playback/queue.md) | Managed by app |
| `~/.local/state/rorotify/update.toml` | [Automatic update](updates.md) check cache | Managed by app |
| `~/.local/state/rorotify/themes.toml` | Applied bundled theme addition history | Managed by app |
| `~/.cache/rorotify/artwork/` | Disk [artwork cache](#artwork-cache) | Managed by app |

On startup, Rorotify creates only the missing files among `config.toml`, `themes.toml`, `keybindings.toml`, and `credentials.toml` in `~/.config/rorotify/` using the [default configuration examples](../../../apps/client/config/). State files under `~/.local/state/rorotify/` and any required parent directories are created automatically.

If `~/.config/rorotify/credentials.toml` has invalid TOML syntax, if `spotify.client_id` is empty or does not match the 32-character hexadecimal format, or if a provided `soloist.api_key` does not match the valid key format, the app displays a credentials input form on startup. Each input field is masked (`masked`) and pre-filled with any readable existing value, accompanied by links to the relevant dashboards and brief guidance. Saving preserves existing comments, updates the file atomically, and proceeds to Spotify sign-in.

## Saving and Live Reload

The app watches `config.toml`, `themes.toml`, and `keybindings.toml`. When you save changes in an external editor, updated settings apply immediately to the running app, and omitted keys fall back to their defaults. `credentials.toml` is excluded from file watching.

Each watched file is validated independently. If a file has invalid syntax or values, Rorotify keeps the last valid configuration for that file and displays an error. If a file is already invalid at startup, defaults are applied. Saving a fixed file reloads the valid configuration and clears the error notice.

Library tab selection, view mode, sidebar collapse state, local playback volume, and window position auto-save on direct interaction. During auto-save, Rorotify updates only the keys it modified against the latest file on disk, preserving existing comments and unknown keys; if the same key is edited externally while an auto-save is pending, the external value takes precedence. Values currently being edited in the Settings dialog are preserved, and saving is aborted if the same key was changed differently on disk so you can reopen the dialog to inspect the latest values. All config writes use temporary file creation and atomic replacement with Unix permissions restricted to owner read/write.

Some settings take effect on the next lifecycle event rather than retroactively: `window.x` and `window.y` are applied on the next window restoration, and changing `gam.server_url` keeps any active Gam group alive and applies on the next connection.

## Configuration Keys

| Key | Behavior and Allowed Range |
| --- | --- |
| `window.zoom` | UI zoom factor. Defaults to `1.0`; accepts values from `1.0` to `2.0`. |
| `window.restore_bounds` | Restore window size and position |
| `window.width`, `window.height` | Window size: width `1080`–`16384`, height `600`–`16384` |
| `window.x`, `window.y`, `window.maximized` | Position and maximized state saved when moving or resizing the window |
| `appearance.locale` | UI language: `system` (default), `en-US`, `ko-KR`, `ja-JP`, or `zh-CN` |
| `appearance.theme` | `system`, `light`, or `dark` |
| `appearance.font_family` | When empty, [IBM Plex Sans is automatically selected for the active language](../design/typography.md). Specifying an installed or bundled font name prioritizes that font across the UI and track metadata. |
| `appearance.font_size` | Font size, `8`–`24` |
| `appearance.opacity` | Background opacity, `0`–`1` |
| `appearance.background_blur` | Window background blur |
| `appearance.animations` | App-wide animations. The default `true` respects the OS reduced-motion setting; `false` disables animations. |
| `themes.light`, `themes.dark` | Light/dark theme preset names defined in `themes.toml`. When empty, the default theme is used. Legacy `[colorscheme]` is still accepted as an alias. |
| `effect.active` | [Effect selection](../design/effects.md#selection-and-configuration) |
| `effect.<effect_key>.*` | Per-effect parameters; see the [effect specification](../design/effects.md) for supported keys and ranges |
| `sidebars.library.collapsed`, `sidebars.queue.collapsed` | Collapsed state of each sidebar |
| `sidebars.library.width`, `sidebars.queue.width` | Expanded sidebar width, `160`–`480` |
| `library.home_destination` | Destination opened by the sidebar home button: `explore`, `albums` (default), `playlists`, or `liked_songs` |
| `library.selected_tab` | `albums` or `playlists` |
| `library.view_mode` | `grid` or `table` for library browsing and search views. Detail track lists always use list view. |
| `playback.audio_quality` | [Local audio playback quality](../integration/soloist.md#audio-quality). Requests `lossless` when omitted. `default` restores Spotify's existing setting. Also supports `normal`, `high`, and `very_high`. |
| `playback.volume` | [Local playback volume](../playback/volume.md), integer `0`–`100` (default `50`). Auto-saved on local volume changes and preserved across tracks and restarts. |
| `playback.progress_bar_size` | Width ratio of the progress bar area, `0`–`1` |
| `playback.external_device_queue` | Whether to send the upcoming queue along with the current track when switching to or playing on an external device (default `true`). When `false`, only the current track is sent. |
| `cache.artwork.enabled` | Whether the album artwork cache is enabled |
| `cache.artwork.memory_size_mb` | Memory cache limit, positive integer in MB |
| `cache.artwork.disk_size_mb` | Disk cache limit, positive integer in MB |
| `gam.server_url` | `ws`/`wss` URL of the Gam control server |
| `gam.profile.username` | Gam display name; uses your Spotify username when empty |
| `gam.profile.avatar` | HTTPS image URL or PNG/JPEG data URI; uses an initial-letter avatar from your display name when empty |
| `gam.permissions.*` | Default permissions granted to members when starting a new Gam group (`add`, `remove`, `reorder`, `shuffle`, `play`, `pause`, `skip`, `seek`, `repeat`; all default to `true`) |
| `updates.check_on_startup` | Whether to check GitHub Releases for client updates on startup (default `true`). See [Automatic Updates](updates.md). |

UI zoom (`window.zoom`) can be adjusted from the Window/Appearance settings or with [keybindings](keybindings.md). Zoom changes made via keybindings apply immediately and auto-save while preserving window dimensions and `appearance.font_size`. When higher zoom narrows the available space, Rorotify adjusts the displayed sidebar widths and grid column count, and displays the artist or owner beneath the title in list view.

## Themes (`themes.toml`)

You can define multiple custom themes in `~/.config/rorotify/themes.toml` using `[<name>.light]` and `[<name>.dark]` sections. See the [themes example](../../../apps/client/config/themes.example.toml), which includes `[christmas.light]` and `[christmas.dark]` presets combining green, red, black, and white accents. Theme selection is independent of [effects](../design/effects.md). Each section supports color fields (`*_color`), corner radius (`radius` and `radius_lg`, `0`–`32` px), and shadows (`shadow`, `true` or `false`).

```toml
[catppuccin-mocha.dark]
radius = 6
radius_lg = 8
shadow = true
bg_color = "#1e1e2e"
fg_color = "#cdd6f4"
primary_color = "#89b4fa"
```

Specify the light and dark theme names under `[themes]` in `config.toml`:

```toml
[themes]
light = "catppuccin-latte"
dark = "catppuccin-mocha"
```

Omitted properties follow the GPUI Kit defaults (`radius = 6`, `radius_lg = 8`, `shadow = true`). If `radius` is set without `radius_lg`, `radius_lg` derives automatically (`0` when `radius = 0`, otherwise `radius + 2`). Modifying colors, radii, or shadows in the active theme reflects immediately across both GPUI Kit components and app surfaces.

When a newer version adds bundled themes such as `christmas`, startup appends each newly added theme once to an existing valid `themes.toml` if that theme name is not already defined, preserving existing comments and custom themes. Applied additions are recorded in `~/.local/state/rorotify/themes.toml`, so themes you remove later are not re-added on subsequent launches. If `themes.toml` is invalid at startup, the file is left unchanged and pending additions are applied after you fix it and restart.

## Artwork Cache

Enable or disable the artwork cache and adjust its capacity limits in the `Performance` tab of the Settings dialog. Memory usage is estimated by summing the pixel sizes of images scaled up to 320 pixels on the long edge together with their downscaled mip levels. Prefetched images are also subject to the memory limit. Disk usage includes original images and metadata. Disk reads, integrity checks, decoding, and resizing run in parallel across multiple threads. Disabling the cache stops prefetching while preserving existing disk files without reusing them until re-enabled.

The Clear cache button immediately clears the memory cache and deletes disk files regardless of whether settings are saved. Images currently needed on screen remain visible until they leave the screen, after which they are released. On-screen display images are allowed independently of the cache limit.

On all operating systems, original JPEG/PNG files and JSON files containing expiration timestamps and validation metadata are stored under `~/.cache/rorotify/artwork/` relative to the user's home directory. Files are named using the full SHA-256 hash of the image URL and organized into subdirectories by the first two hex characters. Corrupted files are deleted and re-downloaded. When disk usage exceeds the limit, the least recently used entries are evicted first.
