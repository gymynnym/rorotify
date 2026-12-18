# Settings Dialog

[🇺🇸 English](dialog.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](dialog.ko-KR.md)

Open the Settings dialog using the settings button on the right side of the top bar or with `Cmd+,` (`Ctrl+,` on Windows and Linux). Each tab exposes the following settings and actions:

- **Appearance**: `appearance`, `themes`, [`effect`](../design/effects.md#selection-and-configuration), `library`
- **Window**: `window`, `sidebars`
- **Playback**: `playback` settings, [Device Selection](../playback/device-selection.md), [Audio Quality](../integration/soloist.md#audio-quality), and [Soloist installation and updates](../integration/soloist.md)
- **Performance**: `cache`
- **Gam**: `gam`
- **Updates**: `updates` settings, version check, and [in-app client updates](updates.md)

Saving writes the settings to `config.toml` and applies changes to the UI after the file write succeeds; Cancel and `Escape` discard edits. Device switching and Soloist installation start immediately when clicked and continue even if the Settings dialog is closed. See [Configuration Files](config-files.md) for all keys and live reload behavior.
