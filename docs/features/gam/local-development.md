# Local Gam Execution and Verification

[🇺🇸 English](local-development.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](local-development.ko-KR.md)

## Running the Server

The server's `--version` flag prints the version and exits before binding any network listeners. [Release images](../../development/release/publishing.md) display the server tag version, while untagged builds display `dev`.

Run the following from the project root:

```sh
mise run apps:server:build
mise run apps:server:test
GAM_ALLOW_PRIVATE_PEERS=true ./target/rorotify-server
```

In another terminal, run `curl http://127.0.0.1:8787/health` to verify the server health response. This checks only whether the control API is running; it does not verify TURN relay connectivity or MLS joins.

| Environment Variable | Default | Purpose |
| --- | --- | --- |
| `GAM_LISTEN` | `127.0.0.1:8787` | Listen address for the control API and WebSocket |
| `GAM_TURN_LISTEN` | `127.0.0.1:3478` | UDP/TCP listen address for STUN/TURN |
| `GAM_TURN_PUBLIC_IP` | `127.0.0.1` | TURN IP address advertised to clients |
| `GAM_ALLOW_PRIVATE_PEERS` | Unset | When `true`, allows TURN relaying to localhost and private network peers |
| `GAM_ORIGIN` | Unset | Exact browser Origin to allow when permitting browser origins |

Allow private-network relaying as shown above only for local testing. When testing with another device on a local network, set the server listen address and advertised TURN IP to the actual LAN address and update the client's server URL accordingly. TURN relay uses UDP ports `49152` through `49252`. In production, the control connection is exposed as HTTPS/WSS behind a TLS termination endpoint; see [Gam Server Deployment](../../deploy/server.md) for EC2 and Tailscale configuration.

## Connecting the Client

Apply the following settings in `config.toml`. Leaving `username` empty uses the authenticated Spotify display name, and leaving `avatar` empty uses an initial-letter avatar derived from the display name. `avatar` accepts an HTTPS image URL or a PNG/JPEG data URI. Profiles can be saved from the Gam dropdown even before joining a group; changing the profile while in a group also updates the active session. Changes to the server URL take effect starting from the next Gam session.

```toml
[gam]
server_url = "ws://127.0.0.1:8787/v1/connect"

[gam.profile]
username = ""
avatar = ""
```

```sh
mise exec -- cargo run -p rorotify
```

After completing Spotify authentication and profile retrieval, start a group from the `Gam` menu. On another client, paste the invite URL into `Join by Invite URL`. Use the participants and permissions screen to transfer host ownership or adjust individual permissions. Adding tracks and playback controls in Gam target the active shared queue and take effect only after receiving the committed state. Actual audio playback on each participant's device requires Soloist authentication on that device.

To open app invite URIs directly on macOS, launch the app bundle with the registered URL scheme:

```sh
mise run apps:client:bundle
open target/debug/rorotify.app
```

On other platforms, pasting the invite URL is also supported. Passing `rorotify://gam/…#invite=…` as a command-line argument works as well, but pasting the URL in-app is preferred because the invite secret can be exposed in shell history or process arguments. Never record invite URLs in logs or test output.

## Automated Verification

```sh
mise exec -- cargo test --workspace
mise exec -- cargo clippy --workspace --all-targets --all-features -- -D warnings
mise run apps:server:test
mise run apps:server:build
ROROTIFY_GAM_SERVER_BIN="$PWD/target/rorotify-server" mise exec -- cargo test -p rorotify-gam --test network -- --ignored --skip deployed_ --nocapture
```

The local network verification suite spawns a separate server process and tests joining, permission denial and updates, adding tracks, seeking and pausing, initial committed state sync for new participants, FIFO succession, and manual host transfer over both direct DataChannel and forced TURN connections. It also verifies direct connections to a playing group when STUN/TURN addresses do not respond, join timeout for participants requiring relay, pending list cleanup after join cancellation, and retry behavior. These tests do not play real Spotify audio; because they require network access and spawning external processes, they are run explicitly.

Client playback control tests verify path isolation between Gam requests and local Soloist commands, permission checks, preservation of the local queue file, and prevention of automatic local playback upon leaving Gam.
