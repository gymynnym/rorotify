# Spotify Web API Integration

[🇺🇸 English](spotify-web-api.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](spotify-web-api.ko-KR.md)

Rorotify uses `spotify.client_id` from `~/.config/rorotify/credentials.toml` and `spotify.session` from `~/.local/state/rorotify/credentials.toml`. If the stored session includes a `client_id`, that value takes precedence. Startup validation and the initial credentials input form are covered in [Configuration Files](../settings/config-files.md).

## Authentication and Token Refresh

- If no saved session exists, click **Sign in with Spotify** on the authentication screen to start browser-based PKCE authorization. A local callback server tries sequential loopback ports starting at `http://127.0.0.1:43821/callback` (falling back to an OS-assigned ephemeral loopback port if the range is busy), exchanges the authorization code for tokens, and automatically saves them to `~/.local/state/rorotify/credentials.toml`. Because Spotify PKCE accepts dynamic loopback ports, any registered `http://127.0.0.1:<port>/callback` URI in the Spotify Developer Dashboard works.
- Authentication uses `access_token`, `refresh_token`, and `expiry`, refreshing the token when it expires or is rejected.
- Refreshed sessions are saved atomically to the credentials state file while preserving other entries.
- Token refreshes across library and playback worker threads are serialized, and sessions refreshed by another thread are reused.

## API Usage

- [Artist Details](../library/artists.md) uses `GET /v1/artists/{id}` for profiles, `GET /v1/artists/{id}/albums` with `include_groups` for releases, and `GET /v1/search` with an artist filter for tracks.
- The client requests saved albums, playlists, detail track lists, and artist/album/playlist/track search results page by page. Liked tracks, saved albums, followed playlists, and playlist deletions are updated through `/v1/me/library`, new playlists are created through `POST /v1/me/playlists`, playlist details are updated through `PUT /v1/playlists/{id}`, and editable playlist tracks are modified through `/v1/playlists/{id}/items`. See [Library](../library/_index.md).
- The client queries the current playback state and available devices, and sends play/pause, seek, volume, and device transfer requests. It does not read or modify the Spotify queue. It also fetches the user's display name from their profile to show in the sidebar.
- Network requests run on dedicated worker threads and honor rate-limit retry delays. Bodyless `PUT`, `POST`, and `DELETE` requests explicitly send `Content-Length: 0` to avoid HTTP 411 responses; library item URIs remain in the query string.

## Authorization Scopes

During [Spotify PKCE authorization](https://developer.spotify.com/personal/documentation/web-api/concepts/authorization-code-pkce-flow), Rorotify requests the [scopes](https://developer.spotify.com/personal/documentation/web-api/concepts/scopes) required for its features. The `scope` parameter is space-delimited.

- Reading playback state and devices requires `user-read-playback-state`; [playback control](https://developer.spotify.com/documentation/web-api/reference/start-a-users-playback) requires `user-modify-playback-state` and Spotify Premium.
- Reading saved albums and liked songs requires `user-library-read`, saving or removing liked songs and albums requires `user-library-modify`, reading private playlists requires `playlist-read-private`, reading collaborative playlists requires `playlist-read-collaborative`, and creating, editing, deleting, following, or unfollowing playlists requires `playlist-modify-public` and `playlist-modify-private`.
