# Cursor and Keybindings

[🇺🇸 English](keybindings.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](keybindings.ko-KR.md)

On startup, Rorotify loads `keybindings.toml` from the same directory as `config.toml`. The default path is `~/.config/rorotify/keybindings.toml`. If `ROROTIFY_CONFIG` overrides the configuration file path, `keybindings.toml` is resolved from that directory. When the file does not exist, it is created from the [default keybindings](../../../apps/client/config/keybindings.example.toml).

## Regions and Navigation

| Key | Action |
| --- | --- |
| `1` / `2` / `3` | Focus left library / center view / right queue |
| `4` / `5` / `6` | Focus playback bar / top bar / status bar |
| `Shift+[` / `Shift+]` | Collapse or expand left library / right queue sidebar |
| Arrow keys, `h` / `j` / `k` / `l` | Move left / down / up / right |
| `Tab` / `Shift+Tab` | Move to next / previous control in the current region |
| `Shift+←` / `Shift+→` | Navigate back / forward in center view history; switch between Albums / Playlists in the left sidebar |
| `Shift+H` / `Shift+L` | Navigate back / forward in center view history |
| `PageUp` / `PageDown`, `Shift+↑` / `Shift+↓` | Scroll by the visible height of the list |
| `Home` / `End` | Jump to the start / end of a list or region |
| `Alt+←` / `Alt+→` | Navigate back / forward in view history |
| `/` | Focus the search input in the current view |
| `Enter` | Activate button, open album or playlist, or play track |
| `Esc` | Unfocus input, cancel move, close dialog, or dismiss cursor |
| `Space` | Play / pause |
| `Cmd+,` or `Ctrl+,` | Open Settings |
| `Ctrl++` or `Ctrl+=` | Increase UI zoom by `0.05` (max `2.0`) |
| `Ctrl+-` | Decrease UI zoom by `0.05` (min `1.0`) |

Each region remembers its last cursor position during the session. When the cursor moves out of view, only that list scrolls. In grid view, movement follows the column count determined by the current window width. Approaching the end of a list automatically loads the next page without adding entries to navigation history. Interacting with the mouse hides the cursor indicator, and resuming keyboard navigation restores it at the last position. However, returning from an album or playlist detail view to the [center list](../library/library-tabs.md) highlights the opened item with the cursor even if you clicked the back button with the mouse. Manually refreshing a library list also restores the cursor on the visible item.

## Queue and Playback

Press `Shift+F10` on a selected track in the center list or search grid to open the [track menu](../library/details.md#track-controls). In the menu and playlist picker, use `↑` / `↓` to select an item, `Enter` to activate it, or `Esc` to close.

Press `a` in the saved library list or center view to append a track to the end of the queue. Selecting an album or playlist appends all of its tracks. Press `Shift+A` (`library.enqueue_next`) to queue the selection immediately after the current track.

Press `v` (`library.visual` or `queue.visual`) on a track and move the cursor to select a range in either direction. Press `v` again or `Esc` to cancel. In the center view, `a` or `Shift+A` queues the playable tracks in display order. A failed request keeps the selection for retry. Exit range selection before opening the single-track menu with `Shift+F10`. In the queue, `x` removes the selection and `m` moves it as a block. Starting on the current track selects the first upcoming entry.

Press `3` then `/` to search the queue. With a match or an empty query, press `Enter` to return to the queue cursor, and `Esc` to close search. Press `u` (`queue.undo`) in the local queue to [undo an edit](../playback/queue.md#queue-operations), even when the queue is empty.

Inside an editable playlist detail view (see [Track List Details](../library/details.md#library-actions)), `x` removes the focused track and `m` enters the same keyboard reorder mode as the queue (`Enter` confirms, `Esc` cancels; disabled while filtering).

In the right queue, `x` removes an upcoming track. Pressing `m` outlines the item to move and shows an insertion line for the target position. Choose the destination with arrow or page keys, then press `Enter` to confirm or `Esc` to cancel. Before confirmation, the queue order and shuffle state remain unchanged. Confirming a reorder turns off shuffle.

Even when the same track appears multiple times, entries are distinguished by queue entry ID. The current track cannot be moved or removed. In Gam, participant permissions are enforced. If the item being moved or the insertion anchor disappears from the upcoming list, the move is cancelled.

In the playback bar, `Shift+H` / `Shift+L` skips to the previous / next track, `Shift+K` / `Shift+J` increases / decreases volume, and `Alt+H` / `Alt+L` seeks the playback position. On the progress bar, left and right navigation keys also adjust the playback position. `m` toggles mute, `s` toggles shuffle, and `r` cycles the repeat mode.

## Customizing Keybindings

Write only the keys you want to override and save the file; the new bindings take effect on the next keystroke. Each string in an array is an independent key combination. `secondary` maps to Command on macOS and Control on other desktop platforms.

```toml
[global]
zoom_in = ["ctrl-+", "ctrl-="]
zoom_out = ["ctrl--"]
focus_queue = ["3", "g"]

[queue]
move = ["b"]
remove = []

[queue_move]
confirm = ["enter", "x"]
cancel = ["escape"]
```

- Omitted entries use their default bindings. An empty array unbinds that action.
- Mouse side Back and Forward buttons always navigate view history and are not configured in `keybindings.toml`.
- If the same key is bound twice in the same scope, or if keys or values are malformed, Rorotify shows an error and keeps the last valid keybindings. If an error exists at startup, defaults are applied. Saving a corrected file reloads the new keybindings.
- Key handling in search inputs, IME composition, dialogs, and dropdowns takes priority over app navigation.
- During a queue move, only `queue_move` and cursor navigation are processed. During normal navigation, Rorotify checks the focused target's `library`, `queue`, or `playback` actions and the current view's `tabs` actions first, followed by `main` in the center view, and finally `cursor` and `global` in that order.
- Activation keys for tracks and list items are customized via `library.play` and `queue.play`. Regular buttons follow `cursor.activate`.
- Holding down a key does not auto-repeat add, remove, start-move, or activate actions.
