# Rorotify Architecture

[🇺🇸 English](ARCHITECTURE.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](ARCHITECTURE.ko-KR.md)

Rorotify is a low-memory native Spotify client built with Rust and GPUI Kit.

## Directory Structure

- `apps/`: Executable applications
  - `client/`: Rust native client
  - `server/`: Go Gam server
- `crates/`: Shared Rust crates
  - `core/`: Shared track, playback state, and queue domain
  - `gam/`: P2P and MLS-based Gam session engine
- `scripts/`: Development and release automation scripts
  - `bundle/`: Client bundling, release notes, and server Docker tag utilities
  - `hooks/`: Git hook checks
- `docs/`: Project documentation
  - `deploy/`: Server deployment guides
  - `features/`: Detailed feature documentation
  - `development/`: Development environment, verification, and release documentation

Each documentation folder's `_index.md` serves strictly as an entry index, containing only a title, language links, a one-line summary, and a bullet list linking the folder's detail documents.

## Features

| Feature | Description |
| --- | --- |
| [Integration](features/integration/_index.md) | Connects the client to the Spotify Web API and Soloist. |
| [Design](features/design/_index.md) | Defines the interface layout, color themes, fonts, background blur, opacity, and effects. |
| [Settings](features/settings/_index.md) | Uses local configuration files. |
| [Playback](features/playback/_index.md) | Controls playback, displays the current track, and manages its own queue. |
| [Library](features/library/_index.md) | Browses artists, albums, and playlists, and searches the library and Spotify catalog. |
| [Gam](features/gam/_index.md) | Synchronizes the queue and per-participant playback state over P2P with post-quantum MLS. |

## Development

See the [development documentation](development/_index.md) for environment setup, linting, formatting, testing, dependency auditing, CI, releases, and Git hooks.
