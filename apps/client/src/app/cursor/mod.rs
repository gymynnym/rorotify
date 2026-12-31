mod controller;
mod navigation;
mod reorder;

use super::{Client, Overlay};
use gpui::{
    App, BoxShadow, ClickEvent, Context, FocusHandle, KeyboardClickEvent, Styled, Window, px,
};
use gpui_kit::component::ActiveTheme;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::{Rc, Weak},
};

pub(super) use navigation::{advance, page_rows};
pub(super) use reorder::Reorder;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Section {
    Library,
    Main,
    Queue,
    Playback,
    Title,
    Status,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum Target {
    Home,
    Explore,
    Albums,
    Playlists,
    Saved(usize),
    RetryShelf,
    FoldLibrary,
    Back,
    Forward,
    CreatePlaylist,
    Search,
    Refresh,
    ViewMode,
    FoldQueue,
    CloseSearch,
    SearchKind(usize),
    ArtistSection(usize),
    PlayAll,
    AppendAll,
    ToggleAlbum,
    TogglePlaylist,
    EditPlaylist,
    DeletePlaylist,
    CancelLoad,
    Retry,
    Item(usize),
    Clear,
    Entry(u64),
    Artist,
    Album,
    LikeTrack,
    SaveAlbum,
    AddToPlaylist,
    Shuffle,
    Previous,
    Play,
    Next,
    Repeat,
    Seek,
    Volume,
    Gam,
    Settings,
    Devices,
}

impl Target {
    pub(super) fn section(self) -> Section {
        use Target::*;
        match self {
            Home | Explore | Albums | Playlists | Saved(_) | RetryShelf => Section::Library,
            Clear | Entry(_) => Section::Queue,
            Artist | Album | LikeTrack | SaveAlbum | AddToPlaylist | Shuffle | Previous | Play
            | Next | Repeat | Seek | Volume => Section::Playback,
            Gam | Settings => Section::Title,
            Devices | CancelLoad => Section::Status,
            _ => Section::Main,
        }
    }
}

pub(super) type Click = dyn Fn(&ClickEvent, &mut Window, &mut App);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Visual {
    Songs(usize),
    Queue {
        anchor: u64,
        pending: std::sync::Arc<[u64]>,
        gam: bool,
    },
}

pub(super) fn span(a: usize, b: usize) -> std::ops::RangeInclusive<usize> {
    a.min(b)..=a.max(b)
}

pub(super) struct Cursor {
    pub active: Option<Section>,
    last: [Option<Target>; 6],
    pub visual: Option<Visual>,
    pub moving: Option<Reorder>,
    pub queue_index: usize,
    pub gam: FocusHandle,
    pub devices: FocusHandle,
    controls: RefCell<BTreeMap<Target, Weak<Click>>>,
}

impl Cursor {
    pub fn new(cx: &mut Context<Client>) -> Self {
        Self {
            active: None,
            last: [None; 6],
            visual: None,
            moving: None,
            queue_index: 0,
            gam: cx.focus_handle(),
            devices: cx.focus_handle(),
            controls: RefCell::default(),
        }
    }

    pub fn register(&self, target: Target, handler: &Rc<Click>) {
        self.controls
            .borrow_mut()
            .insert(target, Rc::downgrade(handler));
    }

    pub fn controls(&self, section: Section) -> Vec<Target> {
        self.controls
            .borrow()
            .iter()
            .filter(|(target, handler)| target.section() == section && handler.strong_count() > 0)
            .map(|(&target, _)| target)
            .collect()
    }

    pub fn invoke(&self, target: Target, window: &mut Window, cx: &mut App) {
        if let Some(click) = self.controls.borrow().get(&target).and_then(Weak::upgrade) {
            window.defer(cx, move |window, cx| {
                click(
                    &ClickEvent::Keyboard(KeyboardClickEvent::default()),
                    window,
                    cx,
                );
            });
        }
    }

    pub fn remember(&mut self, target: Target) {
        let section = target.section();
        self.last[section as usize] = Some(target);
        self.active = Some(section);
    }

    pub fn dismiss(&mut self, target: Option<Target>) {
        if let Some(target) = target {
            self.last[target.section() as usize] = Some(target);
        }
        self.active = None;
        self.moving = None;
        self.visual = None;
    }

    pub fn clear_target(&mut self, section: Section) {
        self.active = Some(section);
        self.last[section as usize] = None;
    }

    pub fn replace_last(&mut self, section: Section, target: Option<Target>) {
        self.last[section as usize] = target;
    }

    pub fn last(&self, section: Section) -> Option<Target> {
        self.last[section as usize]
    }
    pub fn current(&self) -> Option<Target> {
        self.active.and_then(|section| self.last(section))
    }

    pub fn ring_shadow(cx: &App) -> BoxShadow {
        BoxShadow::new(px(0.), px(0.), cx.theme().ring.opacity(0.65))
            .spread_radius(px(2.))
            .inset()
    }

    pub fn cancel_song_selection(&mut self) {
        if matches!(self.visual, Some(Visual::Songs(_))) {
            self.visual = None;
        }
    }

    pub fn song_span(&self) -> Option<std::ops::RangeInclusive<usize>> {
        match (&self.visual, self.current()) {
            (Some(Visual::Songs(anchor)), Some(Target::Item(end))) => Some(span(*anchor, end)),
            _ => None,
        }
    }

    pub fn mark<E: Styled>(&self, target: Target, element: E, cx: &App) -> E {
        if self.current() == Some(target) {
            element.shadow(vec![Self::ring_shadow(cx)])
        } else {
            element
        }
    }
}

impl Client {
    pub(super) fn point(&mut self, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay != Overlay::None {
            return;
        }
        let visible = self.cursor.active.is_some();
        self.cursor
            .dismiss((target != Target::Refresh).then_some(target));
        self.focus.focus(window, cx);
        if visible {
            cx.notify();
        }
    }
}
