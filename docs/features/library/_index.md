# Library

[🇺🇸 English](_index.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](_index.ko-KR.md)

Rorotify fetches your saved albums and playlists through the Spotify Web API. Selecting an album or playlist displays its track list, and you can search within the current list. In Explore, you can search across all albums, playlists, and tracks on Spotify.

- [Albums and Playlists Tabs](library-tabs.md)
- [Track List Details](details.md)
- [Grid and Table Views](view-mode.md)
- [Search](search.md)

Library queries run on a worker thread separate from playback processing. Lists are fetched page by page, and only the rows visible on screen are rendered. The library, search results, sidebar, playback bar, and queue share the [artwork cache](../settings/config-files.md#artwork-cache). Concurrent requests for the same image URL are merged into one. Images are looked up in memory and then on disk, downloading only what is needed. Expired images are displayed immediately when allowed by the server's cache policy and refreshed in the background.

Loading, empty, and error states are handled distinctly. Failed queries can be retried, and stale responses arriving after navigating to another view are ignored. Browsing lists never modifies the playback queue. Track play and enqueue actions connect to the [Rorotify local queue](../playback/queue.md).
