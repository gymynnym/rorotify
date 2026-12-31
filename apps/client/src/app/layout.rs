use gpui::{Context, Div, Window, div, prelude::*};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::{h_flex, v_flex};
use rust_i18n::t;

use super::{Client, Overlay, Quit, components, library, settings, update};

impl Client {
    pub(super) fn close_overlay(&mut self, cx: &mut Context<Self>) {
        if self.overlay == Overlay::PlaylistEditor && self.library.playlist_dialog_submitting() {
            return;
        }
        if self.overlay == Overlay::GamParticipants && self.gam.joining() {
            self.leave_gam(cx);
        } else {
            self.overlay = Overlay::None;
            self.settings = None;
            self.library.clear_playlist_dialog();
            cx.notify();
        }
    }

    fn overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if self.overlay == Overlay::Settings {
            return settings::overlay(self, window, cx);
        }
        if self.overlay == Overlay::GamProfile {
            return settings::profile_overlay(self, cx);
        }
        if self.overlay == Overlay::PlaylistEditor {
            return self.playlist_dialog_overlay(cx);
        }
        if self.overlay == Overlay::Update {
            return update::overlay(self, cx);
        }
        let close = components::icon_button("close-overlay", IconName::X, t!("common.close"))
            .on_click(cx.listener(|view, _, window, cx| {
                view.close_overlay(cx);
                view.focus.focus(window, cx);
            }));
        let (title, content) = match self.overlay {
            Overlay::GamJoin => (t!("gam.join_title"), self.gam_content(window, cx)),
            Overlay::GamParticipants => {
                (t!("gam.participants_title"), self.gam_content(window, cx))
            }
            _ => unreachable!("only visible overlays are rendered"),
        };
        components::dialog(title, content, close, cx)
    }
}

impl Render for Client {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.open_pending_gam(cx);
        if self.credentials_setup.is_some() {
            return self
                .credentials_setup_gate(cx)
                .track_focus(&self.focus)
                .capture_key_down(cx.listener(Self::capture_zoom))
                .into_any_element();
        }
        if !self.playback.authenticated() {
            return self
                .authentication_gate(cx)
                .track_focus(&self.focus)
                .capture_key_down(cx.listener(Self::capture_zoom))
                .into_any_element();
        }
        self.sync_preferences(cx);
        self.validate_playlist_move();
        self.reconcile_cursor(window);
        if let Some(super::cursor::Visual::Songs(anchor)) = self.cursor.visual
            && (self.overlay != Overlay::None
                || self.cursor.song_span().is_none()
                || self.library.song_at(anchor).is_none())
        {
            self.cursor.visual = None;
        }
        self.notify_queue_cursor(cx);
        let song_menu = self.render_song_menu(window, cx);
        let playlist_picker = (self.overlay == Overlay::None)
            .then(|| self.render_playlist_picker(window, cx))
            .flatten();
        let content = v_flex()
            .relative()
            .size_full()
            .font_family(cx.theme().font_family.clone())
            .text_size(cx.theme().font_size)
            .text_color(cx.theme().foreground)
            .child(self.title_bar(cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .child(
                        self.library_region
                            .clone()
                            .cached(gpui::StyleRefinement::default().flex_1().min_w_0().h_full()),
                    )
                    .child(super::resize::sidebar(
                        self.queue_region
                            .clone()
                            .cached(gpui::StyleRefinement::default().size_full()),
                        true,
                        self.queue_collapsed,
                        self.sidebar_widths(window).queue,
                        cx,
                    )),
            )
            .child(self.player_region.clone());
        div()
            .relative()
            .size_full()
            .font_family(cx.theme().font_family.clone())
            .text_size(cx.theme().font_size)
            .text_color(cx.theme().foreground)
            .track_focus(&self.focus)
            .key_context("Rorotify")
            .on_action(|_: &Quit, _, cx| cx.quit())
            .on_action(cx.listener(
                |client, _: &gpui_kit::component::menu::ShowContextMenu, window, cx| {
                    if !client.open_selected_song_menu(window, cx) {
                        cx.propagate();
                    }
                },
            ))
            .on_action(cx.listener(|client, _: &super::NextControl, window, cx| {
                client.tab_key(false, window, cx)
            }))
            .on_action(
                cx.listener(|client, _: &super::PreviousControl, window, cx| {
                    client.tab_key(true, window, cx)
                }),
            )
            .capture_key_down(cx.listener(Self::capture_zoom))
            .on_key_down(cx.listener(Self::on_key))
            .capture_any_mouse_down(cx.listener(
                |client, event: &gpui::MouseDownEvent, window, cx| {
                    if client.overlay != Overlay::None {
                        return;
                    }
                    if client.cursor.active.is_some()
                        || client.cursor.moving.is_some()
                        || client.library.playlist_moving()
                    {
                        client.cursor.dismiss(None);
                        client.library.cancel_playlist_move();
                        cx.notify();
                    }
                    if let Some(forward) = history_direction(event.button) {
                        client.library_history(forward, window, cx);
                        cx.stop_propagation();
                    }
                },
            ))
            .child(content)
            .when_some(self.effect.clone(), |element, effect| element.child(effect))
            .children(song_menu)
            .when_some(playlist_picker, |element, picker| element.child(picker))
            .when(self.overlay != Overlay::None, |element| {
                element.child(self.overlay(window, cx))
            })
            .into_any_element()
    }
}

impl Client {
    fn authentication_gate(&self, cx: &mut Context<Self>) -> Div {
        use gpui_kit::component::{
            Sizable, button::*, label::Label, shimmer::ShimmerText, spinner::Spinner,
        };
        let logging_in = self.auth_login.is_some();
        let busy = logging_in || self.playback.error_message().is_none();
        let message = if logging_in {
            t!("auth.waiting_browser").into_owned()
        } else if let Some(error) = &self.auth_error {
            error.clone()
        } else {
            self.playback.status()
        };
        let is_error =
            !logging_in && (self.auth_error.is_some() || self.playback.error_message().is_some());
        let status = if busy && !is_error {
            ShimmerText::new(message)
                .id("auth-status-shimmer")
                .text_sm()
                .into_any_element()
        } else {
            Label::new(message)
                .text_sm()
                .when(is_error, |label| label.text_color(cx.theme().danger))
                .into_any_element()
        };
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_4()
            .p_6()
            .font_family(cx.theme().font_family.clone())
            .text_size(cx.theme().font_size)
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(Label::new(t!("auth.check_profile")).text_lg())
            .when(busy, |view| view.child(Spinner::new().large()))
            .child(status)
            .child(
                h_flex()
                    .gap_2()
                    .when(logging_in, |row| {
                        row.child(
                            Button::new("cancel-spotify-login")
                                .label(t!("common.cancel"))
                                .map(crate::app::motion::feedback)
                                .on_click(cx.listener(|client, _, _, cx| {
                                    client.cancel_spotify_login(cx);
                                })),
                        )
                    })
                    .when(!logging_in, |row| {
                        row.child(
                            Button::new("login-spotify")
                                .primary()
                                .label(t!("auth.login_spotify"))
                                .map(crate::app::motion::feedback)
                                .on_click(cx.listener(|client, _, _, cx| {
                                    client.start_spotify_login(cx);
                                })),
                        )
                        .child(
                            Button::new("retry-spotify-profile")
                                .label(t!("auth.reconnect"))
                                .map(crate::app::motion::feedback)
                                .on_click(cx.listener(|client, _, _, cx| {
                                    client.reconnect_spotify(cx);
                                })),
                        )
                    }),
            )
    }
}

pub(super) struct LibraryPanel(pub gpui::WeakEntity<Client>);

impl Render for LibraryPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.0
            .update(cx, |client, cx| {
                let widths = client.sidebar_widths(window);
                client.library.reflow_grid(
                    window,
                    widths.total(),
                    client.cursor.last(super::cursor::Section::Main),
                );
                client
                    .library
                    .reflow_sidebar(window, client.library_collapsed);
                h_flex()
                    .size_full()
                    .items_stretch()
                    .child(super::resize::sidebar(
                        library::sidebar(
                            &client.library,
                            client.library_collapsed,
                            &client.playback.user_name(),
                            client
                                .playback
                                .user_avatar()
                                .and_then(|url| client.gam.cached_avatar(url)),
                            cx,
                        ),
                        false,
                        client.library_collapsed,
                        widths.library,
                        cx,
                    ))
                    .child(library::render(client, window, widths.total(), cx))
            })
            .unwrap_or_else(|_| div())
    }
}

fn history_direction(button: gpui::MouseButton) -> Option<bool> {
    match button {
        gpui::MouseButton::Navigate(gpui::NavigationDirection::Back) => Some(false),
        gpui::MouseButton::Navigate(gpui::NavigationDirection::Forward) => Some(true),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{MouseButton, NavigationDirection};

    #[test]
    fn maps_mouse_navigation_buttons_to_history_direction() {
        assert_eq!(
            history_direction(MouseButton::Navigate(NavigationDirection::Back)),
            Some(false)
        );
        assert_eq!(
            history_direction(MouseButton::Navigate(NavigationDirection::Forward)),
            Some(true)
        );
        assert_eq!(history_direction(MouseButton::Left), None);
        assert_eq!(history_direction(MouseButton::Right), None);
        assert_eq!(history_direction(MouseButton::Middle), None);
    }
}
