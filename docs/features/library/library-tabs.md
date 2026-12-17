# Albums and Playlists Tabs

[🇺🇸 English](library-tabs.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](library-tabs.ko-KR.md)

The Rorotify logo at the top of the sidebar acts as the Home button. Under **Settings → Appearance → Library → Home button opens**, select **Explore**, **Albums**, **Playlists**, or **Liked Songs** and save. The default is **Albums**. Navigating to **Explore** focuses the search input. The Home button destination is saved to `library.home_destination` and does not change when you switch lists.

Switch between **Albums** and **Playlists** in the sidebar. The selected tab is saved to `library.selected_tab` in `config.toml` and restored on restart. **Albums** lists albums saved on Spotify, and **Playlists** pins **Liked Songs** (`/v1/me/tracks`) as its first item followed by playlists you own or follow. Opening **Liked Songs** shows a `Library > Playlists > Liked Songs` breadcrumb and supports individual track playback and queueing as well as **Play all** and **Add all to queue**. If there are no saved albums, an empty-state message is shown instead of an error.

The sidebar list remains visible when you navigate to detail or search views. Collapsing the sidebar with the left arrow in the top-center header displays only album artwork for saved items. The **Explore** button and user profile stay pinned while only the saved-items list scrolls. Approaching the end of the saved list automatically loads the next items.

When collapsing, expanding, or resizing the sidebar changes the main grid's column count and card height, the scroll position is adjusted relative to the vertical position of the visible cursor item. If the cursor item is off-screen or no item is selected, adjustment uses the first visible item instead. When collapsing, expanding, or zooming changes the row height of the left sidebar list, each tab scales its scroll offset proportionally so the same items stay at the top. At the start and end of the list, scrolling is clamped to the scrollable range.

In the main view as well, scrolling or moving the cursor near the end of the list seamlessly loads the next items. The top Back and Forward buttons and the mouse side Back/Forward buttons (always enabled as built-in behavior, independent of `keybindings.toml`) navigate through visit history across list, detail, and search views. In the main view, press `Shift+←` or `Shift+K` to go back and `Shift+→` or `Shift+J` to go forward. Loading additional pages does not add entries to navigation history.

When you open an album or playlist from the main list and navigate back, both grid and table views restore the previous scroll position and place the cursor on the opened item. If the window size or view mode changed, the list scrolls so that item is visible. Only the fetched results of the most recently opened source list are retained, and signing in again clears the retained results.

The main list and sidebar share the fetched results for the selected tab. Clicking **Refresh** re-fetches from the beginning up to the range already loaded. When returning focus to the app window, Rorotify checks when the active tab's last fetch started and refreshes in the background only if the refresh interval has elapsed. On a detail or search screen, background refresh keeps the current view open while updating the sidebar and the library list you would return to. A manual refresh also reloads the current screen.

The existing list stays visible while refreshing. If the selected item moved to another page, its new position is found by Spotify ID. If the selected item was deleted, selection moves to the next item (or the previous item if the last item was deleted). If the list becomes empty, selection is cleared.

If the total item count changes or the same ID appears again while loading the next page, the list is reloaded from the beginning. If the list changes again during reload or the request fails, the existing list is kept so you can retry.

Library queries run on a worker thread separate from playback processing and fetch results page by page. Loading, empty, and error states are handled distinctly; failed queries can be retried, and stale responses arriving after navigating to another view are ignored. Browsing lists never modifies the playback queue, while track play and enqueue actions connect to the [Rorotify local queue](../playback/queue.md).

Fetching albums and liked songs requires the `user-library-read` scope. Private and collaborative playlists use `playlist-read-private` and `playlist-read-collaborative`. Authentication uses the session from [Spotify Web API integration](../integration/spotify-web-api.md).
