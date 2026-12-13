use crate::fonts::media_label;
use gpui::{Context, EntityId, Pixels, Point, SharedString, Window, div, prelude::*, px};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::{Icon, Sizable, h_flex};

use super::EntryId;

#[derive(Clone)]
pub(super) struct QueueDrag {
    pub id: EntryId,
    pub owner: EntityId,
    pub title: SharedString,
    pub position: Point<Pixels>,
}

impl Render for QueueDrag {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .pl(self.position.x - px(100.))
            .pt(self.position.y - px(16.))
            .child(
                h_flex()
                    .w(px(220.))
                    .h(px(32.))
                    .px_3()
                    .gap_2()
                    .rounded(crate::appearance::small_radius(cx.theme().radius))
                    .when(cx.theme().shadow, |row| row.shadow_md())
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(Icon::new(IconName::ListMusic).small())
                    .child(media_label(self.title.clone(), cx).truncate()),
            )
    }
}
