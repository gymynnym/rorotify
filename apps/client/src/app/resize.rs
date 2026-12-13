use super::Client;
use crate::app::motion::{Surface, enter};
use crate::appearance::{layout_scale, layout_width, ui_size};
use gpui::{
    Axis, Context, DragMoveEvent, IntoElement, Pixels, Render, UniformListScrollHandle, Window,
    div, prelude::*, px,
};
use gpui_kit::base::InteractiveElementExt;
use gpui_kit::component::resizable::{HandleEdge, resize_handle};

const RAIL_WIDTH: f32 = 64.;

#[derive(Clone, Copy, Default)]
pub(super) struct RowHeightTracker {
    previous: Option<Pixels>,
}

impl RowHeightTracker {
    pub(super) fn reflow_window(
        &mut self,
        window: &Window,
        scroll: &UniformListScrollHandle,
        height: f32,
    ) {
        let row_height = window.pixel_snap(ui_size(height).to_pixels(window.rem_size()));
        self.reflow(scroll, row_height);
    }

    pub(super) fn reflow(&mut self, scroll: &UniformListScrollHandle, row_height: Pixels) {
        let previous = self.previous.replace(row_height);
        let Some(previous) = previous else {
            return;
        };
        if previous <= px(0.) || row_height <= px(0.) || previous == row_height {
            return;
        }
        let state = scroll.0.borrow();
        if state.last_item_size.is_none() || state.deferred_scroll_to_item.is_some() {
            return;
        }
        let mut offset = state.base_handle.offset();
        let scaled = (f64::from(f32::from(offset.y)) * f64::from(f32::from(row_height))
            / f64::from(f32::from(previous))) as f32;
        offset.y = px(scaled).min(px(0.));
        state.base_handle.set_offset(offset);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SidebarWidths {
    pub library: f32,
    pub queue: f32,
}

impl SidebarWidths {
    fn fit(viewport: f32, library: Option<f32>, queue: Option<f32>) -> Self {
        let center = 320_f32.min(viewport * 0.5);
        let available = (viewport - center).max(2. * RAIL_WIDTH);
        let width = |requested: Option<f32>, other: Option<f32>| {
            let limit = available - other.unwrap_or(RAIL_WIDTH).min(available / 2.);
            requested.unwrap_or(RAIL_WIDTH).min(limit)
        };
        Self {
            library: width(library, queue),
            queue: width(queue, library),
        }
    }

    pub fn total(self) -> f32 {
        self.library + self.queue
    }
}

impl Client {
    pub(super) fn sidebar_widths(&self, window: &Window) -> SidebarWidths {
        let sides = &self.config.value.sidebars;
        SidebarWidths::fit(
            layout_width(window),
            (!self.library_collapsed).then_some(sides.library.width),
            (!self.queue_collapsed).then_some(sides.queue.width),
        )
    }
}

#[derive(Clone)]
struct SidebarResize {
    queue: bool,
}

impl Render for SidebarResize {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

pub(super) fn sidebar(
    content: impl IntoElement + 'static,
    queue: bool,
    collapsed: bool,
    width: f32,
    cx: &mut Context<Client>,
) -> gpui::AnyElement {
    let pane = div()
        .id(if queue { "queue-pane" } else { "library-pane" })
        .relative()
        .w(ui_size(width))
        .h_full()
        .flex_shrink_0()
        .min_w_0()
        .child(content)
        .when(!collapsed, |panel| {
            panel
                .on_drag_move(cx.listener(
                    move |client, event: &DragMoveEvent<SidebarResize>, window, cx| {
                        if event.drag(cx).queue != queue {
                            return;
                        }
                        let requested = f32::from(if queue {
                            event.bounds.right() - event.event.position.x
                        } else {
                            event.event.position.x - event.bounds.left()
                        });
                        let sides = client.sidebar_widths(window);
                        let other = if queue { sides.library } else { sides.queue };
                        let maximum = (layout_width(window) - other - 320.).clamp(160., 480.);
                        let width = (requested / layout_scale(window))
                            .clamp(160., maximum)
                            .round();
                        let sidebar = if queue {
                            &mut client.config.value.sidebars.queue
                        } else {
                            &mut client.config.value.sidebars.library
                        };
                        if sidebar.width != width {
                            sidebar.width = width;
                            client.schedule_config_save(cx);
                            cx.notify();
                        }
                    },
                ))
                .child(
                    resize_handle(
                        if queue {
                            "resize-queue"
                        } else {
                            "resize-library"
                        },
                        Axis::Horizontal,
                    )
                    .inside(if queue {
                        HandleEdge::Leading
                    } else {
                        HandleEdge::Trailing
                    })
                    .on_drag(SidebarResize { queue }, |drag, _, _, cx| {
                        cx.new(|_| drag.clone())
                    })
                    .on_double_click(cx.listener(move |client, _, _, cx| {
                        if queue {
                            client.config.value.sidebars.queue.width = 280.;
                        } else {
                            client.config.value.sidebars.library.width = 228.;
                        }
                        client.schedule_config_save(cx);
                        cx.notify();
                    })),
                )
        });
    let id = match (queue, collapsed) {
        (true, true) => "queue-rail",
        (true, false) => "queue-panel",
        (false, true) => "library-rail",
        (false, false) => "library-panel",
    };
    enter(id, Surface::Sidebar { right: queue }, pane).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{ScrollStrategy, point};

    #[test]
    fn sidebars_fit_the_zoomed_viewport_without_resizing_collapsed_rails() {
        let normal = SidebarWidths::fit(1280., Some(228.), Some(280.));
        assert_eq!(normal.total(), 508.);
        for viewport in [540., 640., 1080.] {
            let both = SidebarWidths::fit(viewport, Some(480.), Some(480.));
            assert!(viewport - both.total() >= 320_f32.min(viewport / 2.));
            let folded = SidebarWidths::fit(viewport, None, Some(480.));
            assert_eq!(folded.library, RAIL_WIDTH);
            assert!(viewport - folded.total() >= 320_f32.min(viewport / 2.));
        }
    }

    #[test]
    fn row_height_tracker_preserves_scroll_position_and_round_trips() {
        let scroll = UniformListScrollHandle::new();
        scroll.0.borrow_mut().last_item_size = Some(Default::default());
        let mut tracker = RowHeightTracker::default();

        tracker.reflow(&scroll, px(56.));
        let expanded_offset = px(-25.5 * 56.);
        scroll
            .0
            .borrow()
            .base_handle
            .set_offset(point(px(0.), expanded_offset));

        tracker.reflow(&scroll, px(64.));
        assert_eq!(scroll.0.borrow().base_handle.offset().y, px(-25.5 * 64.));

        tracker.reflow(&scroll, px(56.));
        assert_eq!(scroll.0.borrow().base_handle.offset().y, expanded_offset);

        tracker.reflow(&scroll, px(52.));
        let library_offset = px(-40. * 52.);
        scroll
            .0
            .borrow()
            .base_handle
            .set_offset(point(px(0.), library_offset));
        tracker.reflow(&scroll, px(48.));
        assert_eq!(scroll.0.borrow().base_handle.offset().y, px(-40. * 48.));
        tracker.reflow(&scroll, px(52.));
        assert_eq!(scroll.0.borrow().base_handle.offset().y, library_offset);
    }

    #[test]
    fn row_height_tracker_skips_unmeasured_and_deferred_scrolls() {
        let scroll = UniformListScrollHandle::new();
        let mut tracker = RowHeightTracker::default();
        tracker.reflow(&scroll, px(56.));
        scroll
            .0
            .borrow()
            .base_handle
            .set_offset(point(px(0.), px(-560.)));
        tracker.reflow(&scroll, px(64.));
        assert_eq!(scroll.0.borrow().base_handle.offset().y, px(-560.));

        scroll.0.borrow_mut().last_item_size = Some(Default::default());
        scroll.scroll_to_item(12, ScrollStrategy::Nearest);
        tracker.reflow(&scroll, px(56.));
        assert_eq!(scroll.0.borrow().base_handle.offset().y, px(-560.));
        assert_eq!(
            scroll
                .0
                .borrow()
                .deferred_scroll_to_item
                .as_ref()
                .unwrap()
                .item_index,
            12
        );
    }
}
