use crate::config::{
    Appearance, Config, Theme as ThemePreference,
    themes::{DEFAULT_RADIUS, DEFAULT_RADIUS_LG, DEFAULT_SHADOW, Themes},
};
use gpui::{App, Hsla, Pixels, Window, WindowBackgroundAppearance, px};
use gpui_kit::{
    base::{ReduceMotionPreference, set_reduce_motion_preference},
    component::{Theme, ThemeConfig, ThemeMode, ThemeRegistry},
};

const DEFAULT_SLIDER_THUMB: &str = "#ffffff";
use std::rc::Rc;

pub fn ui_size(size: f32) -> gpui::Rems {
    gpui::rems(size / Appearance::DEFAULT_FONT_SIZE)
}

pub fn layout_scale(window: &Window) -> f32 {
    f32::from(window.rem_size()) / Appearance::DEFAULT_FONT_SIZE
}

pub fn layout_width(window: &Window) -> f32 {
    f32::from(window.viewport_size().width) / layout_scale(window)
}

pub fn small_radius(radius: Pixels) -> Pixels {
    px((f32::from(radius) * 0.67).round())
}

pub fn apply(config: &Config, themes: &Themes, window: Option<&mut Window>, cx: &mut App) {
    let settings = &config.appearance;
    let selected_themes = &config.themes;
    let preference = if settings.animations {
        // System keeps the previous value on desktops without a motion preference.
        cx.set_reduce_motion(false);
        ReduceMotionPreference::System
    } else {
        ReduceMotionPreference::Reduce
    };
    set_reduce_motion_preference(preference, cx);

    let mode = match settings.theme {
        ThemePreference::System => window
            .as_ref()
            .map(|window| window.appearance())
            .unwrap_or_else(|| cx.window_appearance())
            .into(),
        ThemePreference::Light => ThemeMode::Light,
        ThemePreference::Dark => ThemeMode::Dark,
    };
    let registry = ThemeRegistry::global(cx);
    let base = if mode.is_dark() {
        registry.default_dark_theme().clone()
    } else {
        registry.default_light_theme().clone()
    };
    let selected = if mode.is_dark() {
        selected_themes.dark.as_str()
    } else {
        selected_themes.light.as_str()
    };
    let resolved = Rc::new(resolve_theme_config(&base, selected, mode, themes));

    Theme::change(mode, None, cx);
    crate::i18n::apply(settings.locale, None);
    let family = crate::fonts::configure(settings, cx);
    let theme = Theme::global_mut(cx);
    theme.apply_config(&resolved);
    theme.font_family = family;
    theme.font_size = px(settings.font_size * config.window.zoom as f32);
    apply_background_opacity(theme, settings.opacity);
    Theme::sync_base(cx);
    if let Some(window) = window {
        window.set_background_appearance(background(settings));
    }
    cx.refresh_windows();
}

fn resolve_theme_config(
    base: &ThemeConfig,
    selected: &str,
    mode: ThemeMode,
    themes: &Themes,
) -> ThemeConfig {
    let mut config = base.clone();
    config.radius = Some(base.radius.unwrap_or(DEFAULT_RADIUS));
    config.radius_lg = Some(base.radius_lg.unwrap_or(DEFAULT_RADIUS_LG));
    config.shadow = Some(base.shadow.unwrap_or(DEFAULT_SHADOW));
    let explicit_thumb = if !selected.trim().is_empty()
        && let Some(variant) = themes.variant(selected, mode)
    {
        variant.apply_to(&mut config);
        variant.slider_thumb_color.is_some()
    } else {
        false
    };
    if !explicit_thumb {
        config.colors.slider_thumb = Some(DEFAULT_SLIDER_THUMB.into());
    }
    config
}

fn scale_alpha(color: Hsla, opacity: f32) -> Hsla {
    color.alpha(color.a * opacity)
}

fn apply_background_opacity(theme: &mut Theme, opacity: f32) {
    let alpha = opacity.clamp(0., 1.);
    // Keep hover/active highlights subtle and translucent so cursor/pointer states don't feel heavy.
    let highlight_scale = if alpha < 1. { alpha.max(0.35) } else { 1. };
    theme.colors.list_hover = theme
        .colors
        .list_hover
        .alpha((theme.colors.list_hover.a * 0.72).min(0.55) * highlight_scale);
    theme.tokens.list_hover = theme.colors.list_hover.into();
    theme.colors.button_active = theme
        .colors
        .button_active
        .alpha((theme.colors.button_active.a * 0.75).min(0.6) * highlight_scale);
    theme.tokens.button_active = theme.colors.button_active.into();

    if alpha >= 1. {
        return;
    }
    let clear = gpui::transparent_black();

    // Root paints `tokens.background` behind the entire window; keep it transparent
    // so each region's own surface background is composited once at the target opacity.
    theme.colors.background = scale_alpha(theme.colors.background, alpha);
    theme.tokens.background = clear.into();

    theme.colors.sidebar = scale_alpha(theme.colors.sidebar, alpha);
    theme.tokens.sidebar = theme.colors.sidebar.into();

    theme.colors.title_bar = scale_alpha(theme.colors.title_bar, alpha);
    theme.tokens.title_bar = theme.colors.title_bar.into();

    theme.colors.status_bar = scale_alpha(theme.colors.status_bar, alpha);
    theme.tokens.status_bar = theme.colors.status_bar.into();

    for (color, token) in [
        (&mut theme.colors.accent, &mut theme.tokens.accent),
        (
            &mut theme.colors.sidebar_accent,
            &mut theme.tokens.sidebar_accent,
        ),
        (
            &mut theme.colors.button_hover,
            &mut theme.tokens.button_hover,
        ),
        (&mut theme.colors.list_active, &mut theme.tokens.list_active),
    ] {
        *color = scale_alpha(*color, highlight_scale);
        *token = (*color).into();
    }

    // Nested chrome inside regions should not stack another opaque/translucent fill.
    for (color, token) in [
        (&mut theme.colors.tab_bar, &mut theme.tokens.tab_bar),
        (&mut theme.colors.tab, &mut theme.tokens.tab),
        (&mut theme.colors.tab_active, &mut theme.tokens.tab_active),
        (&mut theme.colors.list, &mut theme.tokens.list),
        (&mut theme.colors.list_even, &mut theme.tokens.list_even),
        (&mut theme.colors.list_head, &mut theme.tokens.list_head),
        (&mut theme.colors.table, &mut theme.tokens.table),
        (&mut theme.colors.table_even, &mut theme.tokens.table_even),
        (&mut theme.colors.table_head, &mut theme.tokens.table_head),
        (&mut theme.colors.scrollbar, &mut theme.tokens.scrollbar),
    ] {
        *color = clear;
        *token = clear.into();
    }
}

pub fn background(settings: &Appearance) -> WindowBackgroundAppearance {
    if settings.background_blur {
        WindowBackgroundAppearance::Blurred
    } else if settings.opacity < 1. {
        WindowBackgroundAppearance::Transparent
    } else {
        WindowBackgroundAppearance::Opaque
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::component::ThemeColor;

    #[test]
    fn background_opacity_scales_only_background_surfaces_and_keeps_foreground_opaque() {
        let mut theme = Theme::default();
        theme.colors = *ThemeColor::dark();
        theme.tokens = (&theme.colors).into();
        let original_fg = theme.colors.foreground.a;
        let original_popover = theme.colors.popover.a;
        let original_bg = theme.colors.background.a;
        let original_sidebar = theme.colors.sidebar.a;

        apply_background_opacity(&mut theme, 0.5);

        assert!((theme.colors.background.a - original_bg * 0.5).abs() < 1e-4);
        assert!((theme.colors.sidebar.a - original_sidebar * 0.5).abs() < 1e-4);
        assert!(theme.colors.list_hover.a > 0.15 && theme.colors.list_hover.a < 0.35);
        assert!(theme.colors.button_active.a > 0.15 && theme.colors.button_active.a < 0.35);
        assert_eq!(theme.tokens.background.color.a, 0.);
        assert_eq!(theme.colors.tab_bar.a, 0.);
        assert_eq!(theme.colors.foreground.a, original_fg);
        assert_eq!(theme.colors.popover.a, original_popover);
    }

    #[test]
    fn slider_thumb_radius_and_shadow_default_and_override_from_themes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("themes.toml");
        let themes = Themes::load(Some(&path), None);
        let base = ThemeConfig::default();

        let default_dark = resolve_theme_config(&base, "", ThemeMode::Dark, &themes);
        assert_eq!(
            default_dark.colors.slider_thumb.as_deref(),
            Some(DEFAULT_SLIDER_THUMB)
        );
        assert_eq!(default_dark.radius, Some(DEFAULT_RADIUS));
        assert_eq!(default_dark.radius_lg, Some(DEFAULT_RADIUS_LG));
        assert_eq!(default_dark.shadow, Some(DEFAULT_SHADOW));

        let catppuccin = resolve_theme_config(&base, "catppuccin-mocha", ThemeMode::Dark, &themes);
        assert_eq!(
            catppuccin.colors.slider_thumb.as_deref(),
            Some(DEFAULT_SLIDER_THUMB)
        );

        std::fs::write(
            &path,
            "[custom.dark]\nradius = 0\nshadow = false\nslider_thumb_color = \"#fff2d6\"\n",
        )
        .unwrap();
        let custom_themes = Themes::load(Some(&path), None);
        let custom = resolve_theme_config(&base, "custom", ThemeMode::Dark, &custom_themes);
        assert_eq!(custom.colors.slider_thumb.as_deref(), Some("#fff2d6"));
        assert_eq!(custom.radius, Some(0));
        assert_eq!(custom.radius_lg, Some(0));
        assert_eq!(custom.shadow, Some(false));
    }
}
