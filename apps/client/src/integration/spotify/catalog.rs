use anyhow::{Context, Result, ensure};
use reqwest::{Method, Url};
use rust_i18n::t;
use serde_json::Value;

mod collection;

use super::Spotify;
use crate::integration::catalog::{
    Artist, ArtistSection, Collection, CollectionKind, Item, Location, Page, SearchKind, Song,
};
use rorotify_core::Track;

impl Spotify {
    fn track_details(&mut self, uri: &str) -> Result<Value> {
        let id = uri
            .strip_prefix("spotify:track:")
            .with_context(|| t!("integration.catalog.invalid_track_uri"))?;
        ensure!(
            valid_id(id),
            "{}",
            t!("integration.catalog.malformed_track_uri")
        );
        Ok(self
            .request(Method::GET, &format!("tracks/{id}"), None)?
            .json()?)
    }

    pub(crate) fn artist_profile(&mut self, id: &str) -> Result<Artist> {
        ensure!(valid_id(id), "{}", t!("integration.catalog.invalid_artist"));
        let value: Value = self
            .request(Method::GET, &format!("artists/{id}"), None)?
            .json()?;
        artist(&value)
            .filter(|profile| profile.id == id)
            .with_context(|| t!("integration.catalog.invalid_artist"))
    }

    pub(crate) fn track_artist(&mut self, uri: &str) -> Result<Artist> {
        let track = self.track_details(uri)?;
        let primary = artist(&track["artists"][0])
            .with_context(|| t!("integration.catalog.invalid_artist"))?;
        self.artist_profile(&primary.id)
    }

    pub(crate) fn track_album(&mut self, uri: &str) -> Result<Collection> {
        let value = self.track_details(uri)?;
        let album = collection(&value["album"], CollectionKind::Album);
        ensure!(
            !album.id.is_empty(),
            "{}",
            t!("integration.catalog.missing_album")
        );
        Ok(album)
    }

    pub fn catalog(&mut self, location: &Location, offset: usize) -> Result<Page> {
        let path = path(location, offset)?;
        let response = self.request(Method::GET, &path, None)?;
        let value: Value = response
            .json()
            .with_context(|| t!("integration.catalog.parse_failed"))?;
        parse_page(&value, location)
    }
}

fn valid_id(id: &str) -> bool {
    id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn artist(value: &Value) -> Option<Artist> {
    let id = value["id"].as_str().filter(|id| valid_id(id))?;
    let name = value["name"].as_str()?.trim();
    (!name.is_empty()).then(|| Artist {
        id: id.to_owned(),
        name: name.to_owned(),
        artwork_url: image(&value["images"]),
    })
}

fn path(location: &Location, offset: usize) -> Result<String> {
    let (endpoint, limit) = match location {
        Location::Filter { .. } => anyhow::bail!("{}", t!("integration.catalog.filter_local_only")),
        Location::Albums => ("me/albums".to_owned(), 30),
        Location::Playlists => ("me/playlists".to_owned(), 30),
        Location::LikedSongs => ("me/tracks".to_owned(), 50),
        Location::Artist { artist, section } => {
            ensure!(
                valid_id(&artist.id),
                "{}",
                t!("integration.catalog.invalid_artist")
            );
            if *section == ArtistSection::Tracks {
                return path(
                    &Location::Search {
                        query: format!("artist:\"{}\"", artist.name.replace('"', " ")),
                        kind: SearchKind::Tracks,
                    },
                    offset,
                );
            }
            (format!("artists/{}/albums", artist.id), 10)
        }
        Location::Detail(collection) => {
            ensure!(
                valid_id(&collection.id),
                "{}",
                t!("integration.catalog.invalid_collection_uri")
            );
            match collection.kind {
                CollectionKind::Album => (format!("albums/{}/tracks", collection.id), 50),
                CollectionKind::Playlist => (format!("playlists/{}/items", collection.id), 50),
            }
        }
        Location::Search { query, .. } => {
            ensure!(
                !query.trim().is_empty(),
                "{}",
                t!("integration.catalog.query_empty")
            );
            ensure!(
                query.chars().count() <= 250,
                "{}",
                t!("integration.catalog.query_too_long")
            );
            ensure!(
                offset <= 990,
                "{}",
                t!("integration.catalog.last_search_page")
            );
            ("search".to_owned(), 10)
        }
    };
    let mut url = Url::parse(&format!("https://api.spotify.com/v1/{endpoint}"))?;
    url.query_pairs_mut()
        .append_pair("limit", &limit.to_string())
        .append_pair("offset", &offset.to_string());
    if let Location::Artist { section, .. } = location {
        let groups = match section {
            ArtistSection::Discography => "album,single,compilation",
            ArtistSection::Albums => "album",
            ArtistSection::Singles => "single",
            ArtistSection::AppearsOn => "appears_on",
            ArtistSection::Tracks => unreachable!(),
        };
        url.query_pairs_mut().append_pair("include_groups", groups);
    }
    if let Location::Search { query, kind } = location {
        url.query_pairs_mut()
            .append_pair("q", query.trim())
            .append_pair(
                "type",
                match kind {
                    SearchKind::All => "album,playlist,track,artist",
                    SearchKind::Artists => "artist",
                    SearchKind::Playlists => "playlist",
                    SearchKind::Albums => "album",
                    SearchKind::Tracks => "track",
                },
            );
    }
    Ok(format!("{endpoint}?{}", url.query().unwrap_or_default()))
}

fn parse_page(value: &Value, location: &Location) -> Result<Page> {
    if let Location::Search {
        kind: SearchKind::All,
        query,
    } = location
    {
        let mut groups = [
            SearchKind::Albums,
            SearchKind::Playlists,
            SearchKind::Tracks,
            SearchKind::Artists,
        ]
        .into_iter()
        .map(|kind| {
            let group = parse_page(
                value,
                &Location::Search {
                    kind,
                    query: query.clone(),
                },
            )?;
            Ok(group.items.into_iter())
        })
        .collect::<Result<Vec<_>>>()?;
        let mut items = Vec::new();
        while groups.iter().any(|group| group.len() > 0) {
            items.extend(groups.iter_mut().filter_map(Iterator::next));
        }
        return Ok(Page {
            total: items.len(),
            items,
            ..Default::default()
        });
    }
    if let Location::Artist {
        artist,
        section: ArtistSection::Tracks,
    } = location
    {
        let mut page = parse_page(
            value,
            &Location::Search {
                query: String::new(),
                kind: SearchKind::Tracks,
            },
        )?;
        page.items.retain(|item| matches!(item, Item::Song(song) if song.artists.iter().any(|credit| credit.id == artist.id)));
        return Ok(page);
    }
    let value = match location {
        Location::Search {
            kind: SearchKind::Artists,
            ..
        } => &value["artists"],
        Location::Search {
            kind: SearchKind::Playlists,
            ..
        } => &value["playlists"],
        Location::Search {
            kind: SearchKind::Albums,
            ..
        } => &value["albums"],
        Location::Search {
            kind: SearchKind::Tracks,
            ..
        } => &value["tracks"],
        _ => value,
    };
    let items = value["items"]
        .as_array()
        .with_context(|| t!("integration.catalog.invalid_list_format"))?;
    let offset = value["offset"]
        .as_u64()
        .with_context(|| t!("integration.catalog.missing_page_info"))? as usize;
    let limit = value["limit"]
        .as_u64()
        .with_context(|| t!("integration.catalog.invalid_page_size"))? as usize;
    let has_next = value["next"].is_string();
    ensure!(
        limit > 0 || (items.is_empty() && !has_next),
        "{}",
        t!("integration.catalog.invalid_page_size")
    );
    let total = value["total"].as_u64().unwrap_or(0) as usize;
    let next = offset.saturating_add(limit);
    Ok(Page {
        multi_disc: location.is_album()
            && items
                .iter()
                .any(|item| item["disc_number"].as_u64().is_some_and(|disc| disc > 1)),
        items: items
            .iter()
            .enumerate()
            .filter(|(_, value)| !location.is_search() || !value.is_null())
            .filter_map(|(index, value)| parse_item(value, location, offset + index + 1))
            .collect(),
        offset,
        total,
        next: (has_next && next > offset && (!location.is_search() || next <= 990)).then_some(next),
    })
}

fn parse_item(value: &Value, location: &Location, number: usize) -> Option<Item> {
    Some(match location {
        Location::Search {
            kind: SearchKind::Artists,
            ..
        } => Item::Artist(artist(value)?),
        Location::Artist { .. } => {
            let album = collection(value, CollectionKind::Album);
            if !valid_id(&album.id) {
                return None;
            }
            Item::Collection(album)
        }
        Location::Filter { .. }
        | Location::Search {
            kind: SearchKind::All,
            ..
        } => unreachable!("only concrete pages have items"),
        Location::Search {
            kind: SearchKind::Playlists,
            ..
        } => Item::Collection(collection(value, CollectionKind::Playlist)),
        Location::Albums => Item::Collection(collection(&value["album"], CollectionKind::Album)),
        Location::Playlists => Item::Collection(collection(value, CollectionKind::Playlist)),
        Location::LikedSongs => Item::Song(song(&value["track"], None, number)),
        Location::Search {
            kind: SearchKind::Albums,
            ..
        } => Item::Collection(collection(value, CollectionKind::Album)),
        Location::Search {
            kind: SearchKind::Tracks,
            ..
        } => Item::Song(song(value, None, number)),
        Location::Detail(parent) => {
            let value = match parent.kind {
                CollectionKind::Album => value,
                CollectionKind::Playlist => value
                    .get("item")
                    .or_else(|| value.get("track"))
                    .unwrap_or(&Value::Null),
            };
            Item::Song(song(value, Some(parent), number))
        }
    })
}

pub(super) fn parse_playlist(value: &Value) -> Result<Collection> {
    let playlist = collection(value, CollectionKind::Playlist);
    ensure!(
        !playlist.id.is_empty(),
        "{}",
        t!("integration.catalog.parse_failed")
    );
    Ok(playlist)
}

fn collection(value: &Value, kind: CollectionKind) -> Collection {
    Collection {
        id: value["id"].as_str().unwrap_or_default().to_owned(),
        kind,
        artists: artist_credits(value),
        release_year: value["release_date"]
            .as_str()
            .and_then(|date| date.get(..4))
            .and_then(|year| year.parse().ok()),
        title: value["name"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| t!("integration.catalog.unnamed").into_owned()),
        subtitle: match kind {
            CollectionKind::Album => artists(value),
            CollectionKind::Playlist => value["owner"]["display_name"]
                .as_str()
                .unwrap_or("Spotify")
                .to_owned(),
        },
        description: match kind {
            CollectionKind::Playlist => value["description"]
                .as_str()
                .map(decode_playlist_description)
                .filter(|text| !text.is_empty()),
            CollectionKind::Album => None,
        },
        public: match kind {
            CollectionKind::Playlist => value["public"].as_bool(),
            CollectionKind::Album => None,
        },
        artwork_url: image(&value["images"]),
        total: match kind {
            CollectionKind::Album => value["total_tracks"].as_u64(),
            CollectionKind::Playlist => value["items"]["total"]
                .as_u64()
                .or_else(|| value["tracks"]["total"].as_u64()),
        }
        .map(|n| n as usize),
        owner_id: match kind {
            CollectionKind::Playlist => value["owner"]["id"]
                .as_str()
                .filter(|id| !id.is_empty())
                .map(str::to_owned),
            CollectionKind::Album => None,
        },
        collaborative: kind == CollectionKind::Playlist && value["collaborative"] == true,
        snapshot_id: match kind {
            CollectionKind::Playlist => value["snapshot_id"]
                .as_str()
                .filter(|id| !id.is_empty())
                .map(str::to_owned),
            CollectionKind::Album => None,
        },
    }
}

fn song(value: &Value, parent: Option<&Collection>, number: usize) -> Song {
    let mut track = super::track::parse_track(value).unwrap_or_else(|| Track {
        title: value["name"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| t!("integration.catalog.unavailable_track").into_owned()),
        ..Default::default()
    });
    if let Some(album) = parent.filter(|c| c.kind == CollectionKind::Album) {
        track.album = album.title.clone();
        track.album_id = Some(album.id.clone());
        track.artwork_url = album.artwork_url.clone();
    }
    Song {
        artists: artist_credits(value),
        unavailable: value.is_null()
            || value["is_local"] == true
            || value["is_playable"] == false
            || value["restrictions"].is_object()
            || !track.uri.starts_with("spotify:track:"),
        track,
        number: if parent.is_some_and(|c| c.kind == CollectionKind::Album) {
            value["track_number"].as_u64().unwrap_or(number as u64) as usize
        } else {
            number
        },
        disc: value["disc_number"].as_u64().unwrap_or(1).max(1) as usize,
    }
}

fn artist_credits(value: &Value) -> std::sync::Arc<[Artist]> {
    value["artists"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(artist)
        .collect()
}

fn artists(value: &Value) -> String {
    value["artists"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v["name"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

fn image(value: &Value) -> Option<String> {
    super::track::album_artwork_url(value.as_array()?)
}

fn decode_playlist_description(raw: &str) -> String {
    raw.trim()
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&#x2F;", "/")
}

#[cfg(test)]
mod tests;
