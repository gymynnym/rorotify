mod collection;
mod filter;
mod library;
mod model;
mod worker;

pub use library::{LibraryActionEvent, LibraryWorker};
pub use model::{
    Collection, CollectionKind, CollectionTracks, Item, Location, Page, SearchKind, Song,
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

pub(crate) fn track_album(uri: &str) -> anyhow::Result<Collection> {
    super::spotify::Spotify::new(super::credentials::Credentials::load()?)?.track_album(uri)
}
