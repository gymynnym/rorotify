use super::Gam;
use crate::app::Client;
use gpui::{App, AppContext, Context, Image, ImageFormat};
use gpui_kit::component::avatar::Avatar;
use rust_i18n::t;
use std::sync::Arc;

impl Gam {
    pub(in crate::app) fn cached_avatar(&self, url: &str) -> Option<Arc<Image>> {
        if let Some((cached_url, image)) = &self.preview_avatar
            && cached_url == url
        {
            return Some(image.clone());
        }
        self.avatars.get(url).cloned()
    }
    pub(super) fn avatar(&self, id: &str) -> Avatar {
        let profile = self.state.profiles.get(id);
        let avatar = Avatar::new().name(
            profile
                .map(|profile| profile.username.clone())
                .unwrap_or_else(|| t!("common.connecting").into_owned()),
        );
        match profile
            .and_then(|profile| profile.avatar.as_ref())
            .and_then(|url| self.cached_avatar(url))
        {
            Some(image) => avatar.src(image),
            None => avatar,
        }
    }
    pub(super) fn clear_avatars(&mut self, cx: &mut App) {
        self.avatar_tasks.clear();
        self.avatar_requests.clear();
        for (_, image) in std::mem::take(&mut self.avatars) {
            image.remove_asset(cx);
        }
    }
}
impl Client {
    pub(in crate::app) fn ensure_avatar(&mut self, url: String, cx: &mut Context<Self>) {
        if self.gam.cached_avatar(&url).is_some()
            || self.gam.preview_avatar_loading.as_deref() == Some(url.as_str())
        {
            return;
        }
        self.gam.preview_avatar_loading = Some(url.clone());
        let download = cx.background_spawn(async move {
            let bytes = crate::app::components::image_loading::image_bytes(&url, 512 * 1024);
            (url, bytes)
        });
        let task = cx.spawn(async move |client, cx| {
            let (url, bytes) = download.await;
            let _ = client.update(cx, |client, cx| {
                if client.gam.preview_avatar_loading.as_deref() == Some(url.as_str()) {
                    client.gam.preview_avatar_loading = None;
                }
                if let Some(bytes) = bytes {
                    let format = if bytes.starts_with(b"\x89PNG") {
                        ImageFormat::Png
                    } else {
                        ImageFormat::Jpeg
                    };
                    if let Some((_, previous)) = client
                        .gam
                        .preview_avatar
                        .replace((url, Arc::new(Image::from_bytes(format, bytes))))
                    {
                        previous.remove_asset(cx);
                    }
                    cx.notify();
                }
            });
        });
        self.gam.preview_avatar_task = Some(task);
    }
    pub(super) fn load_gam_avatars(&mut self, cx: &mut Context<Self>) {
        let urls: Vec<_> = self
            .gam
            .state
            .profiles
            .values()
            .filter_map(|profile| profile.avatar.clone())
            .collect();
        for url in urls {
            if self.gam.avatar_requests.len() >= 16 || !self.gam.avatar_requests.insert(url.clone())
            {
                continue;
            }
            let download = cx.background_spawn(async move {
                let bytes = crate::app::components::image_loading::image_bytes(&url, 512 * 1024);
                (url, bytes)
            });
            let task = cx.spawn(async move |client, cx| {
                let (url, bytes) = download.await;
                let _ = client.update(cx, |client, cx| {
                    if client.gam.active()
                        && let Some(bytes) = bytes
                    {
                        let format = if bytes.starts_with(b"\x89PNG") {
                            ImageFormat::Png
                        } else {
                            ImageFormat::Jpeg
                        };
                        client
                            .gam
                            .avatars
                            .insert(url, Arc::new(Image::from_bytes(format, bytes)));
                        cx.notify();
                    }
                });
            });
            self.gam.avatar_tasks.push(task);
        }
    }
}
