# Participant Profile

[🇺🇸 English](profile.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](profile.ko-KR.md)

The feature name is fixed as `Gam` in both the UI (preserving capitalization) and documentation. Everyone in a group is called a participant, divided into the host and members. A Gam profile consists of `id`, `username`, and `avatar`, and is kept separate from Spotify account identifiers.

| Field | Behavior |
| --- | --- |
| `id` | A 32-character Nano ID generated at client startup. Persists for the duration of the run and is regenerated on relaunch. |
| `username` | User-configured display name. Falls back to the Spotify username when left empty. |
| `avatar` | User-configured profile image. When left empty, displays a default avatar showing the first character of the display name. |

Successful Spotify authentication and profile retrieval are required to enter the app. A custom Gam profile does not bypass this requirement. If profile retrieval succeeds but the Spotify account has no profile image, the default avatar is shown.

The user-configured display name and avatar can be stored as local user settings. Participant IDs, participant signing private keys, and per-group profile replicas are never persisted. Profiles shared by other participants are never written to local user settings.

`Edit Gam Profile` in the Gam dropdown is available regardless of host status or whether the user is currently in a group. Custom values are stored under `[gam.profile]` in `config.toml`. If `username` is empty, the Spotify username is used; if `avatar` is empty, the first character of the display name is rendered without an image. Updating the profile while in a group submits the self-profile update through the shared state commit flow.

```toml
[gam.profile]
username = ""
avatar = ""
```

The participant ID is not an authentication secret. An ephemeral ML-DSA-44 signing public key generated on each launch is bound to the ID, and message senders are verified against the authenticated participant list. Permissions are never determined by display name or avatar. [Secrets and Authentication Keys](security.md)

If an active group already contains the same ID, joining is rejected without revealing the collision, returning the same error as a non-existent group. [Join Errors](invitation.md)

Profile data is encrypted with MLS and sent to participants. If a joining participant's profile arrives before the server's commit notification after the host requests join approval, it is buffered temporarily. The profile update is processed only after the participant appears in the committed roster and is discarded if the join is cancelled. Spotify account IDs, access tokens, and refresh tokens are never sent to Gam participants. Custom profile changes may only be requested by the participant themselves; no participant can modify another participant's profile.
