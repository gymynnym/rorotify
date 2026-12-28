use rorotify_core::Track;
use rust_i18n::t;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionKind {
    Album,
    Playlist,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Collection {
    pub id: String,
    pub kind: CollectionKind,
    pub title: String,
    pub subtitle: String,
    pub artists: Arc<[Artist]>,
    pub release_year: Option<u16>,
    pub description: Option<String>,
    pub public: Option<bool>,
    pub artwork_url: Option<String>,
    pub total: Option<usize>,
    pub owner_id: Option<String>,
    pub collaborative: bool,
    pub snapshot_id: Option<String>,
}

impl Collection {
    pub fn is_owned_by(&self, user_id: Option<&str>) -> bool {
        self.kind == CollectionKind::Playlist
            && !self.id.is_empty()
            && user_id.is_some_and(|id| !id.is_empty() && self.owner_id.as_deref() == Some(id))
    }

    pub fn is_followable_by(&self, user_id: Option<&str>) -> bool {
        self.kind == CollectionKind::Playlist
            && !self.id.is_empty()
            && user_id.is_some_and(|id| {
                !id.is_empty() && self.owner_id.as_deref().is_some_and(|owner| owner != id)
            })
    }

    pub fn is_editable_by(&self, user_id: Option<&str>) -> bool {
        self.kind == CollectionKind::Playlist
            && !self.id.is_empty()
            && (self.collaborative || self.is_owned_by(user_id))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ArtistSection {
    #[default]
    Discography,
    Albums,
    Singles,
    AppearsOn,
    Tracks,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub artwork_url: Option<String>,
}

impl Artist {
    pub fn location(self) -> Location {
        Location::Artist {
            artist: self,
            section: ArtistSection::Discography,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchKind {
    #[default]
    All,
    Artists,
    Albums,
    Playlists,
    Tracks,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Location {
    #[default]
    Albums,
    Playlists,
    LikedSongs,
    Detail(Collection),
    Artist {
        artist: Artist,
        section: ArtistSection,
    },
    Filter {
        source: Box<Location>,
        query: String,
    },
    Search {
        query: String,
        kind: SearchKind,
    },
}

impl Location {
    pub fn is_search(&self) -> bool {
        matches!(self, Self::Search { .. } | Self::Filter { .. })
    }

    pub fn source(&self) -> &Self {
        match self {
            Self::Filter { source, .. } => source,
            _ => self,
        }
    }

    pub fn query(&self) -> Option<&str> {
        match self {
            Self::Search { query, .. } | Self::Filter { query, .. } => Some(query),
            _ => None,
        }
    }

    pub fn is_overview(&self) -> bool {
        matches!(
            self,
            Self::Search {
                kind: SearchKind::All,
                ..
            }
        )
    }

    pub fn is_album(&self) -> bool {
        matches!(self.source(), Self::Detail(collection) if collection.kind == CollectionKind::Album)
    }

    pub fn is_tracks(&self) -> bool {
        matches!(
            self.source(),
            Self::LikedSongs
                | Self::Detail(_)
                | Self::Artist {
                    section: ArtistSection::Tracks,
                    ..
                }
                | Self::Search {
                    kind: SearchKind::Tracks,
                    ..
                }
        )
    }
}

#[cfg_attr(test, derive(Default))]
#[derive(Clone, Debug)]
pub struct Song {
    pub artists: Arc<[Artist]>,
    pub track: Track,
    pub number: usize,
    pub disc: usize,
    pub unavailable: bool,
}

#[derive(Debug)]
pub struct CollectionTracks {
    pub tracks: Vec<Track>,
    pub skipped: usize,
}

#[derive(Clone, Debug)]
pub enum Item {
    Artist(Artist),
    Collection(Collection),
    Song(Song),
}

impl Item {
    pub fn destination(&self) -> Option<Location> {
        match self {
            Self::Artist(artist) => Some(artist.clone().location()),
            Self::Collection(collection) if !collection.id.is_empty() => {
                Some(Location::Detail(collection.clone()))
            }
            _ => None,
        }
    }

    pub fn kind_label(&self) -> String {
        match self {
            Self::Artist(_) => t!("common.artist").into_owned(),
            Self::Collection(c) => match c.kind {
                CollectionKind::Album => t!("common.album").into_owned(),
                CollectionKind::Playlist => t!("common.playlist").into_owned(),
            },
            Self::Song(_) => t!("common.track").into_owned(),
        }
    }

    pub fn title(&self) -> &str {
        match self {
            Self::Artist(a) => &a.name,
            Self::Collection(c) => &c.title,
            Self::Song(s) => &s.track.title,
        }
    }

    pub fn subtitle(&self) -> &str {
        match self {
            Self::Artist(_) => "",
            Self::Collection(c) => &c.subtitle,
            Self::Song(s) => &s.track.artist,
        }
    }

    pub fn artwork_url(&self) -> Option<&str> {
        match self {
            Self::Artist(a) => a.artwork_url.as_deref(),
            Self::Collection(c) => c.artwork_url.as_deref(),
            Self::Song(s) => s.track.artwork_url.as_deref(),
        }
    }
}

#[derive(Clone, Default, Debug)]
pub struct Page {
    pub multi_disc: bool,
    pub items: Vec<Item>,
    pub offset: usize,
    pub total: usize,
    pub next: Option<usize>,
}
