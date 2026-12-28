# Search

[🇺🇸 English](search.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](search.ko-KR.md)

## In-List Search

Searching in the Albums view matches saved album titles and artists; searching in the Playlists view matches playlist names and owners. Searching in a detail view matches track titles, artists, and album names within that list. Closing the search bar returns to the original list.

In-list search includes items not yet rendered on screen. On the first search, Rorotify loads any unfetched pages while displaying matching items and search progress. Changing the query within the same list reuses the pages cached in memory, and refreshing reloads the list.

## Explore Search

Selecting **Explore** in the sidebar opens global Spotify search. The **All** tab displays top results across [artists](artists.md), albums, playlists, and tracks together, and each category tab loads additional results for that type as you scroll.

## Input Behavior and Results

Search runs automatically after 0.5 seconds of inactivity. Pressing `Enter` searches immediately, and clearing the input removes the search filter. Editing the query does not add entries to navigation history. Navigating from results to a detail view and going back restores the query and search scope, and an empty-state message is displayed when no items match.

Track rows and cards in search results share the [track controls](details.md#track-controls) from the detail view. Each track card shows the duration or indicates that the track is unavailable.
