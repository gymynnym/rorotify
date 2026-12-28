mod collection;
mod filter;
mod library;
mod model;
mod worker;

pub use library::{LibraryActionEvent, LibraryWorker};
pub use model::{
    Artist, ArtistSection, Collection, CollectionKind, CollectionTracks, Item, Location, Page,
    SearchKind, Song,
};
pub use worker::{CatalogConnection, CatalogEvent};

pub(crate) fn is_valid_library_uri(uri: &str) -> bool {
    super::spotify::is_valid_library_uri(uri)
}

pub(crate) fn validate_playlist_details(
    name: &str,
    description: &str,
) -> anyhow::Result<(String, String)> {
    super::spotify::validate_playlist_details(name, description)
}

pub(crate) enum Lookup {
    TrackAlbum(String),
    TrackArtist(String),
    Artist(String),
}

impl Lookup {
    pub(crate) fn resolve(self) -> anyhow::Result<Location> {
        let mut api = super::spotify::Spotify::new(super::credentials::Credentials::load()?)?;
        match self {
            Self::TrackAlbum(uri) => api.track_album(&uri).map(Location::Detail),
            Self::TrackArtist(uri) => api.track_artist(&uri).map(Artist::location),
            Self::Artist(id) => api.artist_profile(&id).map(Artist::location),
        }
    }
}
