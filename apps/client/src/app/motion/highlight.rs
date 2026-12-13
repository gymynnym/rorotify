use gpui::{App, Div, ElementId, RenderOnce, Stateful, Window, prelude::*};
use gpui_kit::{base::transition, component::ActiveTheme};

#[derive(IntoElement)]
struct Highlight(Stateful<Div>);

pub(in crate::app) fn highlight(row: Stateful<Div>) -> impl IntoElement {
    Highlight(row)
}

impl RenderOnce for Highlight {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut row = self.0;
        let color = cx.theme().list_hover;
        let Some(id) = row
            .interactivity()
            .element_id
            .clone()
            .filter(|_| !cx.reduce_motion())
        else {
            return row.hover(|style| style.bg(color));
        };
        let hovered = window.use_keyed_state(
            ElementId::NamedChild(id.clone().into(), "row-hover".into()),
            cx,
            |_, _| false,
        );
        let tokens = cx.theme().motion_tokens();
        let opacity = transition(
            (id, "highlight"),
            f32::from(*hovered.read(cx)),
            super::timing(tokens.duration_fast, window, cx),
            window,
            cx,
        );
        row.when(opacity > 0., |row| row.bg(color.opacity(opacity)))
            .on_hover(move |inside, _, cx| {
                hovered.update(cx, |value, cx| {
                    *value = *inside;
                    cx.notify();
                });
            })
    }
}
