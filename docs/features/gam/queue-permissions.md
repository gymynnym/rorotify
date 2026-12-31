# Per-Participant Permissions

[🇺🇸 English](queue-permissions.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](queue-permissions.ko-KR.md)

The host holds all shared control permissions as well as permission management over members. Members submit requests within the permissions granted by the host. Default permissions assigned to new members can be configured under `[gam.permissions]` in `config.toml` and in the Gam tab of Settings; all permissions are enabled by default. In the participants list, each member's permissions can be adjusted using a multi-select combobox.

| Permission | Allowed Action |
| --- | --- |
| `queue.add` | Insert tracks or lists after the current track or append them to the queue |
| `queue.remove` | Remove an upcoming track, a range or all upcoming tracks |
| `queue.reorder` | Move upcoming tracks individually or as a block |
| `queue.shuffle` | Enable and disable shuffle |
| `playback.play` | Start or resume playback of the current item |
| `playback.pause` | Pause playback |
| `playback.skip` | Skip to previous/next track or jump to a specific queue item |
| `playback.seek` | Seek playback position within the current track |
| `playback.repeat` | Switch between repeat off, repeat all, and repeat one |

Skipping to the previous track, next track, or a specific item continues playback if currently playing and remains paused if currently paused. If there is no next track, the skip request is rejected. Resuming from pause requires the `playback.play` permission.

Requests with multiple effects require all relevant permissions. Adding a track and playing it immediately checks add, play, and skip permissions. Replacing the entire queue and playing it checks remove permission as well.

Host transfer changes only roles while preserving each participant's member permission settings. While acting as host, all permissions apply; upon becoming a member, their stored member permissions take effect. The group creator's default member permissions match those of new members.

Only the current host can request permission changes or host transfers. Permission updates are synchronized as committed state, and late-arriving requests are re-validated against the current permissions. Disabling buttons in the UI is never a substitute for enforcement; the host verifies the authenticated participant ID, signature, and current state.

Per-device [local settings](playback-sync.md#local-settings) are not governed by shared control permissions. Profile updates are permitted only for oneself. No permissions or APIs exist for forcibly kicking another participant or banning future joins.
