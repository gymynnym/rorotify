use super::Library;
use crate::{
    app::artwork::{self, Region, Requests},
    integration::catalog::Location,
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
        if let Location::Detail(collection) = self.navigation.location.source() {
            requests.include(collection.artwork_url.as_deref());
        }
        artwork::request(Region::Library, requests, cx);
    }
}
