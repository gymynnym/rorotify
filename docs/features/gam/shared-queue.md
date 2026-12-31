# Shared Queue and Change Commits

[🇺🇸 English](shared-queue.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](shared-queue.ko-KR.md)

The Gam queue is separate from the local queue. Track identifiers and metadata, queue item IDs, playback order, the current item, and playback control state are encrypted with [post-quantum MLS](security.md) and shared over P2P. Each entry receives an item ID distinct from the track URI so the same track can be queued multiple times.

Client memory holds the current committed state, uncommitted candidates, and metadata needed for succession. None of this is written to `queue.toml`, config files, or databases, and the Gam queue is never automatically copied into the local queue.

## Change Requests

Members send control requests to the host. The host verifies the authenticated sender and [permissions](queue-permissions.md), then determines the order of changes. Clients apply only committed changes to the active shared state while displaying in-flight requests separately.

The host computes shuffle order and distributes the resulting sequence of item IDs; clients never run independent random shuffles locally. Manual reordering disables shuffle, matching local queue behavior. Removal, reordering, and shuffling operate on upcoming items and never arbitrarily remove the currently playing item.

The host processes a range removal or move as one request. If the requested IDs no longer form a contiguous range in the same order among upcoming tracks, the host rejects the entire request.

## Versions and Identifiers

| Value | Meaning |
| --- | --- |
| `membership_version` | Version of the participant set committed by the server |
| `host_epoch` | Epoch incremented whenever host authority changes |
| `revision` | Sequence number of committed shared state |
| `request_id` | Identifier preventing duplicate application of a control request |
| MLS cryptographic epoch | Cryptographic state epoch managed by MLS, distinct from `host_epoch` |

Each change binds to the previous committed revision, participant set, and host epoch. Duplicate requests and messages from stale epochs are never re-applied. If permissions changed since a request was sent, it is re-validated against the current committed state.

## Change Commit Procedure

1. The host validates the request and builds a change candidate from the previous committed state.
2. The host encrypts the candidate with MLS and broadcasts it over P2P to all current participants.
3. Each participant verifies the sender, version, and payload, stores the candidate in memory, and signs a receipt acknowledgment bound to the ciphertext hash.
4. The host submits all participants' acknowledgments to the server. The server validates the current participant set, host epoch, previous committed revision, and acknowledgment signatures, then commits the new revision.
5. Each client verifies that the server's commit record matches its stored candidate before applying it, and displays success to the requesting participant.

The host also stores the candidate and participates in the acknowledgment quorum. Commit records bind to the group, revision, and ciphertext hash. The server is never given a plaintext state hash that could act as an oracle to guess known track lists. The server does not store plaintext queues or ciphertext bodies, keeping only commit metadata in memory.

A host signature binding the candidate's plaintext state and ciphertext hash together is kept as recovery proof. This proof and the plaintext state are encrypted with MLS and shared only among participants. The server-signed commit record binds to that host's public key. During succession, both signatures are verified together to confirm that a replica corresponds to the last commit record; a replica merely claiming the same revision number is never accepted.

If a participant disconnects, full acknowledgment may stall until their departure is confirmed. Change success is never displayed prematurely. If the participant set changes, any uncommitted candidate bound to the old set is discarded and processing resumes against the new set. [Connection Expiration](connection.md)

Even if the host terminates right after a commit before distributing the notification, remaining participants will already have stored the candidate prior to acknowledging. The new host recovers by reconciling the server's commit record against P2P replicas. Uncommitted requests are never treated as completed. [Host Succession](host-transfer.md)

Periodic playback position samples convey elapsed time for an already-committed playback state and do not repeat the commit procedure. Track transitions, play/pause, seeking, and repeat mode changes all go through the commit procedure. [Playback Synchronization](playback-sync.md)
