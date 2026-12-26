use gpui::{AssetSource, SharedString};
use gpui_kit::assets::{Assets as ComponentAssets, icon_assets};
use std::borrow::Cow;

pub const BRAND_MARK_PATH: &str = "brand/mark.svg";
pub const PLAY_FILLED_PATH: &str = "icons/play-filled.svg";
pub const PAUSE_FILLED_PATH: &str = "icons/pause-filled.svg";
pub const HEART_FILLED_PATH: &str = "icons/heart-filled.svg";
pub const BOOKMARK_FILLED_PATH: &str = "icons/bookmark-filled.svg";
const BRAND_MARK_SVG: &[u8] = include_bytes!("../../../assets/brand/mark.svg");
#[cfg(any(target_os = "macos", test))]
const MACOS_APP_ICON: &[u8] = include_bytes!("../../../assets/brand/rorotify.icns");

#[cfg(target_os = "macos")]
pub fn apply_macos_dock_icon() {
    if std::env::current_exe()
        .ok()
        .is_some_and(|path| path.to_string_lossy().contains(".app/Contents/MacOS/"))
    {
        return;
    }

    use std::ffi::{c_char, c_void};

    #[link(name = "objc")]
    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }

    unsafe {
        type Msg0 = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
        type Msg0Void = unsafe extern "C" fn(*mut c_void, *mut c_void);
        type Msg1 = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> *mut c_void;
        type Msg1Void = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void);
        type MsgBytes =
            unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_void, usize) -> *mut c_void;

        let msg0: Msg0 = std::mem::transmute(objc_msgSend as *const ());
        let msg0_void: Msg0Void = std::mem::transmute(objc_msgSend as *const ());
        let msg1: Msg1 = std::mem::transmute(objc_msgSend as *const ());
        let msg1_void: Msg1Void = std::mem::transmute(objc_msgSend as *const ());
        let msg_bytes: MsgBytes = std::mem::transmute(objc_msgSend as *const ());

        let ns_app = objc_getClass(c"NSApplication".as_ptr());
        let ns_data = objc_getClass(c"NSData".as_ptr());
        let ns_image = objc_getClass(c"NSImage".as_ptr());
        if ns_app.is_null() || ns_data.is_null() || ns_image.is_null() {
            return;
        }
        let app = msg0(ns_app, sel_registerName(c"sharedApplication".as_ptr()));
        let data = msg_bytes(
            ns_data,
            sel_registerName(c"dataWithBytes:length:".as_ptr()),
            MACOS_APP_ICON.as_ptr().cast(),
            MACOS_APP_ICON.len(),
        );
        if app.is_null() || data.is_null() {
            return;
        }
        let alloc = msg0(ns_image, sel_registerName(c"alloc".as_ptr()));
        let image = msg1(alloc, sel_registerName(c"initWithData:".as_ptr()), data);
        if !image.is_null() {
            msg1_void(
                app,
                sel_registerName(c"setApplicationIconImage:".as_ptr()),
                image,
            );
            msg0_void(image, sel_registerName(c"release".as_ptr()));
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn apply_macos_dock_icon() {}

icon_assets!(
    ApplicationIcons,
    [
        ArrowLeft,
        ArrowRight,
        ArrowUpDown,
        Bookmark,
        BookmarkOff,
        Check,
        ChevronDown,
        ChevronLeft,
        ChevronRight,
        CirclePlay,
        Compass,
        Copy,
        FastForward,
        Heart,
        HeartOff,
        Image,
        LayoutGrid,
        Link,
        List,
        ListMinus,
        ListMusic,
        ListPlus,
        ListX,
        Loader,
        LogOut,
        Pause,
        Pencil,
        Play,
        Plus,
        RefreshCw,
        Repeat,
        Search,
        Settings,
        Shuffle,
        SkipForward,
        Sparkles,
        Speaker,
        Table,
        Trash,
        UserPen,
        Users,
        Volume2,
        VolumeX,
        X,
    ]
);

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        let embedded: Option<&'static [u8]> = match path {
            BRAND_MARK_PATH => Some(BRAND_MARK_SVG),
            PLAY_FILLED_PATH => Some(include_bytes!("../../../assets/icons/play-filled.svg")),
            PAUSE_FILLED_PATH => Some(include_bytes!("../../../assets/icons/pause-filled.svg")),
            HEART_FILLED_PATH => Some(include_bytes!("../../../assets/icons/heart-filled.svg")),
            BOOKMARK_FILLED_PATH => {
                Some(include_bytes!("../../../assets/icons/bookmark-filled.svg"))
            }
            _ => None,
        };
        if let Some(bytes) = embedded {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        if let Some(asset) = ApplicationIcons.load(path)? {
            return Ok(Some(asset));
        }
        ComponentAssets.load(path)
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        let mut paths = ComponentAssets.list(path)?;
        paths.extend(ApplicationIcons.list(path)?);
        if path.is_empty() || path == "brand" {
            paths.push(BRAND_MARK_PATH.into());
        }
        if path.is_empty() || path == "icons" {
            paths.extend([
                PLAY_FILLED_PATH.into(),
                PAUSE_FILLED_PATH.into(),
                HEART_FILLED_PATH.into(),
                BOOKMARK_FILLED_PATH.into(),
            ]);
        }
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embeds_valid_macos_icns_icon() {
        assert!(MACOS_APP_ICON.starts_with(b"icns"));
    }

    #[test]
    fn renders_brand_mark_svg() {
        let renderer = gpui::SvgRenderer::new(std::sync::Arc::new(Assets));
        let bytes = Assets.load(BRAND_MARK_PATH).unwrap().unwrap();
        let svg = renderer.parse_svg(&bytes).unwrap();
        let size = gpui::size(gpui::DevicePixels(24), gpui::DevicePixels(24));
        let image = renderer
            .render_parsed(&svg, gpui::SvgSize::ExactSize(size))
            .unwrap();
        assert!(
            image
                .as_bytes(0)
                .unwrap()
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] > 0)
        );
    }

    #[test]
    fn playback_icons_have_solid_interiors_and_a_clear_pause_gap() {
        let renderer = gpui::SvgRenderer::new(std::sync::Arc::new(Assets));
        let render = |path| {
            let bytes = Assets.load(path).unwrap().unwrap();
            let svg = renderer.parse_svg(&bytes).unwrap();
            let size = gpui::size(gpui::DevicePixels(24), gpui::DevicePixels(24));
            renderer
                .render_parsed(&svg, gpui::SvgSize::ExactSize(size))
                .unwrap()
        };
        let alpha = |image: &gpui::RenderImage, x: usize| {
            let width = image.size(0).width.0 as usize;
            image.as_bytes(0).unwrap()[(12 * width + x) * 4 + 3]
        };
        let play = render(PLAY_FILLED_PATH);
        let pause = render(PAUSE_FILLED_PATH);
        assert_eq!(alpha(&play, 12), 255);
        assert_eq!(alpha(&pause, 7), 255);
        assert_eq!(alpha(&pause, 12), 0);
        assert_eq!(alpha(&pause, 16), 255);
    }

    #[test]
    fn resolves_all_permission_and_status_bar_icons() {
        use gpui_kit::assets::IconName;

        let icons = [
            IconName::ArrowUpDown,
            IconName::Bookmark,
            IconName::BookmarkOff,
            IconName::Check,
            IconName::CircleCheck,
            IconName::CirclePlay,
            IconName::CircleX,
            IconName::Copy,
            IconName::ExternalLink,
            IconName::Eye,
            IconName::EyeOff,
            IconName::FastForward,
            IconName::Heart,
            IconName::HeartOff,
            IconName::Info,
            IconName::ListMinus,
            IconName::ListMusic,
            IconName::ListPlus,
            IconName::Loader,
            IconName::LogOut,
            IconName::Pause,
            IconName::Pencil,
            IconName::Play,
            IconName::Repeat,
            IconName::Shuffle,
            IconName::SkipForward,
            IconName::Trash,
            IconName::TriangleAlert,
            IconName::UserPen,
            IconName::X,
        ];
        for icon in icons {
            let bytes = Assets
                .load(icon.path().as_ref())
                .unwrap()
                .unwrap_or_else(|| panic!("missing embedded asset for {icon:?}"));
            assert!(!bytes.is_empty(), "empty embedded asset for {icon:?}");
        }
    }
}
