# Gam

[🇺🇸 English](_index.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](_index.ko-KR.md)

Gam is Rorotify's built-in group listening feature, similar to Spotify Jam. The feature name in the UI is fixed as `Gam`, preserving capitalization. Documentation and user-facing guidance also refer to it as Gam.

This document and its linked specifications serve as the implementation reference. The client's Gam menu, URL/QR invitations, participant avatars, and permissions screen use the connection engine and shared queue. The Go server handles signaling, STUN/TURN, and group coordination. See [Local Execution and Verification](local-development.md) for local development setup, and [Gam Server Deployment](../../deploy/server.md) for EC2 and Tailscale configuration.

## Participants and Entry Conditions

Everyone in a group is called a participant. Participant roles are divided into host and member. The group creator becomes the initial host, and up to 5 participants (including the host) can join. Successful Spotify authentication and profile retrieval are required to enter both Rorotify and Gam. Anonymous entry is not provided as a fallback for profile lookup failures.

Each participant plays audio locally on their own device via Soloist. The host decides the ordering of shared state changes and serves as the playback reference. Audio streams themselves are never transmitted between participants.

## Group Lifetime and Storage Scope

- The creating client independently generates the group identifier and the invite secret.
- Participants join using the invite details from a URL or QR code without entering a separate password.
- Participant ordering is managed as a FIFO queue based on the join order committed by the server.
- The host can transfer their role to another member. If the host leaves, the remaining participant with the earliest join order automatically succeeds as host.
- When the last participant leaves, the group is destroyed. Destroyed groups are not restarted or restored.
- Forced kicks and access bans are not implemented. A participant who leaves can rejoin using valid invite credentials.
- The Gam queue, playback state, participant profile replicas, and MLS cryptographic state are kept solely in client memory. They are never persisted to files or databases.
- The local queue and Gam queue are kept separate. Gam changes are never saved to `queue.toml` or automatically mirrored into the local queue.
- The server holds connection state and commit record metadata strictly in memory. Group recovery across server restarts is not supported.

## Detailed Specifications

- [Participant Profile](profile.md)
- [Client Connections and Connection Expiration](connection.md)
- [Post-Quantum E2EE and Secret Management](security.md)
- [Gam Invitation and Joining](invitation.md)
- [Shared Queue and Change Commits](shared-queue.md)
- [Playback Position Synchronization](playback-sync.md)
- [Host Transfer and Automatic Succession](host-transfer.md)
- [Per-Participant Permissions](queue-permissions.md)
- [Local Execution and Verification](local-development.md)

## Implementation Verification Criteria

- Participants join and synchronize state using the same MLS ciphersuite over both direct DataChannel connections and TURN-relayed connections.
- Server-received data and logs never expose the invite secret, plaintext queue, plaintext profiles, or MLS private keys.
- Unauthorized requests, duplicate requests, requests from prior host epochs, and tampered messages are rejected.
- Even if the host terminates right before or after a commit, the last committed state and FIFO succession are determined consistently.
- Recovering within the connection grace period preserves join order, while rejoining after confirmed departure registers the participant at the end of the FIFO order.
- Joins exceeding the capacity limit are rejected, and non-existent groups and participant ID collisions return the same error.
- Joining and leaving Gam never modifies the local queue file, and leaving Gam does not automatically start local playback.
- Clients never silently downgrade to an unsupported ciphersuite or display placeholder invites as real invites.
