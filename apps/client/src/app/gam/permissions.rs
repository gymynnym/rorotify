use crate::appearance::ui_size;
use gpui::{
    AnyElement, App, AppContext, Entity, FontWeight, SharedString, Window, div, prelude::*,
};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme, Icon, IndexPath, Sizable,
        button::{Button, ButtonVariants},
        combobox::{Caret, Combobox, ComboboxState},
        h_flex,
        searchable_list::{SearchableListDelegate, SearchableListItem},
        tag::Tag,
    },
};
use rorotify_gam::state::Permissions;
use rust_i18n::t;

const MAX_VISIBLE_TAGS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum PermissionGroup {
    Queue,
    Playback,
}

impl PermissionGroup {
    const ALL: [Self; 2] = [Self::Queue, Self::Playback];

    fn label(self) -> SharedString {
        match self {
            Self::Queue => t!("gam.participants.group_queue"),
            Self::Playback => t!("gam.participants.group_playback"),
        }
        .into_owned()
        .into()
    }

    fn icon(self) -> IconName {
        match self {
            Self::Queue => IconName::ListMusic,
            Self::Playback => IconName::CirclePlay,
        }
    }

    fn keys(self) -> &'static [PermissionKey] {
        match self {
            Self::Queue => &[
                PermissionKey::Add,
                PermissionKey::Remove,
                PermissionKey::Reorder,
                PermissionKey::Shuffle,
            ],
            Self::Playback => &[
                PermissionKey::Play,
                PermissionKey::Pause,
                PermissionKey::Skip,
                PermissionKey::Seek,
                PermissionKey::Repeat,
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum PermissionKey {
    Add,
    Remove,
    Reorder,
    Shuffle,
    Play,
    Pause,
    Skip,
    Seek,
    Repeat,
}

impl PermissionKey {
    pub(in crate::app) const ALL: [Self; 9] = [
        Self::Add,
        Self::Remove,
        Self::Reorder,
        Self::Shuffle,
        Self::Play,
        Self::Pause,
        Self::Skip,
        Self::Seek,
        Self::Repeat,
    ];

    pub(in crate::app) fn label(self) -> SharedString {
        match self {
            Self::Add => t!("gam.participants.perm_add"),
            Self::Remove => t!("gam.participants.perm_remove"),
            Self::Reorder => t!("gam.participants.perm_reorder"),
            Self::Shuffle => t!("gam.participants.perm_shuffle"),
            Self::Play => t!("gam.participants.perm_play"),
            Self::Pause => t!("gam.participants.perm_pause"),
            Self::Skip => t!("gam.participants.perm_skip"),
            Self::Seek => t!("gam.participants.perm_seek"),
            Self::Repeat => t!("gam.participants.perm_repeat"),
        }
        .into_owned()
        .into()
    }

    pub(in crate::app) fn icon(self) -> IconName {
        match self {
            Self::Add => IconName::ListPlus,
            Self::Remove => IconName::ListMinus,
            Self::Reorder => IconName::ArrowUpDown,
            Self::Shuffle => IconName::Shuffle,
            Self::Play => IconName::Play,
            Self::Pause => IconName::Pause,
            Self::Skip => IconName::SkipForward,
            Self::Seek => IconName::FastForward,
            Self::Repeat => IconName::Repeat,
        }
    }

    pub(in crate::app) fn enabled_in(self, permissions: Permissions) -> bool {
        match self {
            Self::Add => permissions.add,
            Self::Remove => permissions.remove,
            Self::Reorder => permissions.reorder,
            Self::Shuffle => permissions.shuffle,
            Self::Play => permissions.play,
            Self::Pause => permissions.pause,
            Self::Skip => permissions.skip,
            Self::Seek => permissions.seek,
            Self::Repeat => permissions.repeat,
        }
    }
}

#[derive(Clone)]
pub(in crate::app) struct PermissionItem {
    key: PermissionKey,
    label: SharedString,
}

impl SearchableListItem for PermissionItem {
    type Value = PermissionKey;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn render(&self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        h_flex()
            .items_center()
            .gap_2()
            .child(
                Icon::new(self.key.icon())
                    .xsmall()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(self.label.clone())
    }

    fn value(&self) -> &Self::Value {
        &self.key
    }
}

#[derive(Clone)]
struct PermissionSection {
    group: PermissionGroup,
    title: SharedString,
    items: Vec<PermissionItem>,
}

#[derive(Clone)]
pub(in crate::app) struct PermissionList {
    sections: Vec<PermissionSection>,
}

impl SearchableListDelegate for PermissionList {
    type Item = PermissionItem;

    fn sections_count(&self, _: &App) -> usize {
        self.sections.len()
    }

    fn items_count(&self, section: usize) -> usize {
        self.sections
            .get(section)
            .map_or(0, |group| group.items.len())
    }

    fn item(&self, ix: IndexPath) -> Option<&Self::Item> {
        self.sections
            .get(ix.section)
            .and_then(|group| group.items.get(ix.row))
    }

    fn position<V>(&self, value: &V) -> Option<IndexPath>
    where
        Self::Item: SearchableListItem<Value = V>,
        V: PartialEq,
    {
        for (section, group) in self.sections.iter().enumerate() {
            if let Some(row) = group.items.iter().position(|item| item.value() == value) {
                return Some(IndexPath::default().section(section).row(row));
            }
        }
        None
    }

    fn render_section_header(
        &self,
        section: usize,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let group = self.sections.get(section)?;
        Some(
            h_flex()
                .w_full()
                .items_center()
                .gap_1p5()
                .px_2()
                .py_1()
                .when(section > 0, |row| {
                    row.mt_1()
                        .pt_1p5()
                        .border_t_1()
                        .border_color(cx.theme().border)
                })
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().muted_foreground)
                .child(Icon::new(group.group.icon()).xsmall())
                .child(group.title.clone())
                .into_any_element(),
        )
    }
}

pub(in crate::app) type PermissionsCombobox = ComboboxState<PermissionList>;

pub(in crate::app) fn items() -> PermissionList {
    PermissionList {
        sections: PermissionGroup::ALL
            .into_iter()
            .map(|group| PermissionSection {
                group,
                title: group.label(),
                items: group
                    .keys()
                    .iter()
                    .copied()
                    .map(|key| PermissionItem {
                        key,
                        label: key.label(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

pub(in crate::app) fn selected_indices(permissions: Permissions) -> Vec<IndexPath> {
    PermissionGroup::ALL
        .into_iter()
        .enumerate()
        .flat_map(|(section, group)| {
            group
                .keys()
                .iter()
                .copied()
                .enumerate()
                .filter_map(move |(row, key)| {
                    key.enabled_in(permissions)
                        .then_some(IndexPath::default().section(section).row(row))
                })
        })
        .collect()
}

pub(in crate::app) fn selected_keys(permissions: Permissions) -> Vec<PermissionKey> {
    PermissionKey::ALL
        .into_iter()
        .filter(|key| key.enabled_in(permissions))
        .collect()
}

pub(in crate::app) fn from_keys(keys: &[PermissionKey]) -> Permissions {
    let mut permissions = Permissions::none();
    for key in keys {
        match key {
            PermissionKey::Add => permissions.add = true,
            PermissionKey::Remove => permissions.remove = true,
            PermissionKey::Reorder => permissions.reorder = true,
            PermissionKey::Shuffle => permissions.shuffle = true,
            PermissionKey::Play => permissions.play = true,
            PermissionKey::Pause => permissions.pause = true,
            PermissionKey::Skip => permissions.skip = true,
            PermissionKey::Seek => permissions.seek = true,
            PermissionKey::Repeat => permissions.repeat = true,
        }
    }
    permissions
}

pub(in crate::app) fn create_combobox(
    permissions: Permissions,
    window: &mut Window,
    cx: &mut App,
) -> Entity<PermissionsCombobox> {
    cx.new(|cx| {
        ComboboxState::new(items(), selected_indices(permissions), window, cx)
            .multiple(true)
            .searchable(false)
    })
}

pub(in crate::app) fn render_combobox(
    state: &Entity<PermissionsCombobox>,
    disabled: bool,
) -> Combobox<PermissionList> {
    let combobox_state = state.clone();
    Combobox::new(state)
        .small()
        .h_auto()
        .min_h(ui_size(30.))
        .py_0p5()
        .disabled(disabled)
        .placeholder(t!("gam.participants.no_permissions").into_owned())
        .render_trigger(move |trigger, _window, cx| {
            let selection = trigger.selection();
            let overflow = selection.len().saturating_sub(MAX_VISIBLE_TAGS);
            let combobox_state = combobox_state.clone();
            let content = if selection.is_empty() {
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(cx.theme().muted_foreground)
                    .child(trigger.placeholder().cloned().unwrap_or_default())
                    .into_any_element()
            } else {
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .items_center()
                    .gap_1()
                    .children(selection.iter().take(MAX_VISIBLE_TAGS).map(|(_, item)| {
                        Tag::secondary().small().flex_shrink_0().child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .child(Icon::new(item.key.icon()).xsmall())
                                .child(item.title()),
                        )
                    }))
                    .when(overflow > 0, |this| {
                        this.child(
                            Tag::secondary()
                                .outline()
                                .small()
                                .flex_shrink_0()
                                .child(format!("+{overflow}")),
                        )
                    })
                    .into_any_element()
            };

            h_flex()
                .w_full()
                .min_w_0()
                .items_center()
                .justify_between()
                .gap_1()
                .child(content)
                .child(
                    h_flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap_1()
                        .when(!trigger.is_disabled() && !selection.is_empty(), |this| {
                            let combobox_state = combobox_state.clone();
                            this.child(
                                Button::new(("clear-permissions", combobox_state.entity_id()))
                                    .icon(Icon::new(IconName::X))
                                    .accessibility_label(
                                        t!("gam.participants.clear_permissions").into_owned(),
                                    )
                                    .text()
                                    .xsmall()
                                    .tab_stop(false)
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        combobox_state
                                            .update(cx, |state, cx| state.clear_selection(cx));
                                    }),
                            )
                        })
                        .child(Caret::new(trigger.size()).text_color(cx.theme().muted_foreground)),
                )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_permissions_through_combobox_keys() {
        let samples = [
            Permissions::default(),
            Permissions::all(),
            from_keys(&[]),
            Permissions {
                add: false,
                remove: true,
                reorder: false,
                shuffle: true,
                play: true,
                pause: false,
                skip: true,
                seek: false,
                repeat: true,
            },
        ];
        for permissions in samples {
            assert_eq!(from_keys(&selected_keys(permissions)), permissions);
        }
    }

    #[test]
    fn groups_queue_and_playback_permissions_with_sectioned_indices() {
        let list = items();
        assert_eq!(list.items_count(0), 4);
        assert_eq!(list.items_count(1), 5);

        let sample = Permissions {
            add: true,
            remove: false,
            reorder: false,
            shuffle: true,
            play: true,
            pause: false,
            skip: false,
            seek: false,
            repeat: true,
        };
        let indices = selected_indices(sample);
        assert_eq!(
            indices,
            vec![
                IndexPath::default().section(0).row(0),
                IndexPath::default().section(0).row(3),
                IndexPath::default().section(1).row(0),
                IndexPath::default().section(1).row(4),
            ]
        );
        for key in selected_keys(sample) {
            let path = list.position(&key).unwrap();
            assert_eq!(list.item(path).unwrap().key, key);
            assert!(indices.contains(&path));
        }
    }
}
