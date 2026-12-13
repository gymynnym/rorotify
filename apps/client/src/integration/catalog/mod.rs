mod collection;
mod filter;
mod model;
mod worker;

pub use model::{
    Collection, CollectionKind, CollectionTracks, Item, Location, Page, SearchKind, Song,
};
pub use worker::{CatalogConnection, CatalogEvent};

pub(crate) fn track_album(uri: &str) -> anyhow::Result<Collection> {
    super::spotify::Spotify::new(super::credentials::Credentials::load()?)?.track_album(uri)
}
