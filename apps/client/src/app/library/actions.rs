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
    integration::catalog::{Collection, CollectionKind, CollectionTracks, Location, Song},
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
    EnqueueNext,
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
        if self.library.collection_action.take().is_none() {
            return;
        }
        self.library.connection.cancel_collection();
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

    pub(super) fn enqueue_selection(
        &mut self,
        tracks: Vec<rorotify_core::Track>,
        next: bool,
        cx: &mut Context<Self>,
    ) {
        self.library.action_notice = None;
        self.library.action_notice_timer = None;
        let result = if next {
            self.playback.enqueue_next(tracks)
        } else {
            self.playback.enqueue_tracks(tracks)
        };
        match result {
            Ok(count) => {
                self.cursor.cancel_song_selection();
                self.library.action_error = None;
                if !self.playback.gam_active() {
                    let message = if count == 1 {
                        t!("library.enqueued_track")
                    } else {
                        t!("library.enqueued_tracks", count = count)
                    };
                    self.set_library_notice(ActionNotice::Success(message.into_owned()), true, cx);
                }
            }
            Err(error) => self.library.action_error = Some(error.to_string()),
        }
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
        match action {
            QueueAction::Play if self.playback.play_now_available() => {
                self.library.action_notice = None;
                self.library.action_notice_timer = None;
                self.library.action_error = self
                    .playback
                    .play_track(song.track.clone())
                    .err()
                    .map(|error| error.to_string());
                cx.notify();
            }
            QueueAction::Enqueue | QueueAction::EnqueueNext if self.playback.queue_available() => {
                self.enqueue_selection(
                    vec![song.track.clone()],
                    matches!(action, QueueAction::EnqueueNext),
                    cx,
                );
            }
            _ => {}
        }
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
                QueueAction::EnqueueNext => self.playback.enqueue_next(batch.tracks),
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
                    } else if added > 0 && !self.playback.gam_active() {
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

pub(super) fn collection_controls(
    library: &super::Library,
    collection: &Collection,
    user_id: Option<&str>,
    enabled: bool,
    compact: bool,
    cx: &mut Context<Client>,
) -> Div {
    let play = collection.clone();
    let enqueue = collection.clone();
    let save_album_id = (collection.kind == CollectionKind::Album
        && super::saved::album_uri(&collection.id).is_some())
    .then(|| collection.id.clone());
    let follow_playlist_id = (collection.is_followable_by(user_id)
        && super::saved::playlist_uri(&collection.id).is_some())
    .then(|| collection.id.clone());
    let edit_playlist = collection.is_owned_by(user_id).then(|| collection.clone());
    h_flex()
        .gap_2()
        .items_center()
        .child(
            Button::new("library-play-collection")
                .small()
                .text_sm()
                .map(crate::app::motion::feedback)
                .icon_with_label(IconName::Play, t!("library.play_all").into_owned(), compact)
                .disabled(!enabled || collection.id.is_empty())
                .target(Target::PlayAll, cx)
                .on_click(cx.listener(move |client, _, _, cx| {
                    client.library_collection(play.clone(), QueueAction::Play, cx)
                })),
        )
        .child(
            Button::new("library-enqueue-collection")
                .small()
                .text_sm()
                .map(crate::app::motion::feedback)
                .icon_with_label(
                    IconName::Plus,
                    t!("library.enqueue_all").into_owned(),
                    compact,
                )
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
        .when_some(follow_playlist_id, |row, playlist_id| {
            let followed = library.is_playlist_followed(&playlist_id);
            let busy = library.is_playlist_busy(&playlist_id);
            let label = if followed {
                t!("library.unfollow_playlist")
            } else {
                t!("library.follow_playlist")
            }
            .into_owned();
            row.child(
                toggle_icon_button(
                    "library-follow-playlist",
                    followed,
                    IconName::Bookmark,
                    crate::assets::BOOKMARK_FILLED_PATH,
                    IconName::BookmarkOff,
                    label,
                )
                .target(Target::TogglePlaylist, cx)
                .disabled(busy)
                .on_click(cx.listener(move |client, _, _, cx| {
                    client.toggle_playlist_followed(playlist_id.clone(), cx);
                })),
            )
        })
        .when_some(edit_playlist, |row, playlist| {
            let delete_target = playlist.clone();
            row.child(
                icon_button(
                    "library-edit-playlist",
                    IconName::Pencil,
                    t!("library.edit_playlist").into_owned(),
                )
                .target(Target::EditPlaylist, cx)
                .on_click(cx.listener(move |client, _, window, cx| {
                    client.open_edit_playlist_dialog(&playlist, window, cx);
                })),
            )
            .child(
                icon_button(
                    "library-delete-playlist",
                    IconName::Trash,
                    t!("library.delete_playlist").into_owned(),
                )
                .target(Target::DeletePlaylist, cx)
                .on_click(cx.listener(move |client, _, _, cx| {
                    client.open_delete_playlist_dialog(&delete_target, cx);
                })),
            )
        })
}

pub(super) fn liked_songs_controls(enabled: bool, compact: bool, cx: &mut Context<Client>) -> Div {
    h_flex()
        .gap_2()
        .child(
            Button::new("library-play-liked-songs")
                .small()
                .text_sm()
                .map(crate::app::motion::feedback)
                .icon_with_label(IconName::Play, t!("library.play_all").into_owned(), compact)
                .disabled(!enabled)
                .target(Target::PlayAll, cx)
                .on_click(cx.listener(|client, _, _, cx| {
                    client.library_liked_songs(QueueAction::Play, cx)
                })),
        )
        .child(
            Button::new("library-enqueue-liked-songs")
                .small()
                .text_sm()
                .map(crate::app::motion::feedback)
                .icon_with_label(
                    IconName::Plus,
                    t!("library.enqueue_all").into_owned(),
                    compact,
                )
                .disabled(!enabled)
                .target(Target::AppendAll, cx)
                .on_click(cx.listener(|client, _, _, cx| {
                    client.library_liked_songs(QueueAction::Enqueue, cx)
                })),
        )
}
