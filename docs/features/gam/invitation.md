# Gam Invitation and Joining

[🇺🇸 English](invitation.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](invitation.ko-KR.md)

The group creator independently generates `group_id` and `invite_secret` on their client. `group_id` is a 32-character Nano ID, and `invite_secret` is a separately generated 32-byte cryptographically secure random value. The group ID is used for server lookup, while join eligibility is verified using the invite secret and an authenticated key exchange. [Secret Management](security.md)

Participants receive the same invite information by opening a URL or scanning a QR code. Both the URL and QR code contain the group ID and invite secret together. Entering only the group ID is not sufficient to join, yet no separate password prompt is required.

The invite secret is never placed in the path or query of server requests. Placing it in the invite link fragment prevents automatic transmission during HTTP resource requests so the client can extract and process it locally. However, placing it in the fragment does not make it safe to write to logs or leave unprotected on the clipboard. [URI fragment](https://www.rfc-editor.org/rfc/rfc3986.html#section-3.5)

The app invite URI uses the following format, where `<group_id>` is a 32-character Nano ID and `<invite_secret>` is the unpadded base64url encoding of the 32-byte secret. Both URL copy and QR generation use the exact same URI.

```text
rorotify://gam/<group_id>#invite=<invite_secret>
```

## Join Procedure

1. Verify that Spotify authentication and profile retrieval succeeded.
2. Validate the invite format, group ID, and invite secret length.
3. Perform join eligibility verification and participant public key authentication without exposing the invite secret.
4. Establish a direct or TURN P2P connection with the host and verify support for the selected MLS ciphersuite.
5. Run the host-verified MLS join handshake, binding the participant ID to the authenticated public key.
6. Receive the latest committed state over P2P and commit the updated participant set and join order.
7. Display the user as a participant and prepare local playback aligned to the host's playback reference.

Pressing the close button or `Esc` in the participants dialog while waiting for join approval and self-profile synchronization cancels the join attempt. The client stops the connection and event receiver tasks and restores the local queue. After joining completes, closing the participants dialog keeps the user in the group. The host's invite QR code and URL copy controls are provided in the Gam dropdown menu, and closing the menu keeps the group active.

A user is not finalized as a full participant until the join completes. The server serializes commit steps so that even concurrent join requests never exceed the 5-participant capacity (including the host). Pending reservations during join verification are subject to expiration and cleanup rules.

The group ID and invite details remain valid across host transfers and automatic successions. Anyone holding the invite details can rejoin after leaving; upon rejoining, their join order moves to the end of the FIFO queue.

## Join Errors

Both non-existent groups and active participant ID collisions return the identical error `Room not found.`. Response codes and external error payloads are unified as well, and participant lists, capacity, and host details are never disclosed before the invite secret is verified. Repeated join attempts are rate-limited.

QR codes and URLs go through the exact same join procedure. Sample group IDs or placeholder QR codes are never shown as real invites, and creation or join failures are reported directly to the user.
