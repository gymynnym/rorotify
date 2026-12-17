# Client Connections and Connection Expiration

[🇺🇸 English](connection.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](connection.ko-KR.md)

P2P connectivity is a mandatory requirement. Queue and playback state exchange between participants is never replaced by WebSocket message relaying through the server. Participants connect to one another over WebRTC DataChannels, forming a full mesh in which every pair of participants maintains a connection.

Direct connection paths are discovered via ICE/STUN, falling back to TURN relay when direct communication is impossible. Both paths apply [post-quantum MLS](security.md) on top of DataChannel DTLS. TURN only forwards encrypted packets and never decrypts queues or profiles. [ICE Standard](https://www.rfc-editor.org/rfc/rfc8445.html), [DataChannel Standard](https://www.rfc-editor.org/rfc/rfc8831.html)

## Server Role

`apps/server` is implemented in Go using Gin and `pion/turn`. Gin handles the HTTPS/WSS control API and signaling, while `pion/turn` provides STUN/TURN. Actual transfer of profiles and queues happens over P2P. [Pion TURN](https://github.com/pion/turn)

Server startup, shutdown, and environment variable handling live in `apps/server/main.go`. Internal server packages are structured as follows:

| Path | Role |
| --- | --- |
| `internal/control` | Health checks, rate limiting, WebSocket connections, and message I/O |
| `internal/gam` | Joining and reconnection, host succession, group state broadcasts, acknowledgment verification, and change commits |
| `internal/relay` | STUN/TURN listeners, relay allow-scopes, and ephemeral credential issuance and verification |

The information handled by the server consists of the group routing identifier, per-run participant IDs and public keys, join order, connection state, host epoch, and commit records. Commit records contain the revision, ciphertext hash, and signed acknowledgments. Invite secrets, message decryption keys, plaintext queues, and plaintext profiles are never sent to the server.

The server is the trusted coordinator for join ordering, host selection, and change commits. While content confidentiality is protected by client-side E2EE, continued group coordination without the server is not guaranteed. If the control connection to the server is lost, new change commits halt. When the last participant leaves, the group is destroyed and is never restarted or restored. When the server restarts, in-memory groups are discarded and existing clients do not arbitrarily restore them.

In production, the control API uses HTTPS/WSS. TURN credentials are short-lived and isolated from E2EE keys. Hiding connection metadata such as IP addresses and traffic sizes is outside the scope of E2EE guarantees.

## Join Wait and Connection Negotiation

When creating a WebRTC offer or answer, the client gathers ICE candidates for up to 3 seconds each. Even if the STUN/TURN server does not respond, the client attempts a direct connection using the addresses gathered during that window. Including candidate gathering on both sides, signaling, and DataChannel setup, each connection attempt is allowed up to 14 seconds. If the channel does not open, a new connection is negotiated.

If join approval and self-profile synchronization do not complete within 30 seconds after receiving the initial group state from the server, the participant displays an error and requests departure. The same rule applies to a group where only the host is present. Receiving messages from the server or host does not extend the join wait timeout. The host cleans up join procedures for participants who disappear from the pending list.

## Connection States

Connection states are classified as `active`, `reconnecting`, and `left`. The timers below are Gam application policies and are distinct from internal ICE and STUN consent timers.

| Condition | Handling |
| --- | --- |
| Healthy connection | Exchange authenticated heartbeats at 1-second intervals. |
| 3 seconds elapsed since last healthy response | Transition to `reconnecting` and attempt direct/TURN reconnection. |
| 15 seconds elapsed since last healthy response | Confirm departure. |
| Leave button or graceful shutdown | Immediately request own departure. |
| Recovery before confirmed departure | Preserve existing participant ID and FIFO join order. |
| Rejoining after confirmed departure | Treat as a new join and append to the end of the FIFO order. |

The total deadline until departure is 15 seconds from the last healthy response—entering `reconnecting` does not add another 15 seconds. Failure of a single peer connection alone does not cause the group to remove a participant. The system checks valid Gam communication paths and the server control connection state, and the server commits any membership state transition.

A reconnecting participant remains counted toward capacity and join order until departure is confirmed. Unconfirmed changes are never displayed as committed. Once departure is confirmed, the participant's connections and per-group secrets are cleaned up, and an MLS key update proceeds to reflect the membership change. [Change Commits](shared-queue.md), [Host Succession](host-transfer.md)
