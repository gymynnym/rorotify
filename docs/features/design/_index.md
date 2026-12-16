# Design

[🇺🇸 English](_index.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](_index.ko-KR.md)

The client uses the GPUI runtime, components, themes, and icons from [GPUI Kit](https://gpui-kit.com). It does not depend on Zed UI, theme, or asset crates. The defaults are IBM Plex Sans and GPUI Kit's dark theme, which can be changed in [Settings](../settings/_index.md). App icons include only the required entries.

- [Background Effects](background-effects.md)
- [Font Selection and Multilingual Rendering](#font-selection-and-multilingual-rendering)

When pressing a button or hovering over a list item, only that element responds briefly. Sidebars slide to their final positions from their respective screen edges, and dialogs slide up from the bottom. Surrounding layout remains stable during movement. Newly downloaded album artwork fades in briefly when displayed on screen. Images loaded from the memory or disk cache, as well as prefetched images, appear immediately. Transition durations and easing curves follow the GPUI Kit theme.

Turning off animations under the Appearance section in Settings and saving applies immediately across the entire app. Even when enabled, the app respects the operating system's reduced-motion setting.

The top title bar consists of the `Rorotify` title, the `Gam` dropdown on the right, and the Settings button. The host can copy the invite QR image (by clicking the QR code) or invite URL directly from the dropdown; while in a Gam session, the menu provides Leave and participant management (including host transfer). Participant avatars overlap inside the Gam button, and participants whose profiles are still syncing display a spinner avatar. Gam menus and dialogs use the real connection engine, participant profiles, and shared queue. Behavior and naming follow the [Gam specification](../gam/_index.md).

The left sidebar contains a monochrome abstract turntable-inspired line logo button ([asset](../../../assets/brand/mark.svg)), a divider, Explore / Albums / Playlists buttons, another divider, the saved list for the selected category (with Liked Songs pinned as the first item under Playlists), and user information at the bottom. The in-app logo icon does not define a separate brand color and instead follows the foreground color of the active theme, while standalone logos ([dark](../../../assets/brand/rorotify.svg), [light](../../../assets/brand/rorotify-light.svg)) and app icons (macOS [rorotify.icon](../../../assets/brand/rorotify.icon), Windows [rorotify.ico](../../../assets/brand/rorotify.ico), Linux `hicolor` SVG) are provided in monochrome (default black background with white foreground). Clicking the logo button navigates to the home screen, and arrows at both ends of the center top header collapse or expand the corresponding sidebar. When collapsed, the list displays only album artwork and scrolls vertically only within the list area. The user's Spotify display name and profile avatar (or an initials avatar if no image is available) are shown at the bottom. Icon buttons in the collapsed sidebar are rendered as squares, with icons and the user avatar horizontally centered. The header height matches the collapsed sidebar width so outer button margins remain uniform on all four sides.

Below a single top header (collapse sidebar, back/forward, hierarchical Breadcrumb, search, refresh, view switcher, collapse queue), the center area displays the library grid/table, detail track lists, and search results. The top header matches the height of the right queue header; long titles are ellipsized on a single line with a hover tooltip showing the full title. On detail screens, clicking an ancestor item in the Breadcrumb jumps directly back to the albums or playlists list. The right sidebar consists of `local`/`Gam` queue modes and the playback queue. In `Gam` mode it displays the in-memory shared queue; in `local` mode it displays the queue stored in the local file. Collapsing the sidebar shows only track album artwork and scrolls only the queue area.

The bottom playback bar contains the current track, playback position slider, play/pause, shuffle, previous/next track, repeat mode, and mute buttons. Clicking the current track's album title navigates to that album's detail track list. If no album ID is stored, the album is looked up using the track URI. Hovering over the mute button opens a popover with a vertical volume slider and percentage. Stopping playback is performed from the device menu in the status bar. The left side of the status bar displays errors, warnings, in-progress states, and completion or informational notices with icons (including cancel and dismiss buttons), while the right side displays the playback device dropdown. The Settings screen is backed directly by the actual configuration files.

```sh
mise exec -- cargo run -p rorotify
```

Both sidebar borders display GPUI Kit's `resizable::resize_handle`. Dragging resizes the expanded sidebar width and persists it to the configuration file. Collapsed sidebars keep their square icon layout. Sidebar list buttons fill the full available width and ellipsize long names.

Tracks on album and playlist detail pages are always shown as a list. The grid/list toggle is shown only on browse and search screens. List headers and rows align their horizontal padding, and column widths are constrained so long text does not push adjacent columns.

The playback bar and status bar update in separate GPUI views so that playback position ticks and play/pause state changes do not trigger re-renders across the entire root view. The queue view caches its render output and updates when track info, ordering, current track, permissions, sidebar layout, or theme changes. List disabled styling is not altered while a playback command is in flight. The queue requests album artwork for currently visible tracks first and, when caching is enabled, prefetches covers for surrounding tracks.

GPUI Kit Skeleton is used by default for loading states. Album/playlist grids, track lists, and sidebar lists render skeletons matching the shape and size of the expected content. For waits where the resulting layout cannot be predicted—such as authentication, group connections, device discovery, Soloist installation, and loading all tracks—a GPUI Kit Spinner and GPUI Kit ShimmerText are used for loading status messages.

## Font Selection and Multilingual Rendering

Regular and SemiBold weights of [IBM Plex Sans](https://github.com/IBM/plex) are bundled into the executable. At build time, OpenType vertical metrics for all embedded fonts (`OS/2` `USE_TYPO_METRICS` enabled, `hhea` aligned with `sTypo*`, `lineGap` set to 0) are normalized so text aligns consistently horizontally with icons and neighboring elements across Windows, macOS, Linux, and all UI languages. In automatic selection mode, the base Latin font and the font matching the UI language are registered first: KR for Korean, JP for Japanese, and SC for Simplified Chinese. Other fonts are registered on demand when a character requiring them is first displayed and are reused until the app exits. Fonts are neither installed to the operating system nor downloaded at runtime.

When multiple languages are mixed in track titles, artist names, album titles, or playlist names, fonts are selected per character run. Hangul uses KR, while Japanese kana and CJK ideographs in titles containing kana use JP. Bopomofo uses TC. Emoji and combining character sequences are kept intact as single grapheme units.

Because CJK ideographs alone cannot uniquely identify the language, glyph forms are chosen based on the UI language. When the UI language follows the system setting and the operating system uses Traditional Chinese, TC is applied to CJK ideograph titles while UI translations continue to use the existing Simplified Chinese catalog. Ideographs and emoji absent from the bundled fonts fall back to operating system fonts. Text itself is never converted between Simplified and Traditional Chinese.

Specifying a font name explicitly in the [font setting](../settings/config-files.md#configuration-keys) takes precedence over automatic selection. Distributions include the [IBM Plex font license](../../../assets/fonts/ibm-plex/LICENSE.txt).
