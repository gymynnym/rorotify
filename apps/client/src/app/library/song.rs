use std::{cell::Cell, rc::Rc};

use gpui::{
    Anchor, AnyElement, Context, DismissEvent, Div, Entity, Focusable, MouseButton, Pixels, Point,
    Stateful, Subscription, Window, anchored, canvas, deferred, div, prelude::*, px,
};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme, h_flex,
        menu::{PopupMenu, PopupMenuItem},
    },
};
use rust_i18n::t;

use super::{Library, actions::QueueAction};
use crate::{
    app::{
        Client, Overlay,
        components::{icon_button, leading_icon, toggle_icon_button},
        cursor::Target,
    },
    appearance::ui_size,
    integration::catalog::{Item, Song, is_valid_library_uri},
};

pub(super) const ACTION_WIDTH: f32 = 60.;
const HOVER_GROUP: &str = "library-song";

#[derive(Default)]
pub(super) struct SongMenuState {
    open: Option<OpenMenu>,
    anchor: Rc<Cell<Option<MenuAnchor>>>,
}

#[derive(Clone, Copy)]
struct MenuAnchor {
    index: usize,
    position: Point<Pixels>,
}

struct OpenMenu {
    menu: Entity<PopupMenu>,
    _dismiss: Subscription,
    position: Point<Pixels>,
    index: usize,
    uri: String,
}

impl SongMenuState {
    pub(super) fn clear_anchor(&self) {
        self.anchor.set(None);
    }
}

#[derive(Debug, PartialEq)]
struct Permissions {
    play: bool,
    enqueue: bool,
    save: bool,
    playlist: bool,
}

impl Permissions {
    fn new(song: &Song, play: bool, enqueue: bool, save_busy: bool) -> Self {
        let available = !song.unavailable;
        let playlist = available && is_valid_library_uri(&song.track.uri);
        Self {
            play: available && play,
            enqueue: available && enqueue,
            save: playlist && !save_busy,
            playlist,
        }
    }
}

pub(super) fn duration(song: &Song) -> String {
    let seconds = song.track.duration_ms / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn like_label(liked: bool) -> String {
    if liked {
        t!("library.unlike_track")
    } else {
        t!("library.like_track")
    }
    .into_owned()
}

fn reveal(element: Div, visible: bool) -> Div {
    element.when(!visible, |element| {
        element
            .invisible()
            .group_hover(HOVER_GROUP, |style| style.visible())
    })
}

pub(super) fn interactive(
    row: Stateful<Div>,
    index: usize,
    cx: &mut Context<Client>,
) -> Stateful<Div> {
    row.group(HOVER_GROUP)
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |client, event: &gpui::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                client.point(Target::Item(index), window, cx);
                client.open_song_menu(index, event.position, window, cx);
            }),
        )
        .on_click(
            cx.listener(move |client, event: &gpui::ClickEvent, window, cx| {
                if event.click_count() == 2 {
                    client.library_target(Target::Item(index), QueueAction::Play, window, cx);
                }
            }),
        )
}

pub(super) fn controls(
    client: &Client,
    song: &Song,
    index: usize,
    cx: &mut Context<Client>,
) -> Div {
    let library = &client.library;
    let uri = song.track.uri.clone();
    let selected = client.cursor.current() == Some(Target::Item(index));
    let open = library
        .song_menu
        .open
        .as_ref()
        .is_some_and(|menu| menu.index == index);
    let likeable = !song.unavailable && is_valid_library_uri(&uri);
    let liked = likeable && library.is_track_liked(&uri);
    h_flex()
        .relative()
        .w(ui_size(ACTION_WIDTH))
        .flex_shrink_0()
        .justify_end()
        .gap_1()
        .when(likeable, |row| {
            row.child(
                reveal(div(), liked || selected || open).child(
                    toggle_icon_button(
                        ("library-like-song", index),
                        liked,
                        IconName::Heart,
                        crate::assets::HEART_FILLED_PATH,
                        IconName::HeartOff,
                        like_label(liked),
                    )
                    .disabled(library.is_saved_busy(&uri))
                    .on_click(cx.listener(move |client, _, _, cx| {
                        cx.stop_propagation();
                        client.toggle_track_liked(uri.clone(), cx);
                    })),
                ),
            )
        })
        .child(
            icon_button(
                ("library-song-menu", index),
                IconName::Ellipsis,
                t!("library.track_actions").into_owned(),
            )
            .icon_color(if open || selected {
                cx.theme().foreground
            } else {
                cx.theme().muted_foreground
            })
            .disabled(song.unavailable)
            .on_click(cx.listener(
                move |client, event: &gpui::ClickEvent, window, cx| {
                    cx.stop_propagation();
                    client.open_song_menu(index, event.position(), window, cx);
                },
            )),
        )
        .when(selected, |row| {
            let anchor = library.song_menu.anchor.clone();
            row.child(
                canvas(
                    move |bounds, _, _| {
                        anchor.set(Some(MenuAnchor {
                            index,
                            position: bounds.bottom_right(),
                        }))
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
        })
}

impl Library {
    pub(in crate::app) fn song_at(&self, index: usize) -> Option<&Song> {
        let offset = usize::from(self.main_has_liked_songs());
        match self.page.items.get(index.checked_sub(offset)?)? {
            Item::Song(song) if !song.unavailable && !self.pending_page() => Some(song),
            _ => None,
        }
    }
}

impl Client {
    pub(in crate::app) fn open_selected_song_menu(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.focus.is_focused(window)
            || self.library.playlist_moving()
            || self.cursor.visual.is_some()
        {
            return false;
        }
        let Some(MenuAnchor { index, position }) = self.library.song_menu.anchor.get() else {
            return false;
        };
        if self.cursor.current() != Some(Target::Item(index))
            || !self.library.visible.contains(&index)
        {
            return false;
        }
        self.open_song_menu(index, position, window, cx)
    }

    fn open_song_menu(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.overlay != Overlay::None || self.library.playlist_picker_open() {
            return false;
        }
        let Some(song) = self.library.song_at(index) else {
            return false;
        };
        let uri = &song.track.uri;
        let idle = self.library.collection_action.is_none();
        let permissions = Permissions::new(
            song,
            idle && self.playback.play_now_available(),
            idle && self.playback.queue_available(),
            self.library.is_saved_busy(uri),
        );
        let liked = self.library.is_track_liked(uri);
        let queue_item = |label: String, icon, enabled: bool, action| {
            let song = song.clone();
            PopupMenuItem::new(label)
                .icon(leading_icon(icon))
                .disabled(!enabled)
                .on_click(cx.listener(move |client, _, _, cx| {
                    client.library_song(&song, action, cx);
                }))
        };
        let play = queue_item(
            t!("library.play_now").into_owned(),
            IconName::Play,
            permissions.play,
            QueueAction::Play,
        );
        let enqueue = queue_item(
            t!("library.enqueue").into_owned(),
            IconName::Plus,
            permissions.enqueue,
            QueueAction::Enqueue,
        );
        let enqueue_next = queue_item(
            t!("library.enqueue_next").into_owned(),
            IconName::SkipForward,
            permissions.enqueue,
            QueueAction::EnqueueNext,
        );
        let playlist_uri = uri.clone();
        let playlist = PopupMenuItem::new(t!("library.add_to_playlist").into_owned())
            .icon(leading_icon(IconName::ListPlus))
            .disabled(!permissions.playlist)
            .on_click(cx.listener(move |client, _, _, cx| {
                client.open_playlist_picker(playlist_uri.clone(), position, false, cx);
            }));
        let like_uri = uri.clone();
        let like = PopupMenuItem::new(like_label(liked))
            .icon(leading_icon(if liked {
                IconName::HeartOff
            } else {
                IconName::Heart
            }))
            .disabled(!permissions.save)
            .on_click(cx.listener(move |client, _, _, cx| {
                if client.library.is_track_liked(&like_uri) == liked {
                    client.toggle_track_liked(like_uri.clone(), cx);
                }
            }));
        let remove = self
            .library
            .can_remove_from_playlist(self.playback.user_id())
            .map(|playlist| {
                let id = playlist.id.clone();
                let uri = uri.clone();
                PopupMenuItem::new(t!("library.remove_from_playlist").into_owned())
                    .icon(leading_icon(IconName::ListMinus))
                    .danger()
                    .disabled(
                        !permissions.playlist || self.library.playlist_edit.busy_playlist.is_some(),
                    )
                    .on_click(cx.listener(move |client, _, _, cx| {
                        client.remove_track_from_playlist(id.clone(), uri.clone(), cx);
                    }))
            });
        let credits = song
            .artists
            .iter()
            .map(|artist| {
                let id = artist.id.clone();
                PopupMenuItem::new(t!("library.open_artist", name = &artist.name).into_owned())
                    .icon(leading_icon(IconName::Users))
                    .on_click(cx.listener(move |client, _, window, cx| {
                        client.lookup_library(
                            crate::integration::catalog::Lookup::Artist(id.clone()),
                            window,
                            cx,
                        );
                    }))
            })
            .collect::<Vec<_>>();
        let menu = PopupMenu::build(window, cx, |menu, _, _| {
            menu.action_context(self.focus.clone())
                .accessibility_label(t!("library.track_actions").into_owned())
                .item(enqueue)
                .item(enqueue_next)
                .item(play)
                .separator()
                .item(playlist)
                .item(like)
                .when(!credits.is_empty(), |menu| {
                    credits
                        .into_iter()
                        .fold(menu.separator(), |menu, credit| menu.item(credit))
                })
                .when_some(remove, |menu, item| menu.separator().item(item))
        });
        let dismiss = cx.subscribe(&menu, |client, _, _: &DismissEvent, cx| {
            client.library.song_menu.open = None;
            cx.notify();
        });
        menu.focus_handle(cx).focus(window, cx);
        self.library.song_menu.open = Some(OpenMenu {
            menu,
            _dismiss: dismiss,
            position,
            index,
            uri: uri.clone(),
        });
        cx.notify();
        true
    }

    pub(in crate::app) fn render_song_menu(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let open = self.library.song_menu.open.as_ref()?;
        let focus = open.menu.focus_handle(cx);
        if self.overlay != Overlay::None
            || self.library.playlist_picker_open()
            || self
                .library
                .song_at(open.index)
                .is_none_or(|song| song.track.uri != open.uri)
        {
            if focus.is_focused(window) {
                self.focus.focus(window, cx);
            }
            self.library.song_menu.open = None;
            return None;
        }
        Some(
            deferred(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_scroll(|_, _, cx| cx.stop_propagation())
                    .child(
                        anchored()
                            .anchor(Anchor::TopRight)
                            .position(open.position)
                            .snap_to_window_with_margin(px(8.))
                            .child(open.menu.clone()),
                    ),
            )
            .with_priority(gpui_kit::base::POPUP_PRIORITY)
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(unavailable: bool, valid: bool) -> Song {
        Song {
            artists: Default::default(),
            track: rorotify_core::Track {
                uri: if valid {
                    "spotify:track:abcdefghijklmnopqrstuv".into()
                } else {
                    String::new()
                },
                ..Default::default()
            },
            disc: 1,
            number: 1,
            unavailable,
        }
    }

    #[test]
    fn unavailable_tracks_disable_every_mutation() {
        assert_eq!(
            Permissions::new(&track(true, true), true, true, false),
            Permissions {
                play: false,
                enqueue: false,
                save: false,
                playlist: false,
            }
        );
    }

    #[test]
    fn playback_and_library_permissions_are_independent() {
        assert_eq!(
            Permissions::new(&track(false, true), false, false, false),
            Permissions {
                play: false,
                enqueue: false,
                save: true,
                playlist: true,
            }
        );
        assert_eq!(
            Permissions::new(&track(false, false), true, true, false),
            Permissions {
                play: true,
                enqueue: true,
                save: false,
                playlist: false,
            }
        );
    }

    #[test]
    fn busy_mutations_only_disable_the_affected_action() {
        let permissions = Permissions::new(&track(false, true), false, true, true);
        assert!(!permissions.save && !permissions.play);
        assert!(permissions.enqueue && permissions.playlist);
    }
}
