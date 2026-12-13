# Playback Position Synchronization

[🇺🇸 English](playback-sync.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](playback-sync.ko-KR.md)

Every participant plays audio locally on their own device using Soloist. The host determines the shared queue and playback reference state, and audio streams are never transmitted between participants.

## Broadcasting the Playback Reference

The host broadcasts the current queue item ID, track URI and metadata, play/pause state, reference playback position, and reference timestamp over P2P. Each message is bound to the group, host epoch, and committed state revision. Broadcasting works by delivering the same logical state over each participant's DataChannel.

The playback reference is broadcast immediately after state changes and periodically thereafter. Periodic position samples are used to track elapsed time and correct drift; they are not treated as new queue mutations. Samples referencing an unapplied revision or sent by a previous host are never immediately applied to playback.

Clients estimate network round-trip time and clock offset relative to the host rather than comparing raw monotonic clock readings directly across devices. Playback commands carry a host-referenced execution timestamp that each client converts to its own local clock. If a message arrives late, playback adjusts to the currently projected position.

## Track Transitions and Drift Handling

- Track additions, reordering, and shuffling follow the queue committed by the host.
- Only the host decides the next item upon natural track completion and according to the repeat mode.
- A member never advances independently to the next track just because their local Soloist finished earlier.
- Small playback position drift does not trigger unnecessary repeated seeks; larger drift is corrected by seeking.
- Playback preparation delays or playback failures on a specific participant are shown as that participant's status. A single participant's failure never arbitrarily alters the queue on other devices.
- A member can re-receive the shared state to recover playback. Errors are never hidden or reported as succeeded commands.
- After host succession, the new host broadcasts its own time reference anchored to the last committed track, position, and play/pause state.

Playback controls verify [per-participant permissions](queue-permissions.md) and then go through the [change commit procedure](shared-queue.md). Given network latency and local playback preparation time, Gam does not claim sample-accurate synchronous playback or gapless playback across devices.

## Local Settings

Volume, mute, and local output device are controlled individually by each participant on their own device. There is no shared command to change another participant's volume. When leaving Gam, group playback stops and the local queue is restored without starting playback automatically.
