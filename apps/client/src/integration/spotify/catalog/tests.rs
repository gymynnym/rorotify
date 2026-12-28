use super::*;
use serde_json::json;

fn album() -> Collection {
    Collection {
        id: "A".repeat(22),
        kind: CollectionKind::Album,
        title: "Parent album".into(),
        artists: Default::default(),
        release_year: None,
        subtitle: "Artist".into(),
        description: None,
        public: None,
        artwork_url: Some("https://i.scdn.co/image/test".into()),
        total: Some(2),
        owner_id: None,
        collaborative: false,
        snapshot_id: None,
    }
}

fn track() -> Value {
    json!({"uri": format!("spotify:track:{}", "B".repeat(22)), "name":"A song", "artists":[{"name":"Artist"}], "duration_ms":123000, "disc_number":2, "track_number":1})
}

#[test]
fn album_tracks_inherit_parent_metadata_and_preserve_disc_numbers() {
    let parent = album();
    let value = json!({"items":[track()], "offset":0,"limit":50,"total":1,"next":null});
    let page = parse_page(&value, &Location::Detail(parent.clone())).unwrap();
    let Item::Song(song) = &page.items[0] else {
        panic!()
    };
    assert_eq!(song.track.album, parent.title);
    assert_eq!(song.track.album_id, Some(parent.id));
    assert_eq!(song.track.artwork_url, parent.artwork_url);
    assert!(page.multi_disc);
    assert_eq!(song.disc, 2);
    assert_eq!(song.number, 1);
    assert!(!song.unavailable);
}

#[test]
fn playlist_items_preserve_duplicates_unavailable_rows_and_server_pagination() {
    let mut parent = album();
    parent.kind = CollectionKind::Playlist;
    let value = json!({"items":[{"item":track()},{"track":track()},{"item":null},{"item":{"name":"Local song", "is_local":true}}],"offset":50,"limit":50,"total":110,"next":"https://api.spotify.com/v1/playlists/example/items?offset=100"});
    let page = parse_page(&value, &Location::Detail(parent)).unwrap();
    assert!(!page.multi_disc);
    assert_eq!(page.items.len(), 4);
    assert_eq!(page.offset, 50);
    assert_eq!(page.next, Some(100));
    let songs: Vec<_> = page
        .items
        .iter()
        .map(|item| match item {
            Item::Song(s) => s,
            _ => panic!(),
        })
        .collect();
    assert_eq!(songs[0].track.uri, songs[1].track.uri);
    assert_eq!(songs[0].number, 51);
    assert!(songs[2].unavailable);
    assert!(songs[3].unavailable);
    assert_eq!(songs[3].track.title, "Local song");
}

#[test]
fn search_encodes_query_without_injecting_additional_parameters() {
    let query = "\u{d55c}\u{ae00} \u{1f3b5} & type=playlist + # /";
    let location = Location::Search {
        query: query.into(),
        kind: SearchKind::Tracks,
    };
    let path = path(&location, 10).unwrap();
    let url = Url::parse(&format!("https://api.spotify.com/v1/{path}")).unwrap();
    let pairs: std::collections::HashMap<_, _> = url.query_pairs().collect();
    assert_eq!(pairs.len(), 4);
    assert_eq!(pairs["q"], query);
    assert_eq!(pairs["type"], "track");
    assert_eq!(pairs["limit"], "10");
    assert_eq!(pairs["offset"], "10");
    assert!(url.fragment().is_none());
}

#[test]
fn search_pagination_stops_at_the_api_limit() {
    let location = Location::Search {
        query: "music".into(),
        kind: SearchKind::Albums,
    };
    let value = json!({"albums":{"items":[],"offset":990,"limit":10,"total":4000,"next":"https://api.spotify.com/v1/search?offset=1000"}});
    let page = parse_page(&value, &location).unwrap();
    assert_eq!(page.next, None);
    assert_eq!(page.offset, 990);
    assert!(path(&location, 1000).is_err());
}

#[test]
fn empty_pages_are_distinct_from_malformed_responses() {
    for value in [
        json!({"items":[],"offset":0,"limit":30,"total":0,"next":null}),
        json!({"items":[],"offset":0,"limit":0,"total":0,"next":null}),
    ] {
        for location in [Location::Albums, Location::Playlists, Location::LikedSongs] {
            let page = parse_page(&value, &location).unwrap();
            assert!(page.items.is_empty());
            assert_eq!(page.next, None);
        }
    }
    assert!(parse_page(&json!({}), &Location::Albums).is_err());
    assert!(
        parse_page(
            &json!({"items":[],"offset":0,"limit":0,"next":"https://api.spotify.com/v1/me/albums?offset=30"}),
            &Location::Albums
        )
        .is_err()
    );
    assert!(
        parse_page(
            &json!({"items":[{"album":{"id":"example","name":"Album"}}],"offset":0,"limit":0,"total":1,"next":null}),
            &Location::Albums
        )
        .is_err()
    );
    assert!(
        path(
            &Location::Search {
                query: " ".into(),
                kind: SearchKind::Tracks
            },
            0
        )
        .is_err()
    );
    let mut parent = album();
    parent.id = "../../me/player".into();
    assert!(path(&Location::Detail(parent), 0).is_err());
}

#[test]
fn playlist_summaries_accept_current_and_legacy_totals() {
    for key in ["items", "tracks"] {
        let value = json!({"items":[{"id":"example","name":"Playlist",key:{"total":4},"owner":{"display_name":"Owner"},"images":null}],"offset":0,"limit":30,"total":1,"next":null});
        let page = parse_page(&value, &Location::Playlists).unwrap();
        let Item::Collection(c) = &page.items[0] else {
            panic!()
        };
        assert_eq!(c.total, Some(4));
        assert_eq!(c.subtitle, "Owner");
        assert!(c.artwork_url.is_none());
    }
}

#[test]
#[ignore = "Requires local Spotify credentials and network access"]
fn live_library_details_and_search_are_readable() {
    let mut api =
        Spotify::new(crate::integration::credentials::Credentials::load().unwrap()).unwrap();
    for location in [Location::Albums, Location::Playlists, Location::LikedSongs] {
        let page = api.catalog(&location, 0).unwrap();
        if location == Location::LikedSongs {
            assert!(page.items.iter().all(|item| matches!(item, Item::Song(_))));
            if !page.items.is_empty() {
                let batch = api.collection(&location, || false).unwrap();
                assert_eq!(batch.tracks.len() + batch.skipped, page.total);
            }
        } else if let Some(Item::Collection(collection)) = page.items.first() {
            let detail_location = Location::Detail(collection.clone());
            let detail = api.catalog(&detail_location, 0).unwrap();
            assert!(
                detail
                    .items
                    .iter()
                    .all(|item| matches!(item, Item::Song(_)))
            );
            let batch = api.collection(&detail_location, || false).unwrap();
            assert_eq!(batch.tracks.len() + batch.skipped, detail.total);
        }
        if let Some(offset) = page.next {
            api.catalog(&location, offset).unwrap();
        }
    }
    for kind in [SearchKind::Albums, SearchKind::Tracks] {
        let location = Location::Search {
            query: "hello".into(),
            kind,
        };
        let page = api.catalog(&location, 0).unwrap();
        assert!(!page.items.is_empty());
        if let Some(offset) = page.next {
            api.catalog(&location, offset).unwrap();
        }
        if let Some(url) = page.items.first().and_then(|item| item.artwork_url()) {
            crate::integration::artwork::check_download(url).unwrap();
        }
    }
}

#[test]
fn saved_album_uses_full_resolution_artwork() {
    let album = json!({"id":"example", "name":"Album", "images":[
        {"url":"large-cover","width":640}, {"url":"medium-cover","width":300}, {"url":"small-cover","width":64}
    ]});
    let value = json!({"items":[{"album":album}], "offset":0,"limit":30,"total":1,"next":null});
    let page = parse_page(&value, &Location::Albums).unwrap();
    assert_eq!(page.items[0].artwork_url(), Some("large-cover"));
}

#[test]
fn explore_interleaves_collections_and_tracks_and_skips_null_playlists() {
    let location = Location::Search {
        kind: SearchKind::All,
        query: "hello".into(),
    };
    assert!(
        path(&location, 0)
            .unwrap()
            .contains("type=album%2Cplaylist%2Ctrack%2Cartist")
    );
    let value = json!({
        "artists":{"items":[{"id":"A".repeat(22),"name":"artist"}],"offset":0,"limit":10},
        "albums":{"items":[{"name":"album"}],"offset":0,"limit":10},
        "playlists":{"items":[null,{"name":"playlist"}],"offset":0,"limit":10},
        "tracks":{"items":[{"uri":"spotify:track:example","name":"song","album":{"id":"album-id"}}],"offset":0,"limit":10}
    });
    let page = parse_page(&value, &location).unwrap();
    assert_eq!(
        page.items.iter().map(Item::title).collect::<Vec<_>>(),
        ["album", "playlist", "song", "artist"]
    );
    assert!(
        matches!(&page.items[2],Item::Song(song) if song.track.album_id.as_deref()==Some("album-id"))
    );
}

#[test]
fn liked_songs_parse_saved_tracks_and_pagination() {
    assert_eq!(
        path(&Location::LikedSongs, 50).unwrap(),
        "me/tracks?limit=50&offset=50"
    );
    let value = json!({
        "items": [
            {
                "added_at": "2026-01-01T00:00:00Z",
                "track": {
                    "uri": format!("spotify:track:{}", "C".repeat(22)),
                    "name": "Liked Song",
                    "artists": [{"name": "Artist"}],
                    "album": {
                        "id": "D".repeat(22),
                        "name": "Album",
                        "images": [{"url": "https://i.scdn.co/image/liked", "width": 640}]
                    },
                    "duration_ms": 180000,
                    "disc_number": 1,
                    "track_number": 3
                }
            },
            {
                "added_at": "2026-01-02T00:00:00Z",
                "track": {
                    "name": "Local File",
                    "is_local": true
                }
            }
        ],
        "offset": 0,
        "limit": 50,
        "total": 2,
        "next": null
    });
    let page = parse_page(&value, &Location::LikedSongs).unwrap();
    assert_eq!(page.total, 2);
    assert_eq!(page.next, None);
    let Item::Song(first) = &page.items[0] else {
        panic!("expected song item");
    };
    assert_eq!(first.track.title, "Liked Song");
    assert_eq!(first.track.album, "Album");
    assert_eq!(
        first.track.artwork_url.as_deref(),
        Some("https://i.scdn.co/image/liked")
    );
    assert_eq!(first.number, 1);
    assert!(!first.unavailable);
    let Item::Song(second) = &page.items[1] else {
        panic!("expected song item");
    };
    assert!(second.unavailable);
}

#[test]
fn parse_playlist_decodes_description_and_preserves_visibility() {
    let value = json!({
        "id": "P".repeat(22),
        "name": "Late Night",
        "description": "Rock &amp; Roll &#x27;26 &lt;live&gt;",
        "public": false,
        "collaborative": false,
        "snapshot_id": "snap-1",
        "owner": { "id": "user-1", "display_name": "Alice" },
        "images": [],
        "items": { "total": 0 }
    });
    let playlist = parse_playlist(&value).unwrap();
    assert_eq!(playlist.id, "P".repeat(22));
    assert_eq!(playlist.title, "Late Night");
    assert_eq!(
        playlist.description.as_deref(),
        Some("Rock & Roll '26 <live>")
    );
    assert_eq!(playlist.public, Some(false));
    assert_eq!(playlist.owner_id.as_deref(), Some("user-1"));
    assert_eq!(playlist.subtitle, "Alice");

    assert!(parse_playlist(&json!({ "name": "Missing ID" })).is_err());
}

fn artist_location(section: ArtistSection) -> Location {
    Location::Artist {
        artist: Artist {
            id: "A".repeat(22),
            name: "Artist & Guests".into(),
            artwork_url: None,
        },
        section,
    }
}

#[test]
fn artist_search_opens_discography_and_skips_unusable_profiles() {
    let location = Location::Search {
        kind: SearchKind::Artists,
        query: "Artist".into(),
    };
    assert_eq!(
        path(&location, 10).unwrap(),
        "search?limit=10&offset=10&q=Artist&type=artist"
    );
    let long = "VeryLongName".repeat(25);
    let page = parse_page(&json!({"artists": {
        "items":[null, {"id":"../invalid","name":"Artist"}, {"id":"A".repeat(22),"name":"  "},
            {"id":"A".repeat(22),"name":"Artist & Guests","images":null},
            {"id":"B".repeat(22),"name":long,"images":[{"url":"small","width":64},{"url":"large","width":640}]}],
        "offset":10,"limit":10,"total":24,"next":"next"
    }}), &location).unwrap();
    assert_eq!(page.items.len(), 2);
    assert_eq!(
        page.items[0].destination(),
        Some(artist_location(ArtistSection::Discography))
    );
    assert_eq!(page.items[1].title(), long);
    assert_eq!(page.items[1].artwork_url(), Some("large"));
    assert_eq!(page.next, Some(20));
}

#[test]
fn artist_release_groups_preserve_album_navigation_and_pagination() {
    for (section, groups) in [
        (ArtistSection::Discography, "album%2Csingle%2Ccompilation"),
        (ArtistSection::Albums, "album"),
        (ArtistSection::Singles, "single"),
        (ArtistSection::AppearsOn, "appears_on"),
    ] {
        let location = artist_location(section);
        assert!(!location.is_tracks());
        assert_eq!(
            path(&location, 30).unwrap(),
            format!(
                "artists/{}/albums?limit=10&offset=30&include_groups={groups}",
                "A".repeat(22)
            )
        );
        let page = parse_page(&json!({"items":[
            {"id":"B".repeat(22),"name":"First","release_date":"2001-09","artists":[{"name":"Guest"}]},
            {"id":"C".repeat(22),"name":"Second"},
            null
        ],"offset":30,"limit":30,"total":65,"next":"next"}),&location).unwrap();
        assert_eq!(page.items.len(), 2);
        assert_eq!(page.next, Some(60));
        let Some(Location::Detail(first)) = page.items[0].destination() else {
            panic!()
        };
        assert_eq!(first.kind, CollectionKind::Album);
        assert_eq!(first.release_year, Some(2001));
        assert_eq!(first.subtitle, "Guest");
        assert_eq!(
            path(&Location::Detail(first), 0).unwrap(),
            format!("albums/{}/tracks?limit=50&offset=0", "B".repeat(22))
        );
    }
    let invalid = Artist {
        id: "../me".into(),
        name: "Name".into(),
        artwork_url: None,
    };
    assert!(path(&invalid.location(), 0).is_err());
}

#[test]
fn artist_tracks_require_a_matching_credit_even_for_identical_names() {
    let location = artist_location(ArtistSection::Tracks);
    assert!(location.is_tracks());
    let url = Url::parse(&format!(
        "https://api.spotify.com/v1/{}",
        path(&location, 0).unwrap()
    ))
    .unwrap();
    let params: std::collections::HashMap<_, _> = url.query_pairs().collect();
    assert_eq!(params["q"], "artist:\"Artist & Guests\"");
    assert_eq!(params["type"], "track");
    let mut guest = track();
    guest["artists"] = json!([{"id":"B".repeat(22),"name":"Another"},{"id":"A".repeat(22),"name":"Artist & Guests"}]);
    let mut other = track();
    other["artists"] = json!([{"id":"X".repeat(22),"name":"Artist & Guests"}]);
    let page = parse_page(
        &json!({"tracks":{"items":[other,guest],"offset":0,"limit":10,"total":12,"next":"next"}}),
        &location,
    )
    .unwrap();
    assert_eq!(page.next, Some(10));
    assert_eq!(page.items.len(), 1);
    let Item::Song(song) = &page.items[0] else {
        panic!()
    };
    assert_eq!(song.artists.len(), 2);
    assert_eq!(song.artists[1].id, "A".repeat(22));
    assert!(!song.unavailable);
}

#[test]
#[ignore = "Requires Spotify credentials and network access"]
fn live_artist_search_profile_releases_and_tracks() {
    let mut api =
        Spotify::new(crate::integration::credentials::Credentials::load().unwrap()).unwrap();
    let page = api
        .catalog(
            &Location::Search {
                query: "Miles Davis".into(),
                kind: SearchKind::All,
            },
            0,
        )
        .unwrap();
    let profile = page
        .items
        .into_iter()
        .find_map(|item| match item {
            Item::Artist(a) => Some(a),
            _ => None,
        })
        .unwrap();
    let artist = api.artist_profile(&profile.id).unwrap();
    for section in [
        ArtistSection::Discography,
        ArtistSection::Albums,
        ArtistSection::Singles,
        ArtistSection::AppearsOn,
        ArtistSection::Tracks,
    ] {
        let page = api
            .catalog(
                &Location::Artist {
                    artist: artist.clone(),
                    section,
                },
                0,
            )
            .unwrap_or_else(|error| panic!("{section:?} failed: {error}"));
        if matches!(section, ArtistSection::Discography | ArtistSection::Tracks) {
            assert!(!page.items.is_empty(), "missing {section:?}");
        }
    }
}
