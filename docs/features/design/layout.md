# Layout and Interface

[🇺🇸 English](layout.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](layout.ko-KR.md)

The client uses the GPUI runtime, components, themes, and icons from [GPUI Kit](https://gpui-kit.com) and does not depend on Zed UI, theme, or asset crates. The defaults are IBM Plex Sans and GPUI Kit's dark theme, which can be changed in [Settings](../settings/_index.md).

## Window Regions

- **Title bar**: Displays the `Rorotify` title, the `Gam` dropdown on the right, and the Settings button. The host can copy the invite QR image (by clicking the QR code) or invite URL directly from the dropdown; while in a Gam session, the menu provides Leave and participant management (including host transfer). Participant avatars overlap inside the Gam button, and participants whose profiles are still syncing display a spinner avatar. Behavior and naming follow the [Gam specification](../gam/_index.md).
- **Left sidebar**: Contains the monochrome logo home button, a divider, Explore / Albums / Playlists buttons, another divider, the saved list for the selected category (with Liked Songs pinned first under Playlists), and the user's Spotify display name and profile avatar (or an initials avatar) at the bottom. Clicking the logo navigates to the home screen, and arrows at both ends of the center top header collapse or expand each sidebar. When collapsed, icon buttons are square with horizontally centered icons and avatar, the header height matches the collapsed width for uniform outer margins, and the list displays only album artwork while scrolling vertically within the list area.
- **Center area**: Renders a single top header (collapse sidebar, back/forward, hierarchical Breadcrumb, search, refresh, view switcher, collapse queue) above the library grid/table, [artist details](../library/artists.md), detail track lists, and search results. The top header matches the right queue header height, ellipsizes long titles on a single line with a hover tooltip showing the full title, and lets you click ancestor Breadcrumb items on detail screens to jump directly back to the albums or playlists list.
- **Right sidebar**: Displays the `local`/`Gam` queue mode selector and the playback queue (in-memory shared queue in `Gam` mode, local persisted queue in `local` mode). Collapsing shows only track album artwork and scrolls only the queue area.
- **Bottom playback bar and status bar**: The playback bar holds the current track, its [Liked Songs, album save, and playlist add actions](../library/details.md#library-actions), playback position slider, play/pause, shuffle, previous/next track, repeat mode, and [volume](../playback/volume.md) controls; clicking the current track's album title opens that album's detail view (falling back to a track URI lookup when no album ID is stored). The status bar displays errors, warnings, in-progress states, and notices with icons (including cancel and dismiss buttons) on the left and the playback device dropdown (including Stop playback) on the right. The Settings dialog is backed directly by the configuration files.

Both sidebar borders display GPUI Kit's `resizable::resize_handle`. Dragging resizes the expanded sidebar width and persists it to `config.toml`, while collapsed sidebars preserve their square icon layout. Sidebar list buttons fill the available width and ellipsize long names.

## Brand Assets

The in-app logo button uses a monochrome abstract turntable-inspired line mark ([asset](../../../assets/brand/mark.svg)) that follows the active theme's foreground color rather than defining a separate brand color. Standalone logos ([dark](../../../assets/brand/rorotify.svg), [light](../../../assets/brand/rorotify-light.svg)) and app icons (macOS [rorotify.icon](../../../assets/brand/rorotify.icon), Windows [rorotify.ico](../../../assets/brand/rorotify.ico), Linux `hicolor` SVG) are provided in monochrome (default black background with white foreground), including only the required icon entries.

## Motion and Animations

When pressing a button or hovering over a list item, only that element responds briefly. Sidebars slide to their final positions from their respective screen edges, and dialogs slide up from the bottom while surrounding layout remains stable. Newly downloaded album artwork fades in briefly when displayed on screen, whereas images loaded from memory cache, disk cache, or prefetch appear immediately. Transition durations and easing curves follow the GPUI Kit theme.

Disabling animations under **Settings → Appearance** and saving applies immediately across the entire app. Even when enabled, the app respects the operating system's reduced-motion setting.

## Rendering and Loading States

Buttons and menu items align icons and labels along their vertical centers. The gap scales with the interface. When a button hides its label, it centers the icon and displays the label in a tooltip.

List headers and rows align their horizontal padding, and column widths are constrained so long text does not push adjacent columns.

The playback bar and status bar update in separate GPUI views so that playback position ticks and play/pause state changes do not trigger re-renders across the entire root view. The queue view caches its render output and updates only when track info, ordering, current track, permissions, sidebar layout, or theme changes. List disabled styling is not altered while a playback command is in flight.

GPUI Kit Skeleton is used by default for predictable loading states such as album/playlist grids, track lists, and sidebar lists, matching the shape and size of the expected content. For waits where the resulting layout cannot be predicted—such as authentication, group connections, device discovery, Soloist installation, and loading all tracks—a GPUI Kit Spinner and GPUI Kit ShimmerText display loading status messages.
