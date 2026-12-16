use super::{Client, components::icon_button};
use crate::app::cursor::Target;
use gpui::{Context, IntoElement, MouseButton, div, prelude::*};
use gpui_kit::assets::IconName;
use gpui_kit::component::{TitleBar, h_flex, label::Label};
use rust_i18n::t;

impl Client {
    pub(super) fn title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        TitleBar::new()
            .h(crate::appearance::ui_size(34.))
            .min_h(gpui::px(34.))
            .child(Label::new("Rorotify"))
            .child(div().flex_1())
            .child(
                h_flex()
                    .gap_1()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        self.gam
                            .menu(&self.cursor, self.overlay != super::Overlay::None, cx),
                    )
                    .child(
                        icon_button("settings", IconName::Settings, t!("common.settings"))
                            .target(Target::Settings, cx)
                            .on_click(cx.listener(|client, _, window, cx| {
                                client.open_settings(window, cx)
                            })),
                    ),
            )
    }
}
