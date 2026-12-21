#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]

extern crate gpui_kit as gpui;

rust_i18n::i18n!("locales", fallback = "en-US");

mod app;
mod appearance;
mod assets;
mod config;
mod fonts;
mod i18n;
mod integration;

use gpui::{
    App, Bounds, TitlebarOptions, WindowBounds, WindowOptions, point, prelude::*, px, size,
};

fn main() {
    if std::env::args().any(|arg| arg == "--check-integration") {
        if let Err(error) = integration::check() {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    let (invitations, links) = async_channel::bounded::<String>(8);
    let application = gpui_kit::application().with_assets(assets::Assets);
    application.on_open_urls(move |urls| {
        for url in urls {
            if url.starts_with("rorotify://gam/") {
                let _ = invitations.try_send(url);
            }
        }
    });
    application.run(move |cx: &mut App| {
        assets::apply_macos_dock_icon();
        gpui_kit::init(cx);
        let config = config::ConfigStore::load();
        let _ = integration::credentials::Credentials::ensure_default_config();
        let themes = config::themes::Themes::load(
            config.themes_path().as_deref(),
            config::themes::Themes::default_state_path().as_deref(),
        );
        appearance::apply(&config.value, &themes, None, cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let preferences = &config.value.window;
        let dimensions = size(px(preferences.width), px(preferences.height));
        let mut bounds = match (preferences.restore_bounds, preferences.x.zip(preferences.y)) {
            (true, Some((x, y))) => Bounds::new(point(px(x), px(y)), dimensions),
            _ => Bounds::centered(None, dimensions, cx),
        };
        if !cx
            .displays()
            .iter()
            .any(|display| display.bounds().intersects(&bounds))
        {
            bounds = Bounds::centered(None, dimensions, cx);
        }
        let bounds = if preferences.restore_bounds && preferences.maximized {
            WindowBounds::Maximized(bounds)
        } else {
            WindowBounds::Windowed(bounds)
        };
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(bounds),
                window_background: appearance::background(&config.value.appearance),
                window_min_size: Some(size(px(1080.), px(600.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Rorotify".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(12.), px(12.))),
                }),
                ..gpui_kit::component::TitleBar::window_options()
            },
            cx,
            move |window, cx| cx.new(|cx| app::Client::new(window, config, themes, links, cx)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
