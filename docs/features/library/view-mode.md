# Grid and Table Views

[🇺🇸 English](view-mode.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](view-mode.ko-KR.md)

## View Modes

Albums and Playlists lists, as well as the All, Artists, Albums, and Playlists tabs in Explore, can switch between Grid and Table views. Track detail lists and the Tracks tab in Explore are always displayed as a table. Grid view shows cover art, title, and secondary information, and Table view also displays album artwork on each row.

The selected view mode is saved to `library.view_mode` in `config.toml` and restored on restart. Only visible rows are rendered, and cached album artwork is reused when loading additional pages or switching view modes.

## Artwork Resolution and Loading

Rorotify selects the highest-resolution cover image provided by Spotify. Preserving the original aspect ratio, it downscales the image so the longer edge is at most 320 pixels and generates progressively smaller mip levels. The level matching the display size and screen scale is selected, and if the required resolution exceeds the upper limit, the largest level is scaled up.

The library, search results, sidebar, playback bar, and queue share the [artwork cache](../settings/config-files.md#artwork-cache). Concurrent requests for the same image URL are merged into one, and images are looked up in memory and then on disk so only needed images are downloaded. Expired images are displayed immediately when allowed by the server's cache policy and refreshed in the background.

The library, sidebar, and queue prioritize requesting covers currently visible on screen. When caching is enabled and memory headroom is available, nearby items above and below the viewport are prefetched first. In-flight requests that scroll out of range are cancelled, multiple covers arriving in quick succession are applied together, and off-screen covers arriving alone do not redraw the list.
