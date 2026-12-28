use crate::app::cursor::Target;
use crate::appearance::ui_size;
use crate::fonts::media_label;
use gpui::{Context, Div, SharedString, div, prelude::*, px};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::{h_flex, label::Label, v_flex};
use rust_i18n::t;

use super::{progress, volume};
use crate::{
    app::{
        Client,
        components::{icon_button, toggle_icon_button},
    },
    integration::{catalog::is_valid_library_uri, playback::PlaybackCommand},
};
use rorotify_core::RepeatMode;

pub(crate) fn render(client: &Client, cx: &mut Context<Client>) -> Div {
    let playback = &client.playback;
    let library = &client.library;
    let cursor = &client.cursor;
    let seek = &client.seek_slider;
    let seeking = client.seeking;
    let volume = &client.volume_slider;
    let progress_width = client.config.value.playback.progress_bar_size;
    let colors = cx.theme();
    let track = playback.state.track.as_ref();
    let like_uri = track
        .map(|t| t.uri.as_str())
        .filter(|uri| is_valid_library_uri(uri))
        .map(str::to_owned);
    let playlist_track = track
        .filter(|t| is_valid_library_uri(&t.uri))
        .map(|t| t.uri.clone());
    let album = playback.playing_album();
    let save_album_id = album
        .as_ref()
        .map(|(_, collection)| collection.id.as_str())
        .filter(|id| crate::app::library::album_uri(id).is_some())
        .map(str::to_owned);
    let enabled = playback.can_control();
    let playing = playback.playing();
    let shuffle = playback.queue.shuffled();
    let repeat = playback.queue.repeat();
    let repeat_enabled = playback.permits(&rorotify_gam::state::Action::Repeat {
        mode: repeat.next(),
    });
    let muted_icon = colors.muted_foreground;
    let active_icon = colors.foreground;
    h_flex()
        .h(ui_size(76.))
        .flex_shrink_0()
        .px_4()
        .gap_6()
        .bg(colors.background)
        .border_t_1()
        .border_color(colors.border)
        .child(
            h_flex()
                .w(ui_size(324.))
                .max_w(gpui::relative(0.29))
                .min_w_0()
                .gap_3()
                .child(crate::app::artwork::render(playback.artwork_url(), 42., cx))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            media_label(
                                track
                                    .map(|t| t.title.clone())
                                    .unwrap_or_else(|| t!("playback.no_track").into_owned()),
                                cx,
                            )
                            .truncate(),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .min_w_0()
                                .gap_1()
                                .text_sm()
                                .text_color(colors.muted_foreground)
                                .child(
                                    div()
                                        .min_w_0()
                                        .id("now-playing-artist")
                                        .when(playback.playing_artist_uri().is_some(), |view| {
                                            cursor
                                                .mark(Target::Artist, view, cx)
                                                .role(gpui::Role::Button)
                                                .aria_label(
                                                    t!("library.primary_artist").into_owned(),
                                                )
                                                .cursor_pointer()
                                                .hover(|style| {
                                                    style.underline().text_color(active_icon)
                                                })
                                                .on_click(cx.listener(|client, _, window, cx| {
                                                    client.point(Target::Artist, window, cx);
                                                    client.activate_artist(window, cx);
                                                }))
                                        })
                                        .when(album.is_some(), |v| v.max_w(gpui::relative(0.45)))
                                        .child(
                                            media_label(
                                                track
                                                    .map(|t| t.artist.clone())
                                                    .unwrap_or_else(|| playback.status()),
                                                cx,
                                            )
                                            .truncate(),
                                        ),
                                )
                                .when_some(album, |row, (uri, album)| {
                                    row.child("/").child(
                                        div()
                                            .id("now-playing-album")
                                            .map(|view| cursor.mark(Target::Album, view, cx))
                                            .min_w_0()
                                            .role(gpui::Role::Button)
                                            .aria_label(
                                                t!(
                                                    "playback.open_album_aria",
                                                    title = &album.title
                                                )
                                                .into_owned(),
                                            )
                                            .cursor_pointer()
                                            .hover(|s| s.underline().text_color(colors.foreground))
                                            .child(media_label(album.title.clone(), cx).truncate())
                                            .on_click(cx.listener(move |client, _, window, cx| {
                                                client.point(Target::Album, window, cx);
                                                client.open_playing_album(
                                                    album.clone(),
                                                    uri.clone(),
                                                    window,
                                                    cx,
                                                );
                                            })),
                                    )
                                }),
                        ),
                )
                .when(like_uri.is_some() || save_album_id.is_some(), |row| {
                    row.child(
                        h_flex()
                            .flex_shrink_0()
                            .gap_1()
                            .when_some(like_uri, |actions, uri| {
                                let liked = library.is_track_liked(&uri);
                                let busy = library.is_saved_busy(&uri);
                                let label = if liked {
                                    t!("library.unlike_track")
                                } else {
                                    t!("library.like_track")
                                }
                                .into_owned();
                                actions.child(
                                    toggle_icon_button(
                                        "now-playing-like",
                                        liked,
                                        IconName::Heart,
                                        crate::assets::HEART_FILLED_PATH,
                                        IconName::HeartOff,
                                        label,
                                    )
                                    .target(Target::LikeTrack, cx)
                                    .disabled(busy)
                                    .on_click(cx.listener(
                                        move |client, _, _, cx| {
                                            client.toggle_track_liked(uri.clone(), cx);
                                        },
                                    )),
                                )
                            })
                            .when_some(save_album_id, |actions, album_id| {
                                let saved = library.is_album_saved(&album_id);
                                let busy = library.is_album_busy(&album_id);
                                let label = if saved {
                                    t!("library.remove_album")
                                } else {
                                    t!("library.save_album")
                                }
                                .into_owned();
                                actions.child(
                                    toggle_icon_button(
                                        "now-playing-save-album",
                                        saved,
                                        IconName::Bookmark,
                                        crate::assets::BOOKMARK_FILLED_PATH,
                                        IconName::BookmarkOff,
                                        label,
                                    )
                                    .target(Target::SaveAlbum, cx)
                                    .disabled(busy)
                                    .on_click(cx.listener(
                                        move |client, _, _, cx| {
                                            client.toggle_album_saved(album_id.clone(), cx);
                                        },
                                    )),
                                )
                            })
                            .when_some(playlist_track, |actions, uri| {
                                actions.child(
                                    icon_button(
                                        "now-playing-add-to-playlist",
                                        IconName::ListPlus,
                                        t!("library.add_to_playlist").into_owned(),
                                    )
                                    .target(Target::AddToPlaylist, cx)
                                    .on_click(cx.listener(
                                        move |client, event: &gpui::ClickEvent, _, cx| {
                                            client.open_playlist_picker(
                                                uri.clone(),
                                                event.position(),
                                                true,
                                                cx,
                                            );
                                        },
                                    )),
                                )
                            }),
                    )
                }),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .items_center()
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(
                            control(
                                "shuffle",
                                Target::Shuffle,
                                IconName::Shuffle,
                                t!("playback.shuffle").into_owned(),
                                PlaybackCommand::Shuffle(!shuffle),
                                playback.permits(&rorotify_gam::state::Action::Shuffle {
                                    enabled: !shuffle,
                                }),
                                cx,
                            )
                            .style(|button| button.rounded_full().size(ui_size(30.)))
                            .icon_color(if shuffle {
                                active_icon
                            } else {
                                muted_icon
                            }),
                        )
                        .child(
                            control(
                                "previous",
                                Target::Previous,
                                IconName::ChevronLeft,
                                t!("playback.previous").into_owned(),
                                PlaybackCommand::Previous,
                                playback.queue.current().is_some()
                                    && playback.permits(&rorotify_gam::state::Action::Previous),
                                cx,
                            )
                            .style(|button| button.rounded_full().size(ui_size(30.)))
                            .icon_color(active_icon),
                        )
                        .child(
                            icon_button(
                                "play",
                                if playing {
                                    IconName::Pause
                                } else {
                                    IconName::Play
                                },
                                if playing {
                                    t!("playback.pause").into_owned()
                                } else {
                                    t!("playback.play").into_owned()
                                },
                            )
                            .target(Target::Play, cx)
                            .disabled(
                                (!enabled && playback.queue.is_empty())
                                    || !playback.permits(&if playing {
                                        rorotify_gam::state::Action::Pause
                                    } else {
                                        rorotify_gam::state::Action::Play
                                    }),
                            )
                            .on_click(cx.listener(|client, _, _, cx| {
                                let previous = client.playback.active_session_id;
                                client.playback.toggle();
                                client.notify_playback(cx);
                                if previous != client.playback.active_session_id {
                                    client.notify_queue(cx);
                                }
                            }))
                            .primary()
                            .style(|button| button.rounded_full().size(ui_size(34.)))
                            .icon_offset_x(if playing {
                                px(0.)
                            } else {
                                px(1.5)
                            }),
                        )
                        .child(
                            control(
                                "next",
                                Target::Next,
                                IconName::ChevronRight,
                                t!("playback.next").into_owned(),
                                PlaybackCommand::Next,
                                playback.permits(&rorotify_gam::state::Action::Next)
                                    && (playback.queue.can_advance()
                                        || !playback.gam_active()
                                            && playback.active_session_id.is_some()),
                                cx,
                            )
                            .style(|button| button.rounded_full().size(ui_size(30.)))
                            .icon_color(active_icon),
                        )
                        .child(
                            h_flex()
                                .relative()
                                .child(
                                    control(
                                        "repeat",
                                        Target::Repeat,
                                        IconName::Repeat,
                                        match repeat {
                                            RepeatMode::Off => t!("playback.repeat_off"),
                                            RepeatMode::Context => t!("playback.repeat_context"),
                                            RepeatMode::Track => t!("playback.repeat_track"),
                                        }
                                        .into_owned(),
                                        PlaybackCommand::Repeat(repeat.next()),
                                        repeat_enabled,
                                        cx,
                                    )
                                    .style(|button| button.rounded_full().size(ui_size(30.)))
                                    .icon_color(
                                        if repeat == RepeatMode::Off {
                                            muted_icon
                                        } else {
                                            active_icon
                                        },
                                    ),
                                )
                                .when(repeat == RepeatMode::Track, |element| {
                                    element.child(
                                        div()
                                            .absolute()
                                            .right(ui_size(2.))
                                            .bottom(ui_size(2.))
                                            .when(!repeat_enabled, |badge| badge.opacity(0.45))
                                            .child(
                                                Label::new("1")
                                                    .text_size(ui_size(9.))
                                                    .line_height(ui_size(9.))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(active_icon),
                                            ),
                                    )
                                }),
                        ),
                )
                .child(
                    progress::render(playback, seek, seeking, progress_width, cx)
                        .map(|bar| cursor.mark(Target::Seek, bar, cx)),
                ),
        )
        .child(
            h_flex()
                .w(ui_size(324.))
                .max_w(gpui::relative(0.29))
                .min_w_0()
                .justify_end()
                .child(volume::render(playback, volume, cx)),
        )
}

fn control(
    id: &'static str,
    target: Target,
    icon: IconName,
    label: impl Into<SharedString>,
    command: PlaybackCommand,
    enabled: bool,
    cx: &Context<Client>,
) -> crate::app::motion::Action {
    icon_button(id, icon, label)
        .target(target, cx)
        .disabled(!enabled)
        .on_click(cx.listener(move |client, _, _, cx| {
            let changes_queue = matches!(
                command,
                PlaybackCommand::Next
                    | PlaybackCommand::Previous
                    | PlaybackCommand::Shuffle(_)
                    | PlaybackCommand::Repeat(_)
            );
            client.playback.send(command.clone());
            client.notify_playback(cx);
            if changes_queue {
                client.notify_queue(cx);
            }
        }))
}
