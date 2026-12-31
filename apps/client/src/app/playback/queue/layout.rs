use super::{QueueEntry, drag::QueueDrag};
use crate::app::cursor::Target;
use crate::app::{Client, components::icon_button, playback::Playback};
use crate::appearance::ui_size;
use crate::fonts::media_label;
use gpui::{Context, Div, SharedString, div, prelude::*, uniform_list};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme, h_flex, label::Label, list::ListItem, scroll::ScrollableElement,
        separator::Separator, v_flex,
    },
};
use rust_i18n::t;

pub(in crate::app::playback) fn row_height(collapsed: bool) -> f32 {
    if collapsed { 64. } else { 56. }
}

pub(crate) fn render(
    playback: &Playback,
    cursor: &crate::app::cursor::Cursor,
    search: Option<&super::QueueSearch>,
    gam: bool,
    collapsed: bool,
    cx: &mut Context<Client>,
) -> Div {
    let pending = playback.queue.pending_ids().len();
    v_flex()
        .when(
            cursor.active == Some(crate::app::cursor::Section::Queue)
                && pending == 0
                && playback.queue.current().is_none(),
            |view| view.shadow(vec![crate::app::cursor::Cursor::ring_shadow(cx)]),
        )
        .w_full()
        .h_full()
        .flex_shrink_0()
        .overflow_hidden()
        .bg(cx.theme().sidebar)
        .border_l_1()
        .border_color(cx.theme().border)
        .when(!collapsed, |panel| {
            panel
                .child(
                    h_flex()
                        .h(ui_size(40.))
                        .px_3()
                        .gap_2()
                        .flex_shrink_0()
                        .child(Label::new(if gam {
                            "Gam".to_owned()
                        } else {
                            t!("playback.queue.local").into_owned()
                        }))
                        .child(div().flex_1())
                        .child(
                            icon_button(
                                "queue-search",
                                IconName::Search,
                                t!("playback.queue.search").into_owned(),
                            )
                            .on_click(cx.listener(
                                |client, _, window, cx| client.open_queue_search(window, cx),
                            )),
                        )
                        .child(
                            icon_button(
                                "clear-local-queue",
                                IconName::ListX,
                                t!("playback.queue.clear_all").into_owned(),
                            )
                            .disabled(
                                pending == 0
                                    || !playback.permits(&rorotify_gam::state::Action::Clear),
                            )
                            .target(Target::Clear, cx)
                            .on_click(cx.listener(
                                |client, _, _, cx| {
                                    client.playback.clear_queue();
                                    cx.notify();
                                },
                            )),
                        ),
                )
                .child(Separator::horizontal())
                .when_some(search, |panel, search| {
                    panel.child(search.render(cursor, cx))
                })
        })
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .vertical_scrollbar(&playback.queue_scroll)
                .when(pending == 0 && playback.queue.current().is_none(), |list| {
                    list.child(
                        div().p_3().child(
                            Label::new(if collapsed {
                                "—".to_owned()
                            } else {
                                t!("playback.queue.empty").into_owned()
                            })
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                        ),
                    )
                })
                .child(
                    uniform_list(
                        "local-queue",
                        playback.queue.visible_ids().len(),
                        cx.processor(|client, range: std::ops::Range<usize>, _, cx| {
                            let queue = &client.playback.queue;
                            let selected = client
                                .cursor
                                .moving
                                .as_ref()
                                .map(|edit| edit.ids.as_ref())
                                .or_else(|| {
                                    client.cursor.visual.as_ref().and_then(|_| {
                                        client.cursor.selected_entries(queue.pending_ids())
                                    })
                                })
                                .unwrap_or_default();
                            queue
                                .visible_ids()
                                .get(range)
                                .unwrap_or_default()
                                .iter()
                                .filter_map(|id| queue.entry(*id))
                                .map(|entry| {
                                    row(
                                        &client.playback,
                                        &client.cursor,
                                        entry,
                                        selected.contains(&entry.id),
                                        client.queue_collapsed,
                                        cx,
                                    )
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .with_decoration(QueueViewport(cx.entity().downgrade()))
                    .track_scroll(&playback.queue_scroll)
                    .w_full()
                    .h_full(),
                ),
        )
}

struct QueueViewport(gpui::WeakEntity<Client>);

impl gpui::UniformListDecoration for QueueViewport {
    fn compute(
        &self,
        range: std::ops::Range<usize>,
        _: gpui::Bounds<gpui::Pixels>,
        _: gpui::Point<gpui::Pixels>,
        _: gpui::Pixels,
        _: usize,
        _: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> gpui::AnyElement {
        let _ = self.0.update(cx, |client, cx| {
            if client.playback.queue_visible != range {
                client.playback.queue_visible = range;
                let owner = cx.entity().downgrade();
                cx.defer(move |cx| {
                    let _ = owner.update(cx, |client, cx| client.request_queue_artwork(cx));
                });
            }
        });
        gpui::Empty.into_any_element()
    }
}

fn row(
    playback: &Playback,
    cursor: &crate::app::cursor::Cursor,
    entry: &QueueEntry,
    selected: bool,
    collapsed: bool,
    cx: &mut Context<Client>,
) -> impl IntoElement + use<> {
    let id = entry.id;
    let current = playback.queue.current().is_some_and(|entry| entry.id == id);
    let owner = cx.entity().entity_id();
    let drag = QueueDrag {
        id,
        owner,
        title: entry.track.title.clone().into(),
        position: Default::default(),
    };
    div()
        .id(SharedString::from(format!("local-queue-entry-{id}")))
        .w_full()
        .min_w_0()
        .h(ui_size(row_height(collapsed)))
        .when(collapsed, |row| row.p_2())
        .border_t_1()
        .border_color(gpui::transparent_black())
        .when(selected, |row| row.bg(cx.theme().ring.opacity(0.20)))
        .map(|row| cursor.mark(Target::Entry(id), row, cx))
        .capture_any_mouse_down(cx.listener(
            move |client, event: &gpui::MouseDownEvent, window, cx| {
                if event.button == gpui::MouseButton::Left {
                    client.point(Target::Entry(id), window, cx);
                }
            },
        ))
        .relative()
        .child(
            ListItem::new(("entry", id as usize))
                .w_full()
                .min_w_0()
                .h_full()
                .px_3()
                .when(collapsed, |row| row.size(ui_size(48.)).p_0())
                .gap_2()
                .selected(current)
                .accessibility_label(format!("{} / {}", entry.track.title, entry.track.artist))
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .when(collapsed, |row| row.justify_center())
                        .child(crate::app::artwork::render(
                            entry.track.artwork_url.as_deref(),
                            36.,
                            cx,
                        ))
                        .when(!collapsed, |row| {
                            row.child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child(
                                        media_label(entry.track.title.clone(), cx)
                                            .text_sm()
                                            .truncate(),
                                    )
                                    .child(
                                        media_label(entry.track.artist.clone(), cx)
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .truncate(),
                                    ),
                            )
                            .child(
                                icon_button(
                                    "remove-entry",
                                    IconName::X,
                                    t!("playback.queue.remove_entry").into_owned(),
                                )
                                .disabled(
                                    current
                                        || !playback
                                            .permits(&rorotify_gam::state::Action::Remove { id }),
                                )
                                .on_click(cx.listener(
                                    move |client, _, _, cx| {
                                        cx.stop_propagation();
                                        client.playback.remove_entry(id);
                                        cx.notify();
                                    },
                                )),
                            )
                        }),
                )
                .on_click(cx.listener(move |client, event: &gpui::ClickEvent, _, cx| {
                    if event.click_count() == 2 {
                        client.playback.play_entry(id);
                        cx.notify();
                    }
                })),
        )
        .when_some(cursor.moving.as_ref(), |row, edit| {
            let end = edit.before.is_none() && playback.queue.pending_ids().last() == Some(&id);
            row.when(edit.before == Some(id) || end, |row| {
                row.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .h(ui_size(3.))
                        .bg(cx.theme().ring)
                        .when(end, |line| line.bottom_0())
                        .when(!end, |line| line.top_0()),
                )
            })
        })
        .when(
            !current && playback.permits(&rorotify_gam::state::Action::Move { id, before: None }),
            |element| {
                element
                    .cursor_move()
                    .on_drag(drag, |drag, position, _, cx| {
                        cx.new(|_| QueueDrag {
                            position,
                            ..drag.clone()
                        })
                    })
                    .drag_over::<QueueDrag>(move |style, drag, _, cx| {
                        if drag.owner == owner && drag.id != id {
                            style.border_color(cx.theme().ring)
                        } else {
                            style
                        }
                    })
                    .on_drop(cx.listener(move |client, drag: &QueueDrag, _, cx| {
                        if drag.owner == owner {
                            client.playback.move_entry(drag.id, Some(id));
                            cx.notify();
                        }
                    }))
            },
        )
}
