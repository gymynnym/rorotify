use super::Library;
use crate::{
    app::artwork::{self, Region, Requests},
    integration::catalog::{Item, Location},
};
use gpui::App;

impl Library {
    pub(super) fn request_artwork(&mut self, cx: &mut App) {
        let mut requests = Requests::default();
        requests.extend(&self.page.items, &self.visible, 12, |item| {
            item.artwork_url().map(str::to_owned)
        });
        let shelf = &self.shelves[self.sidebar_tab.index()];
        requests.extend(&shelf.page.items, &shelf.visible, 6, |item| {
            item.artwork_url().map(str::to_owned)
        });
        match self.navigation.location.source() {
            Location::Detail(collection) => requests.include(collection.artwork_url.as_deref()),
            Location::Artist { artist, .. } => requests.include(artist.artwork_url.as_deref()),
            _ => {}
        }
        artwork::request(Region::Library, requests, cx);
    }
}

pub(super) fn thumbnail(item: &Item, edge: f32, cx: &App) -> gpui::AnyElement {
    match item {
        Item::Artist(artist) => super::artist::portrait(artist, edge, cx),
        _ => artwork::render(item.artwork_url(), edge, cx),
    }
}
