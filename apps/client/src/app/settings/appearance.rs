use super::{
    controller::Settings,
    controls::{row, section, slider_row},
};
use crate::app::{Client, motion::feedback};
use crate::config::{HomeDestination, LibraryTab, Theme, ViewMode};
use gpui::{Anchor, Context, Div, prelude::*};
use gpui_kit::component::{
    ActiveTheme, Selectable, Sizable, ThemeMode,
    button::*,
    h_flex,
    input::Input,
    label::Label,
    menu::{DropdownMenu, PopupMenuItem},
    switch::Switch,
    v_flex,
};
use rust_i18n::t;

pub(super) fn render(client: &Client, settings: &Settings, cx: &mut Context<Client>) -> Div {
    v_flex()
        .w_full()
        .gap_4()
        .map(|form| appearance_section(form, settings, cx))
        .map(|form| themes_section(form, client, settings, cx))
        .map(|form| effect_section(form, settings, cx))
        .map(|form| library_section(form, settings, cx))
}

fn choice_button(
    id: (&'static str, usize),
    label: String,
    selected: bool,
) -> crate::app::motion::Action {
    Button::new(id)
        .small()
        .label(label)
        .when(selected, |button| button.primary())
        .selected(selected)
        .toggled(selected)
        .map(feedback)
}

fn appearance_section(form: Div, settings: &Settings, cx: &mut Context<Client>) -> Div {
    form.child(section(
        "appearance",
        t!("settings.display.section").into_owned(),
    ))
    .child(row(
        "appearance-locale",
        t!("settings.display.locale").into_owned(),
        locale_selector(settings.draft.appearance.locale, cx),
    ))
    .child(row(
        "appearance-theme",
        t!("settings.display.theme").into_owned(),
        h_flex().gap_1().children(
            [
                (Theme::System, t!("settings.display.theme_system")),
                (Theme::Light, t!("settings.display.theme_light")),
                (Theme::Dark, t!("settings.display.theme_dark")),
            ]
            .into_iter()
            .enumerate()
            .map(|(index, (theme, label))| {
                let selected = settings.draft.appearance.theme == theme;
                choice_button(("settings-theme", index), label.into_owned(), selected).on_click(
                    cx.listener(move |client, _, _, cx| {
                        if let Some(settings) = &mut client.settings {
                            settings.draft.appearance.theme = theme;
                        }
                        cx.notify();
                    }),
                )
            }),
        ),
    ))
    .child(row(
        "appearance-font",
        t!("settings.display.font").into_owned(),
        Input::new(&settings.font_family)
            .small()
            .aria_label(t!("settings.display.font_aria").into_owned()),
    ))
    .child(slider_row(
        "appearance-font-size",
        t!("settings.display.font_size").into_owned(),
        &settings.font_size,
        format!("{:.0}px", settings.font_size.read(cx).value().start()),
    ))
    .child(slider_row(
        "appearance-opacity",
        t!("settings.display.opacity").into_owned(),
        &settings.opacity,
        format!("{:.0}%", settings.opacity.read(cx).value().start() * 100.),
    ))
    .child(row(
        "appearance-blur",
        t!("settings.display.background_blur").into_owned(),
        Switch::new("background-blur")
            .checked(settings.draft.appearance.background_blur)
            .accessibility_label(t!("settings.display.background_blur").into_owned())
            .on_change(cx.listener(|client, checked: &bool, _, cx| {
                if let Some(settings) = &mut client.settings {
                    settings.draft.appearance.background_blur = *checked;
                }
                cx.notify();
            })),
    ))
    .child(row(
        "appearance-animations",
        t!("settings.display.animations").into_owned(),
        Switch::new("appearance-animations")
            .checked(settings.draft.appearance.animations)
            .accessibility_label(t!("settings.display.animations").into_owned())
            .on_change(cx.listener(|client, checked: &bool, _, cx| {
                if let Some(settings) = &mut client.settings {
                    settings.draft.appearance.animations = *checked;
                }
                cx.notify();
            })),
    ))
}

fn themes_section(
    form: Div,
    client: &Client,
    settings: &Settings,
    cx: &mut Context<Client>,
) -> Div {
    let light_names = client.themes.names_for(ThemeMode::Light);
    let dark_names = client.themes.names_for(ThemeMode::Dark);
    let has_themes = !light_names.is_empty() || !dark_names.is_empty();
    form.child(section(
        "themes",
        t!("settings.themes.section").into_owned(),
    ))
    .child(row(
        "themes-light-row",
        t!("settings.themes.light").into_owned(),
        theme_selector(
            "themes-light",
            &settings.draft.themes.light,
            light_names,
            false,
            cx,
        ),
    ))
    .child(row(
        "themes-dark-row",
        t!("settings.themes.dark").into_owned(),
        theme_selector(
            "themes-dark",
            &settings.draft.themes.dark,
            dark_names,
            true,
            cx,
        ),
    ))
    .when_some(client.themes.error.as_ref(), |view, error| {
        view.child(
            Label::new(error.clone())
                .text_xs()
                .text_color(cx.theme().danger),
        )
    })
    .when(!has_themes && client.themes.error.is_none(), |view| {
        view.child(
            Label::new(t!("settings.themes.hint").into_owned())
                .text_xs()
                .text_color(cx.theme().muted_foreground),
        )
    })
}

fn effect_section(form: Div, settings: &Settings, cx: &mut Context<Client>) -> Div {
    let effects = crate::app::effect::catalog();
    let active_descriptor = settings
        .draft
        .effect
        .active
        .as_deref()
        .and_then(crate::app::effect::find);
    let mut section_view = form
        .child(section(
            "effect",
            t!("settings.effect.section").into_owned(),
        ))
        .child(row(
            "effect-active-row",
            t!("settings.effect.active").into_owned(),
            effect_selector(settings.draft.effect.active.as_deref(), cx),
        ));
    if let Some(descriptor) = active_descriptor {
        for spec in descriptor.settings {
            if let Some(slider) = settings.effect_sliders.get(&(descriptor.key, spec.key)) {
                let current = spec.quantize(slider.read(cx).value().start());
                section_view = section_view.child(slider_row(
                    spec.label_id,
                    spec.label(),
                    slider,
                    format!("{current:.1}"),
                ));
            }
        }
    }
    section_view.when(effects.is_empty(), |view| {
        view.child(
            Label::new(t!("settings.effect.empty").into_owned())
                .text_xs()
                .text_color(cx.theme().muted_foreground),
        )
    })
}

fn library_section(form: Div, settings: &Settings, cx: &mut Context<Client>) -> Div {
    form.child(section(
        "library",
        t!("settings.library.section").into_owned(),
    ))
    .child(row(
        "library-home-destination",
        t!("settings.library.home_destination").into_owned(),
        h_flex().flex_wrap().gap_1().children(
            [
                (HomeDestination::Explore, t!("common.explore")),
                (HomeDestination::Albums, t!("common.albums")),
                (HomeDestination::Playlists, t!("common.playlists")),
                (HomeDestination::LikedSongs, t!("common.liked_songs")),
            ]
            .into_iter()
            .enumerate()
            .map(|(index, (destination, label))| {
                choice_button(
                    ("settings-home-destination", index),
                    label.into_owned(),
                    settings.draft.library.home_destination == destination,
                )
                .on_click(cx.listener(move |client, _, _, cx| {
                    if let Some(settings) = &mut client.settings {
                        settings.draft.library.home_destination = destination;
                    }
                    cx.notify();
                }))
            }),
        ),
    ))
    .child(row(
        "library-selected-tab",
        t!("settings.library.selected_tab").into_owned(),
        h_flex().flex_wrap().gap_1().children(
            [
                (LibraryTab::Albums, t!("common.albums")),
                (LibraryTab::Playlists, t!("common.playlists")),
            ]
            .into_iter()
            .enumerate()
            .map(|(index, (tab, label))| {
                let selected = settings.draft.library.selected_tab == tab;
                choice_button(
                    ("settings-library-tab", index),
                    label.into_owned(),
                    selected,
                )
                .on_click(cx.listener(move |client, _, _, cx| {
                    if let Some(settings) = &mut client.settings {
                        settings.draft.library.selected_tab = tab;
                    }
                    cx.notify();
                }))
            }),
        ),
    ))
    .child(row(
        "library-view-mode",
        t!("settings.library.view_mode").into_owned(),
        h_flex().gap_1().children(
            [
                (ViewMode::Grid, t!("settings.library.grid")),
                (ViewMode::Table, t!("settings.library.table")),
            ]
            .into_iter()
            .enumerate()
            .map(|(index, (mode, label))| {
                let selected = settings.draft.library.view_mode == mode;
                choice_button(("settings-view-mode", index), label.into_owned(), selected).on_click(
                    cx.listener(move |client, _, _, cx| {
                        if let Some(settings) = &mut client.settings {
                            settings.draft.library.view_mode = mode;
                        }
                        cx.notify();
                    }),
                )
            }),
        ),
    ))
}

fn locale_selector(
    current: crate::i18n::Locale,
    cx: &mut Context<Client>,
) -> impl IntoElement + use<> {
    let client = cx.entity().downgrade();
    Button::new("settings-locale")
        .small()
        .label(current.label())
        .dropdown_caret(true)
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |mut menu, _, _| {
            for locale in crate::i18n::Locale::ALL {
                let target = client.clone();
                menu = menu.item(
                    PopupMenuItem::new(locale.label())
                        .checked(current == locale)
                        .on_click(move |_, _, cx| {
                            let _ = target.update(cx, |client, cx| {
                                if let Some(settings) = &mut client.settings {
                                    settings.draft.appearance.locale = locale;
                                }
                                cx.notify();
                            });
                        }),
                );
            }
            menu
        })
}

fn theme_selector(
    id: &'static str,
    current: &str,
    names: Vec<String>,
    dark: bool,
    cx: &mut Context<Client>,
) -> impl IntoElement + use<> {
    let selected = current.trim().to_owned();
    let label = if selected.is_empty() {
        t!("common.default").into_owned()
    } else if names.iter().any(|name| name == &selected) {
        selected.clone()
    } else {
        t!("settings.themes.missing", name = &selected).into_owned()
    };
    let client = cx.entity().downgrade();
    Button::new(id)
        .small()
        .label(label)
        .dropdown_caret(true)
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |mut menu, _, _| {
            let reset = client.clone();
            menu = menu.item(
                PopupMenuItem::new(t!("common.default").into_owned())
                    .checked(selected.is_empty())
                    .on_click(move |_, _, cx| {
                        let _ = reset.update(cx, |client, cx| {
                            if let Some(settings) = &mut client.settings {
                                if dark {
                                    settings.draft.themes.dark.clear();
                                } else {
                                    settings.draft.themes.light.clear();
                                }
                            }
                            cx.notify();
                        });
                    }),
            );
            for name in &names {
                let target = client.clone();
                let value = name.clone();
                let is_selected = selected == value;
                menu = menu.item(
                    PopupMenuItem::new(value.clone())
                        .checked(is_selected)
                        .on_click(move |_, _, cx| {
                            let value = value.clone();
                            let _ = target.update(cx, |client, cx| {
                                if let Some(settings) = &mut client.settings {
                                    if dark {
                                        settings.draft.themes.dark = value;
                                    } else {
                                        settings.draft.themes.light = value;
                                    }
                                }
                                cx.notify();
                            });
                        }),
                );
            }
            menu
        })
}

fn effect_selector(current: Option<&str>, cx: &mut Context<Client>) -> impl IntoElement + use<> {
    let selected = current
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .map(str::to_owned);
    let label = match selected.as_deref() {
        None => t!("settings.effect.none").into_owned(),
        Some(key) => crate::app::effect::find(key)
            .map(crate::app::effect::EffectDescriptor::label)
            .unwrap_or_else(|| t!("settings.effect.missing", key = key).into_owned()),
    };
    let client = cx.entity().downgrade();
    Button::new("settings-effect")
        .small()
        .label(label)
        .dropdown_caret(true)
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |mut menu, _, _| {
            let reset = client.clone();
            menu = menu.item(
                PopupMenuItem::new(t!("settings.effect.none").into_owned())
                    .checked(selected.is_none())
                    .on_click(move |_, _, cx| {
                        let _ = reset.update(cx, |client, cx| {
                            if let Some(settings) = &mut client.settings {
                                settings.draft.effect.active = None;
                            }
                            cx.notify();
                        });
                    }),
            );
            for descriptor in crate::app::effect::catalog() {
                let target = client.clone();
                let key = descriptor.key;
                let is_selected = selected.as_deref() == Some(key);
                menu = menu.item(
                    PopupMenuItem::new(descriptor.label())
                        .checked(is_selected)
                        .on_click(move |_, _, cx| {
                            let _ = target.update(cx, |client, cx| {
                                if let Some(settings) = &mut client.settings {
                                    settings.draft.effect.active = Some(key.to_owned());
                                }
                                cx.notify();
                            });
                        }),
                );
            }
            menu
        })
}
