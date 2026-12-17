# Host Transfer and Automatic Succession

[🇺🇸 English](host-transfer.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](host-transfer.ko-KR.md)

The group creator starts as the initial host. The host determines the ordering of shared state changes and the playback reference. The server commits the current host and `host_epoch`, coordinating so that changes from multiple hosts cannot be committed concurrently in the same group.

## FIFO Order

Participant order is managed by the server-committed join order rather than by clients' local clocks. When the host leaves, the remaining participant who joined earliest becomes the automatic succession candidate.

Manual transfer does not alter participants' join order. If the former host stays in the group, they become a member, and subsequent automatic successions continue to follow the join order across all remaining participants. Recovering within the reconnection grace period preserves order, while rejoining after confirmed departure places the participant at the end of the FIFO queue.

## Manual Transfer

1. The current host selects an active member and sends a signed transfer request.
2. Any in-flight change is either committed or cleared as uncommitted, and new change commits are temporarily paused.
3. The target participant verifies their replica against the last committed state and confirms readiness to take over.
4. The server commits the target participant and increments the host epoch.
5. The new host broadcasts the playback reference and resumes request processing. The former host applies member permissions.

Transferring the host role does not change the group ID, invite secret, or queue. Because the participant set has not changed, a full MLS cryptographic epoch rotation is not required.

## Host Departure and Failure

On graceful departure, leadership transfers to the next participant based on the last committed state. If the host fails to complete transfer before exiting or terminates abnormally, the flow falls back to the connection expiration procedure. [Connection Expiration](connection.md)

1. The server confirms the former host's departure and blocks any further commits under that host epoch.
2. The first remaining participant in FIFO order is selected as the succession candidate.
3. The candidate checks the server's last committed revision and ciphertext hash.
4. The candidate recovers and verifies that revision from its stored candidate state or another participant's P2P replica.
5. Once the candidate signals readiness, the server commits the new `host_epoch`.
6. The membership change is applied to MLS, the new playback reference is broadcast, and change requests resume.

If the succession candidate is currently reconnecting, their connection status is resolved first. If that candidate also departs, the next participant in FIFO order is selected. Succession is never implemented by forcibly kicking an active participant.

During succession, controls are shown in a waiting state. Playback is never restarted from a replica that does not match the last committed state. Even if the former host returns, commands from the previous epoch are never applied; they must follow the rejoin and current-state synchronization flow.

## Recovery Scope

Committed changes must have completed [all-participant receipt acknowledgments](shared-queue.md). The server's commit log and the remaining participants' in-memory replicas are used together to determine changes immediately preceding host termination. Any request interrupted before an approval response is never treated as succeeded.

While the server does not decrypt content, it is the trusted coordinator for host selection and commit ordering. Participants do not independently declare a new host while the server is unavailable. If in-memory state is lost due to a server restart or all participants exiting, the group is not recovered.
