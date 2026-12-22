# Rorotify

https://github.com/user-attachments/assets/553f6866-c19c-47c6-9c65-f919123a1dfb

[🇺🇸 English](README.md) / [🇨🇳 &#x7B80;&#x4F53;&#x4E2D;&#x6587;](docs/README.zh-CN.md) / [🇯🇵 &#x65E5;&#x672C;&#x8A9E;](docs/README.ja-JP.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](docs/README.ko-KR.md)

## Contents

- [Overview](#overview)
- [Download and authentication](#download-and-authentication)
- [Build and run](#build-and-run)
- [Contributing](#contributing)
- [License](#license)

![Rorotify screenshot](docs/screenshots/client-1.png)

![Rorotify screenshot](docs/screenshots/client-2.png)

## Overview

### Client

Rorotify (`R(ust) + (G)o`) is a native Spotify desktop client built with **Rust and GPUI**.

- [**TOML configuration**](docs/features/settings/config-files.md): customize appearance and playback, and reuse the same setup across devices.
- [**Vim-like keybindings**](docs/features/settings/keybindings.md): edit the queue from the keyboard (`/` to search, `h`/`j`/`k`/`l` to navigate, `a` to add).

### Gam?

[Gam](docs/features/gam/_index.md) (`Go + Jam`) lets you invite friends by URL or QR code to sync the queue and playback position while each device plays from Spotify.

The [Go Gam server](docs/features/gam/connection.md) coordinates WebRTC P2P connections via STUN (with TURN relay fallback), and messages are [end-to-end encrypted](docs/features/gam/security.md) using MLS over DTLS (ML-KEM-768, X25519, ChaCha20-Poly1305, ML-DSA-44).

## Download and authentication

### Download

```bash
# homebrew
brew tap gymynnym/tap
brew trust --cask gymynnym/tap/rorotify
brew install --cask gymynnym/tap/rorotify
xattr -dr com.apple.quarantine /Applications/rorotify.app
# scoop
scoop bucket add gymynnym https://github.com/gymynnym/scoop-bucket
scoop install gymynnym/rorotify
```

- **Client**: [Latest release](https://github.com/gymynnym/rorotify/releases/latest)
- **Server**: [GHCR image](https://github.com/gymynnym/rorotify/pkgs/container/rorotify-server)

> [!IMPORTANT]
> Local playback requires [Spotify Soloist](https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates). Install or update it in **Settings → Playback**, or place the binary beside `rorotify` (`ROROTIFY_SOLOIST_BIN` and `PATH` are also supported).

### Authentication

1. Launch Rorotify and enter your [Spotify Dashboard](https://developer.spotify.com/dashboard) Client ID (Redirect URI: e.g. `http://127.0.0.1:43821/callback`, any port with `/callback` works) and optional [Soloist](https://developer.spotify.com/dashboard/soloist) API key.
2. Click **Sign in with Spotify** to finish [PKCE login](docs/features/integration/spotify-web-api.md) in your browser.
3. (Optional, local playback) Select `Rorotify` in Spotify on the same network to [pair Soloist](https://developer.spotify.com/personal/documentation/soloist/concepts/authentication#spotify-connect-login).

## Build and run

Install [mise](https://mise.jdx.dev/getting-started.html), then build the client and server from the repository root:

```sh
mise trust
mise install
mise run build
```

- **Client**: Run `./target/debug/rorotify` (`target/debug/rorotify.exe` on Windows); missing [config files](docs/features/settings/config-files.md) are generated in `~/.config/rorotify/`.
- **Self-hosting the Gam server**: Only needed if you host your own server instead of the default endpoint. Deploy the [GHCR image](https://github.com/gymynnym/rorotify/pkgs/container/rorotify-server) via the [deployment guide](docs/deploy/server.md), or run `GAM_ALLOW_PRIVATE_PEERS=true ./target/rorotify-server` for [local testing](docs/features/gam/local-development.md).

## Contributing

See the [contributing guide](CONTRIBUTING.md) for development setup, checks, and pull requests.

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
