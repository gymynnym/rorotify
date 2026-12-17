# Albums and Playlists Tabs

[🇺🇸 English](library-tabs.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](library-tabs.ko-KR.md)

The library browses saved Spotify albums and playlists through the left sidebar and center view. Authentication and required OAuth scopes follow [Spotify Web API integration](../integration/spotify-web-api.md#authorization-scopes), and browsing lists never modifies the playback queue.

## Sidebar and Home Button

The Rorotify logo at the top of the sidebar acts as the Home button. Under **Settings → Appearance → Library → Home button opens**, choose **Explore**, **Albums** (default), **Playlists**, or **Liked Songs**. Navigating to **Explore** focuses the search input. The destination is stored in `library.home_destination` and does not change when switching lists.

Switch between **Albums** and **Playlists** in the sidebar; the selected tab is saved to `library.selected_tab` in `config.toml` and restored on restart. **Albums** lists albums saved on Spotify (showing an empty-state message instead of an error when none are saved), and **Playlists** pins **Liked Songs** (`/v1/me/tracks`) as its first item followed by playlists you own or follow. Opening **Liked Songs** displays a `Library > Playlists > Liked Songs` breadcrumb and supports individual track playback and queueing as well as **Play all** and **Add all to queue**.

The sidebar list remains visible when navigating to detail or search views. Collapsing the sidebar with the left arrow in the top-center header displays only album artwork for saved items while keeping the **Explore** button and user profile pinned so only the saved-items list scrolls.

## Navigation History and Scroll Restoration

The top Back and Forward buttons, mouse side Back/Forward buttons, and [keyboard navigation shortcuts](../settings/keybindings.md) move through visit history across list, detail, and search views. Loading additional pages does not add entries to navigation history.

When you open an album or playlist from the main list and navigate back, both grid and table views restore the previous scroll position and place the cursor on the opened item; if the window size or view mode changed, the list scrolls so that item stays visible. Only the fetched results of the most recently opened source list are retained, and signing in again clears the retained results.

When collapsing, expanding, or resizing the sidebar changes the main grid's column count and card height, the scroll position is adjusted relative to the vertical position of the visible cursor item (or the first visible item if the cursor is off-screen or unset). When collapsing, expanding, or zooming changes the row height of the left sidebar list, each tab scales its scroll offset proportionally so the same items stay at the top, clamped to the scrollable range at the start and end.

## Refreshing and Pagination

Library queries run on a worker thread separate from playback processing and fetch results page by page. Both the sidebar and center view share the fetched results for the selected tab and automatically load the next page when scrolling or moving the cursor near the end of the list. Loading, empty, and error states are handled distinctly; failed queries can be retried, and stale responses arriving after navigating to another view are ignored.

Clicking **Refresh** re-fetches from the beginning up to the range already loaded and reloads the current screen. When returning focus to the app window, Rorotify checks when the active tab's last fetch started and refreshes in the background only if the refresh interval has elapsed; on a detail or search screen, background refresh keeps the current view open while updating the sidebar and the library list you would return to.

The existing list stays visible while refreshing. If the selected item moved to another page, its new position is found by Spotify ID; if it was deleted, selection moves to the next item (or the previous item if the last item was deleted), and clears if the list becomes empty. If the total item count changes or a duplicate ID appears while loading the next page, the list reloads from the beginning; if the list changes again during reload or the request fails, the existing list is kept for retry.
