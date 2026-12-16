use super::Gam;
use crate::app::Client;
use gpui::{AnyElement, App, AppContext, Context, Div, Image, ImageFormat, div, prelude::*, px};
use gpui_kit::component::{ActiveTheme, Sizable, ThemeStyled, avatar::Avatar, spinner::Spinner};
use rorotify_gam::state::Profile;
use std::sync::Arc;

fn avatar_for_profile(
    profile: Option<&Profile>,
    cached: impl FnOnce(&str) -> Option<Arc<Image>>,
) -> Option<Avatar> {
    let profile = profile?;
    let avatar = Avatar::new().name(profile.username.clone());
    Some(match profile.avatar.as_deref().and_then(cached) {
        Some(image) => avatar.src(image),
        None => avatar,
    })
}

impl Gam {
    pub(in crate::app) fn cached_avatar(&self, url: &str) -> Option<Arc<Image>> {
        if let Some((cached_url, image)) = &self.preview_avatar
            && cached_url == url
        {
            return Some(image.clone());
        }
        self.avatars.get(url).cloned()
    }
    pub(super) fn avatar(&self, id: &str) -> Option<Avatar> {
        avatar_for_profile(self.state.profiles.get(id), |url| self.cached_avatar(url))
    }

    pub(super) fn connecting_avatar(cx: &App) -> Div {
        let colors = cx.theme();
        div()
            .size(px(24.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full_style(cx)
            .bg(colors.secondary)
            .border_1()
            .border_color(colors.border)
            .child(Spinner::new().xsmall().color(colors.muted_foreground))
    }

    pub(super) fn peer_avatar(&self, id: &str, cx: &App) -> AnyElement {
        match self.avatar(id) {
            Some(avatar) => avatar.small().flex_shrink_0().into_any_element(),
            None => Self::connecting_avatar(cx).into_any_element(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_no_initials_avatar_while_peer_profile_is_connecting() {
        assert!(avatar_for_profile(None, |_| None).is_none());

        let profile = Profile {
            id: "peer-1".into(),
            username: "Alice".into(),
            avatar: None,
        };
        assert!(avatar_for_profile(Some(&profile), |_| None).is_some());
    }
}
