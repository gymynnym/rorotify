use super::Playback;
use crate::{
    app::{
        Client,
        cursor::{Section, Target, page_rows},
    },
    config::keybindings::Command as Key,
    integration::{
        catalog::{Collection, CollectionKind},
        playback::PlaybackCommand,
    },
};
use gpui::{Context, Window};
use rorotify_gam::state::Action;

impl Playback {
    pub(super) fn playing_artist_uri(&self) -> Option<&str> {
        self.state
            .track
            .as_ref()
            .filter(|track| {
                !track.artist.is_empty()
                    && crate::integration::catalog::is_valid_library_uri(&track.uri)
                    && track.uri.starts_with("spotify:track:")
            })
            .map(|track| track.uri.as_str())
    }

    pub(super) fn playing_album(&self) -> Option<(String, Collection)> {
        let track = self
            .state
            .track
            .as_ref()
            .filter(|t| !t.album.is_empty() && t.uri.starts_with("spotify:track:"))?;
        let queued = self
            .queue
            .current()
            .filter(|entry| entry.track.uri == track.uri);
        let id = track
            .album_id
            .clone()
            .or_else(|| queued.and_then(|entry| entry.track.album_id.clone()));
        Some((
            track.uri.clone(),
            Collection {
                id: id.unwrap_or_default(),
                kind: CollectionKind::Album,
                title: track.album.clone(),
                artists: Default::default(),
                release_year: None,
                subtitle: track.artist.clone(),
                description: None,
                public: None,
                artwork_url: track.artwork_url.clone(),
                total: None,
                owner_id: None,
                collaborative: false,
                snapshot_id: None,
            },
        ))
    }

    pub(in crate::app) fn device_enabled(&self) -> bool {
        !self.gam_active()
    }

    pub(super) fn queue_page(&self) -> usize {
        page_rows(&self.queue_scroll, self.queue.visible_ids().len())
    }

    pub(in crate::app) fn append_targets(
        &self,
        section: Section,
        seek: bool,
        targets: &mut Vec<Target>,
    ) {
        match section {
            Section::Playback => {
                if self.playing_artist_uri().is_some() {
                    targets.push(Target::Artist);
                }
                if self.playing_album().is_some() {
                    targets.push(Target::Album);
                }
                if seek
                    && self.can_control()
                    && self.duration() > 0
                    && self.permits(&Action::Seek { position_ms: 0 })
                {
                    targets.push(Target::Seek);
                }
            }
            Section::Status if self.device_enabled() => targets.push(Target::Devices),
            _ => {}
        }
    }
}

impl Client {
    pub(in crate::app) fn player_key(
        &mut self,
        command: Key,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = match command {
            Key::Toggle | Key::TogglePlayback => Target::Play,
            Key::Next => Target::Next,
            Key::Previous => Target::Previous,
            Key::Mute => Target::Volume,
            Key::Shuffle => Target::Shuffle,
            Key::Repeat => Target::Repeat,
            Key::VolumeUp | Key::VolumeDown => {
                if let Some(volume) = self.playback.volume() {
                    let volume = if command == Key::VolumeUp {
                        volume.saturating_add(5).min(100)
                    } else {
                        volume.saturating_sub(5)
                    };
                    self.playback.send(PlaybackCommand::Volume(volume));
                    self.notify_playback(cx);
                }
                return;
            }
            Key::SeekForward | Key::SeekBack => {
                let position = self.playback.state.position();
                let position_ms = if command == Key::SeekForward {
                    position.saturating_add(5000)
                } else {
                    position.saturating_sub(5000)
                }
                .min(self.playback.duration().saturating_sub(1));
                if self.playback.can_control()
                    && self.playback.duration() > 0
                    && self.playback.permits(&Action::Seek { position_ms })
                {
                    self.playback.send(PlaybackCommand::Seek(position_ms));
                    self.notify_playback(cx);
                }
                return;
            }
            _ => return,
        };
        self.cursor.invoke(target, window, cx);
    }

    pub(in crate::app) fn activate_artist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(uri) = self.playback.playing_artist_uri() {
            self.lookup_library(
                crate::integration::catalog::Lookup::TrackArtist(uri.to_owned()),
                window,
                cx,
            );
        }
    }

    pub(in crate::app) fn activate_album(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((uri, album)) = self.playback.playing_album() {
            self.open_playing_album(album, uri, window, cx);
        }
    }
}
