use crate::app::cursor::Target;
use gpui::{Context, Div, prelude::*};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Sizable, button::*, h_flex};
use rust_i18n::t;
use std::time::Duration;

use crate::{
    app::{
        Client,
        components::{icon_button, toggle_icon_button},
    },
    integration::catalog::{
        Collection, CollectionKind, CollectionTracks, Location, Song, is_valid_library_uri,
    },
};

const NOTICE_AUTO_DISMISS: Duration = Duration::from_secs(4);

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::app) enum ActionNotice {
    Success(String),
    Info(String),
}

#[derive(Clone, Copy)]
pub(super) enum QueueAction {
    Play,
    Enqueue,
}

pub(super) struct PendingCollection {
    pub id: u64,
    pub action: QueueAction,
    pub title: String,
}

impl Client {
    pub(super) fn set_library_notice(
        &mut self,
        notice: ActionNotice,
        auto_clear: bool,
        cx: &mut Context<Self>,
    ) {
        self.library.action_notice = Some(notice);
        self.library.action_notice_timer = auto_clear.then(|| {
            cx.spawn(async move |client, cx| {
                cx.background_executor().timer(NOTICE_AUTO_DISMISS).await;
                let _ = client.update(cx, |client, cx| {
                    client.library.action_notice = None;
                    client.library.action_notice_timer = None;
                    cx.notify();
                });
            })
        });
    }

    pub(in crate::app) fn cancel_library_collection(&mut self, cx: &mut Context<Self>) {
        self.library.connection.cancel_collection();
        self.library.collection_action = None;
        self.set_library_notice(
            ActionNotice::Info(t!("library.error.load_cancelled").into_owned()),
            true,
            cx,
        );
        cx.notify();
    }

    pub(in crate::app) fn dismiss_library_action(&mut self, cx: &mut Context<Self>) {
        self.library.action_error = None;
        self.library.action_notice = None;
        self.library.action_notice_timer = None;
        cx.notify();
    }

    pub(super) fn library_song(
        &mut self,
        song: &Song,
        action: QueueAction,
        cx: &mut Context<Self>,
    ) {
        if song.unavailable || self.library.collection_action.is_some() {
            return;
        }
        self.library.action_notice = None;
        self.library.action_notice_timer = None;
        let result = match action {
            QueueAction::Play => self.playback.play_track(song.track.clone()),
            QueueAction::Enqueue => self
                .playback
                .enqueue_tracks(vec![song.track.clone()])
                .map(|_| ()),
        };
        match result {
            Ok(()) => {
                self.library.action_error = None;
                if matches!(action, QueueAction::Enqueue) {
                    self.set_library_notice(
                        ActionNotice::Success(t!("library.enqueued_track").into_owned()),
                        true,
                        cx,
                    );
                }
            }
            Err(error) => self.library.action_error = Some(error.to_string()),
        }
        cx.notify();
    }

    pub(super) fn library_collection(
        &mut self,
        collection: Collection,
        action: QueueAction,
        cx: &mut Context<Self>,
    ) {
        let title = collection.title.clone();
        self.library_track_batch(Location::Detail(collection), title, action, cx);
    }

    pub(super) fn library_liked_songs(&mut self, action: QueueAction, cx: &mut Context<Self>) {
        self.library_track_batch(
            Location::LikedSongs,
            t!("common.liked_songs").into_owned(),
            action,
            cx,
        );
    }

    fn library_track_batch(
        &mut self,
        location: Location,
        title: String,
        action: QueueAction,
        cx: &mut Context<Self>,
    ) {
        if !self.playback.queue_available() || self.library.collection_action.is_some() {
            return;
        }
        self.library.action_error = None;
        self.library.action_notice = None;
        self.library.action_notice_timer = None;
        let id = self.library.next_request;
        self.library.next_request = id.wrapping_add(1);
        if self.library.connection.collection(id, location) {
            self.library.collection_action = Some(PendingCollection { id, action, title });
        } else {
            self.library.action_error = Some(t!("library.error.request_all_failed").into_owned());
        }
        cx.notify();
    }

    pub(super) fn apply_library_collection(
        &mut self,
        id: u64,
        result: Result<CollectionTracks, String>,
        cx: &mut Context<Self>,
    ) {
        if !self
            .library
            .collection_action
            .as_ref()
            .is_some_and(|action| action.id == id)
        {
            return;
        }
        let pending = self.library.collection_action.take().unwrap();
        let result = result.and_then(|batch| {
            let result = match pending.action {
                QueueAction::Play => self.playback.play_tracks(batch.tracks).map(|()| 0),
                QueueAction::Enqueue => self.playback.enqueue_tracks(batch.tracks),
            };
            result
                .map(|added| {
                    if batch.skipped > 0 {
                        Some((
                            ActionNotice::Info(
                                t!("library.error.skipped_unavailable", count = batch.skipped)
                                    .into_owned(),
                            ),
                            false,
                        ))
                    } else if matches!(pending.action, QueueAction::Enqueue) && added > 0 {
                        Some((
                            ActionNotice::Success(
                                t!("library.enqueued_tracks", count = added).into_owned(),
                            ),
                            true,
                        ))
                    } else {
                        None
                    }
                })
                .map_err(|error| error.to_string())
        });
        match result {
            Ok(Some((notice, auto_clear))) => self.set_library_notice(notice, auto_clear, cx),
            Ok(None) => {
                self.library.action_notice = None;
                self.library.action_notice_timer = None;
            }
            Err(error) => self.library.action_error = Some(error),
        }
    }
}

pub(super) fn song_controls(
    library: &super::Library,
    song: &Song,
    index: usize,
    enabled: bool,
    removable_playlist: Option<(&str, bool)>,
    cx: &mut Context<Client>,
) -> Div {
    let play = song.clone();
    let enqueue = song.clone();
    let uri = song.track.uri.clone();
    let playlist_uri = song.track.uri.clone();
    let remove_uri = song.track.uri.clone();
    let likeable = !song.unavailable && is_valid_library_uri(&uri);
    let liked = likeable && library.is_track_liked(&uri);
    let like_busy = likeable && library.is_saved_busy(&uri);
    let like_label = if liked {
        t!("library.unlike_track")
    } else {
        t!("library.like_track")
    }
    .into_owned();
    let removable = removable_playlist.map(|(id, busy)| (id.to_owned(), busy));
    h_flex()
        .flex_shrink_0()
        .gap_1()
        .child(
            toggle_icon_button(
                ("library-like-song", index),
                liked,
                IconName::Heart,
                crate::assets::HEART_FILLED_PATH,
                IconName::HeartOff,
                like_label,
            )
            .disabled(!likeable || like_busy)
            .on_click(cx.listener(move |client, _, _, cx| {
                cx.stop_propagation();
                client.toggle_track_liked(uri.clone(), cx);
            })),
        )
        .child(
            icon_button(
                ("library-add-to-playlist", index),
                IconName::ListPlus,
                t!("library.add_to_playlist").into_owned(),
            )
            .disabled(!likeable)
            .on_click(cx.listener(move |client, event: &gpui::ClickEvent, _, cx| {
                cx.stop_propagation();
                client.open_playlist_picker(playlist_uri.clone(), event.position(), false, cx);
            })),
        )
        .child(
            icon_button(
                ("library-play-song", index),
                IconName::Play,
                t!("library.play_now").into_owned(),
            )
            .disabled(!enabled || song.unavailable)
            .on_click(cx.listener(move |client, _, _, cx| {
                cx.stop_propagation();
                client.library_song(&play, QueueAction::Play, cx);
            })),
        )
        .child(
            icon_button(
                ("library-enqueue-song", index),
                IconName::Plus,
                t!("library.enqueue").into_owned(),
            )
            .disabled(!enabled || song.unavailable)
            .on_click(cx.listener(move |client, _, _, cx| {
                cx.stop_propagation();
                client.library_song(&enqueue, QueueAction::Enqueue, cx);
            })),
        )
        .when_some(removable, |row, (playlist_id, busy)| {
            row.child(
                icon_button(
                    ("library-remove-from-playlist", index),
                    IconName::ListMinus,
                    t!("library.remove_from_playlist").into_owned(),
                )
                .disabled(!likeable || busy)
                .on_click(cx.listener(move |client, _, _, cx| {
                    cx.stop_propagation();
                    client.remove_track_from_playlist(playlist_id.clone(), remove_uri.clone(), cx);
                })),
            )
        })
}

pub(super) fn collection_controls(
    library: &super::Library,
    collection: &Collection,
    enabled: bool,
    compact: bool,
    cx: &mut Context<Client>,
) -> Div {
    let play = collection.clone();
    let enqueue = collection.clone();
    let save_album_id = (collection.kind == CollectionKind::Album
        && super::saved::album_uri(&collection.id).is_some())
    .then(|| collection.id.clone());
    h_flex()
        .gap_2()
        .items_center()
        .child(
            Button::new("library-play-collection")
                .accessibility_label(t!("library.play_all").into_owned())
                .when(!compact, |button| {
                    button.label(t!("library.play_all").into_owned())
                })
                .small()
                .text_sm()
                .map(crate::app::motion::feedback)
                .icon(IconName::Play)
                .disabled(!enabled || collection.id.is_empty())
                .target(Target::PlayAll, cx)
                .on_click(cx.listener(move |client, _, _, cx| {
                    client.library_collection(play.clone(), QueueAction::Play, cx)
                })),
        )
        .child(
            Button::new("library-enqueue-collection")
                .accessibility_label(t!("library.enqueue_all").into_owned())
                .when(!compact, |button| {
                    button.label(t!("library.enqueue_all").into_owned())
                })
                .small()
                .text_sm()
                .map(crate::app::motion::feedback)
                .icon(IconName::Plus)
                .disabled(!enabled || collection.id.is_empty())
                .target(Target::AppendAll, cx)
                .on_click(cx.listener(move |client, _, _, cx| {
                    client.library_collection(enqueue.clone(), QueueAction::Enqueue, cx)
                })),
        )
        .when_some(save_album_id, |row, album_id| {
            let saved = library.is_album_saved(&album_id);
            let busy = library.is_album_busy(&album_id);
            let label = if saved {
                t!("library.remove_album")
            } else {
                t!("library.save_album")
            }
            .into_owned();
            row.child(
                toggle_icon_button(
                    "library-save-album",
                    saved,
                    IconName::Bookmark,
                    crate::assets::BOOKMARK_FILLED_PATH,
                    IconName::BookmarkOff,
                    label,
                )
                .target(Target::ToggleAlbum, cx)
                .disabled(busy)
                .on_click(cx.listener(move |client, _, _, cx| {
                    client.toggle_album_saved(album_id.clone(), cx);
                })),
            )
        })
}

pub(super) fn liked_songs_controls(enabled: bool, compact: bool, cx: &mut Context<Client>) -> Div {
    h_flex()
        .gap_2()
        .child(
            Button::new("library-play-liked-songs")
                .accessibility_label(t!("library.play_all").into_owned())
                .when(!compact, |button| {
                    button.label(t!("library.play_all").into_owned())
                })
                .small()
                .text_sm()
                .map(crate::app::motion::feedback)
                .icon(IconName::Play)
                .disabled(!enabled)
                .target(Target::PlayAll, cx)
                .on_click(cx.listener(|client, _, _, cx| {
                    client.library_liked_songs(QueueAction::Play, cx)
                })),
        )
        .child(
            Button::new("library-enqueue-liked-songs")
                .accessibility_label(t!("library.enqueue_all").into_owned())
                .when(!compact, |button| {
                    button.label(t!("library.enqueue_all").into_owned())
                })
                .small()
                .text_sm()
                .map(crate::app::motion::feedback)
                .icon(IconName::Plus)
                .disabled(!enabled)
                .target(Target::AppendAll, cx)
                .on_click(cx.listener(|client, _, _, cx| {
                    client.library_liked_songs(QueueAction::Enqueue, cx)
                })),
        )
}
