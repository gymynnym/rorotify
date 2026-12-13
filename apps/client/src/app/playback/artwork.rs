use crate::app::{
    Client,
    artwork::{self, Region, Requests},
};

impl super::Playback {
    pub(in crate::app) fn artwork_url(&self) -> Option<&str> {
        self.state.track.as_ref()?.artwork_url.as_deref()
    }
}

impl Client {
    pub(in crate::app) fn request_queue_artwork(&mut self, cx: &mut gpui::Context<Self>) {
        let playback = &self.playback;
        let mut requests = Requests::default();
        requests.include(playback.artwork_url());
        requests.extend(
            playback.queue.visible_ids(),
            &playback.queue_visible,
            6,
            |id| playback.queue.entry(*id)?.track.artwork_url.clone(),
        );
        artwork::request(Region::Playback, requests, cx);
    }
}
