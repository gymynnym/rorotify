use super::Queue;
use crate::app::{
    Client,
    components::icon_button,
    cursor::{Cursor, Target},
};
use gpui::{App, Context, Div, Entity, Focusable, Subscription, Window, div, prelude::*};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme, Sizable, h_flex,
        input::{Input, InputEvent, InputState},
        label::Label,
        v_flex,
    },
};
use rust_i18n::t;

pub(in crate::app) struct QueueSearch {
    input: Entity<InputState>,
    matches: Vec<usize>,
    _events: Subscription,
}

pub(super) fn find_matches(queue: &Queue, query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    queue
        .visible_ids()
        .iter()
        .enumerate()
        .filter_map(|(index, id)| {
            let track = &queue.entry(*id)?.track;
            [&track.title, &track.artist, &track.album]
                .iter()
                .any(|text| text.to_lowercase().contains(&query))
                .then_some(index)
        })
        .collect()
}

impl QueueSearch {
    pub(super) fn render(&self, cursor: &Cursor, cx: &mut Context<Client>) -> Div {
        let count = self.matches.len();
        let rank = cursor
            .focused_entry_index()
            .and_then(|index| self.matches.binary_search(&index).ok())
            .map_or(0, |i| i + 1);
        let has_query = !self.input.read(cx).value().trim().is_empty();
        let input = Input::new(&self.input)
            .small()
            .aria_label(t!("playback.queue.search").into_owned());
        let close = icon_button(
            "close-queue-search",
            IconName::X,
            t!("library.close_search").into_owned(),
        )
        .on_click(cx.listener(|client, _, window, cx| client.close_queue_search(window, cx)));
        v_flex()
            .flex_shrink_0()
            .child(
                h_flex()
                    .p_2()
                    .gap_1()
                    .child(div().flex_1().min_w_0().child(input))
                    .when(count > 0, |row| {
                        row.child(
                            Label::new(format!("{rank}/{count}"))
                                .text_xs()
                                .text_color(cx.theme().muted_foreground),
                        )
                    })
                    .child(close),
            )
            .when(has_query && count == 0, |view| {
                view.child(
                    div().px_3().pb_2().child(
                        Label::new(t!("library.empty.search_no_results").into_owned())
                            .text_xs()
                            .text_color(cx.theme().muted_foreground),
                    ),
                )
            })
    }
}

impl Cursor {
    pub(super) fn focused_entry_index(&self) -> Option<usize> {
        matches!(self.current(), Some(Target::Entry(_))).then_some(self.queue_index)
    }
}

impl Client {
    pub(in crate::app) fn queue_search_focused(&self, window: &Window, cx: &App) -> bool {
        self.queue_search
            .as_ref()
            .is_some_and(|search| search.input.focus_handle(cx).is_focused(window))
    }

    pub(in crate::app) fn open_queue_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.queue_collapsed = false;
        self.focus_queue();
        let search = self.queue_search.get_or_insert_with(|| {
            let input = cx.new(|cx| {
                InputState::new(window, cx).placeholder(t!("playback.queue.search").into_owned())
            });
            let events = cx.subscribe_in(
                &input,
                window,
                |client, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        client.refresh_queue_matches(cx);
                        if let Some(&index) = client
                            .queue_search
                            .as_ref()
                            .and_then(|search| search.matches.first())
                        {
                            client.select_entry(index, true);
                        }
                        client.queue_region.update(cx, |_, cx| cx.notify());
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => {
                        let Some(search) = &client.queue_search else {
                            return;
                        };
                        if !search.input.read(cx).value().trim().is_empty() {
                            let index = client
                                .cursor
                                .focused_entry_index()
                                .filter(|index| search.matches.binary_search(index).is_ok())
                                .or_else(|| search.matches.first().copied());
                            let Some(index) = index else { return };
                            client.select_entry(index, true);
                        } else if client.cursor.focused_entry_index().is_none() {
                            client.select_entry(0, true);
                        }
                        client.focus.focus(window, cx);
                        client.focus_queue();
                        cx.notify();
                    }
                    _ => {}
                },
            );
            QueueSearch {
                input,
                matches: Vec::new(),
                _events: events,
            }
        });
        search.input.focus_handle(cx).focus(window, cx);
        self.queue_region.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    pub(in crate::app) fn close_queue_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.queue_search = None;
        self.focus.focus(window, cx);
        self.focus_queue();
        self.queue_region.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    pub(in crate::app) fn refresh_queue_matches(&mut self, cx: &App) {
        if let Some(search) = self.queue_search.as_mut() {
            search.matches = find_matches(&self.playback.queue, &search.input.read(cx).value());
        }
    }
}
