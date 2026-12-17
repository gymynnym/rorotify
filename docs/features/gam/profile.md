# Participant Profile

[🇺🇸 English](profile.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](profile.ko-KR.md)

The feature name is fixed as `Gam` in both the UI (preserving capitalization) and documentation. Everyone in a group is called a participant, divided into the host and members. A Gam profile consists of `id`, `username`, and `avatar`, and is kept separate from Spotify account identifiers.

| Field | Behavior |
| --- | --- |
| `id` | A 32-character Nano ID generated at client startup. Persists for the duration of the run and is regenerated on relaunch. |
| `username` | User-configured display name. Falls back to the Spotify username when left empty. |
| `avatar` | User-configured profile image (HTTPS image URL or PNG/JPEG data URI). When left empty, displays a default avatar showing the first character of the display name. |

## Local Settings and Storage Scope

Successful Spotify authentication and profile retrieval are required to enter the app; a custom Gam profile does not bypass this requirement. If profile retrieval succeeds but the Spotify account has no profile image, the default avatar is shown.

`Edit Gam Profile` in the Gam dropdown is available regardless of host status or whether you are in a group. Custom values are stored under `[gam.profile]` in `config.toml`; updating the profile while in a group submits the self-profile update through the shared state commit flow.

```toml
[gam.profile]
username = ""
avatar = ""
```

Only your own display name and avatar are stored locally. Participant IDs, participant signing private keys, and other participants' profile replicas are never persisted to local settings or disk.

## Authentication and Synchronization

The participant ID is not an authentication secret; message senders are authenticated via the ephemeral signing key bound to the ID rather than display name or avatar. See [Identifiers and Secrets](security.md#identifiers-and-secrets) and [Join Errors](invitation.md#join-errors) for ID collision handling.

Profile data is encrypted with MLS and shared over P2P. If a joining participant's profile arrives before the server's commit notification after the host requests join approval, it is buffered temporarily, processed only after the participant appears in the committed roster, and discarded if the join is cancelled. Spotify account IDs, access tokens, and refresh tokens are never sent to Gam participants. Custom profile changes may only be requested by the participant themselves; no participant can modify another participant's profile.
