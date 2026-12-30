//! 「快捷键」设置页面：统一管理所有应用、快捷入口、扩展与指令的全局快捷键与别名。

use nsh_base::{button, input, theme, tooltip};
use nsh_core::prelude::*;

use crate::apps::{self, AppEntry, EntryKind};
use crate::bindings::{self, EntryBindings};
use crate::quick_entries;
use crate::ui::{
    app_icon, clearable_shortcut_recorder, command_icon, extension_icon, file_icon, folder_icon,
    link_icon, section_title,
};

use super::GeneralSettingsState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShortcutFilter {
    All,
    Extensions,
    Commands,
    QuickEntries,
    Apps,
}

impl ShortcutFilter {
    const ALL: &'static [ShortcutFilter] = &[
        ShortcutFilter::All,
        ShortcutFilter::Extensions,
        ShortcutFilter::Commands,
        ShortcutFilter::QuickEntries,
        ShortcutFilter::Apps,
    ];

    const fn label(self) -> &'static str {
        match self {
            ShortcutFilter::All => "全部",
            ShortcutFilter::Extensions => "扩展",
            ShortcutFilter::Commands => "指令",
            ShortcutFilter::QuickEntries => "快捷入口",
            ShortcutFilter::Apps => "应用",
        }
    }

    fn matches(self, kind: EntryKind) -> bool {
        match self {
            ShortcutFilter::All => true,
            ShortcutFilter::Extensions => kind == EntryKind::Extension,
            ShortcutFilter::Commands => kind == EntryKind::Command,
            ShortcutFilter::QuickEntries => {
                matches!(kind, EntryKind::Folder | EntryKind::File | EntryKind::Link)
            }
            ShortcutFilter::Apps => kind == EntryKind::App,
        }
    }
}

/// 「快捷键」设置页面内容：统一管理所有应用、快捷入口、扩展与指令的全局快捷键与别名。
pub(super) fn shortcuts_page<F1, F2>(
    state: GeneralSettingsState,
    on_update_entry_hotkey: F1,
    on_clear_entry_hotkey: F2,
) -> impl IntoElement
where
    F1: Fn(String, String) + Copy + 'static,
    F2: Fn(String) + Copy + 'static,
{
    let filter_query = signal(String::new());
    let active_filter = signal(ShortcutFilter::All);
    let only_bound = signal(false);
    let editing_alias_id = signal(None::<String>);
    let editing_alias_text = signal(String::new());
    let recording_entry_id = signal(None::<String>);

    let visible_entries = computed(move || {
        let query = filter_query.get();
        let filter = active_filter.get();
        let bound_only = only_bound.get();

        let mut combined = state.command_entries.get();
        combined.extend(
            state
                .quick_entries
                .with(|items| quick_entries::to_app_entries(items)),
        );
        state
            .all_apps
            .with(|apps| combined.extend(apps.iter().cloned()));

        let filtered = state
            .entry_bindings
            .with(|map| apps::filter_apps_with_bindings(&combined, &query, map));

        let mut matched: Vec<AppEntry> = state.entry_bindings.with(|map| {
            filtered
                .into_iter()
                .filter(|item| {
                    let has_binding = map.get(item.id.as_ref()).is_some();
                    filter.matches(item.kind) && (!bound_only || has_binding)
                })
                .collect()
        });

        // 未输入关键词时，将已绑定条目和扩展/指令/快捷入口排在前面。
        if query.trim().is_empty() {
            state.entry_bindings.with(|map| {
                matched.sort_by_key(|item| {
                    let has_binding = map.get(item.id.as_ref()).is_some();
                    let kind_rank = match item.kind {
                        EntryKind::Extension | EntryKind::Command => 0u8,
                        EntryKind::Folder | EntryKind::File | EntryKind::Link => 1u8,
                        EntryKind::App => 2u8,
                    };
                    (if has_binding { 0u8 } else { 1u8 }, kind_rank)
                });
            });
        }

        matched
    });

    let toolbar = view()
        .w_full()
        .flex_col()
        .gap_2p5()
        .child(
            input()
                .value(filter_query)
                .placeholder("搜索应用、扩展、指令或别名…")
                .h(px(34.0))
                .px_3()
                .rounded(px(8.0))
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().card)
                .text_sm()
                .text_color(move || theme().foreground)
                .on_change(move |value: &str| {
                    filter_query.set(value.to_owned());
                }),
        )
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap_1p5()
                        .children(ShortcutFilter::ALL.iter().copied().map(move |filter| {
                            button()
                                .h(px(26.0))
                                .px_2()
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(move || {
                                    if active_filter.get() == filter {
                                        theme().primary
                                    } else {
                                        theme().border
                                    }
                                })
                                .bg(move || {
                                    if active_filter.get() == filter {
                                        theme().primary.opacity(0.12)
                                    } else {
                                        theme().card
                                    }
                                })
                                .items_center()
                                .justify_center()
                                .on_press(move || active_filter.set(filter))
                                .child(
                                    text(filter.label())
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(move || {
                                            if active_filter.get() == filter {
                                                theme().primary
                                            } else {
                                                theme().muted_foreground
                                            }
                                        }),
                                )
                        })),
                )
                .child(
                    button()
                        .flex_shrink_0()
                        .h(px(26.0))
                        .px_2p5()
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(move || {
                            if only_bound.get() {
                                theme().primary
                            } else {
                                theme().border
                            }
                        })
                        .bg(move || {
                            if only_bound.get() {
                                theme().primary.opacity(0.12)
                            } else {
                                theme().card
                            }
                        })
                        .items_center()
                        .justify_center()
                        .on_press(move || only_bound.update(|v| *v = !*v))
                        .child(
                            text("仅看已绑定")
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || {
                                    if only_bound.get() {
                                        theme().primary
                                    } else {
                                        theme().muted_foreground
                                    }
                                }),
                        ),
                ),
        );

    let empty_view = || {
        view()
            .w_full()
            .py_8()
            .items_center()
            .justify_center()
            .child(
                text("没有匹配的条目")
                    .text_sm()
                    .text_color(move || theme().muted_foreground),
            )
    };

    let list_card = view()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .bg(move || theme().card)
        .border_1()
        .border_color(move || theme().border)
        .rounded(px(10.0))
        .overflow_hidden()
        .child(
            list(
                move || visible_entries.with(Vec::len),
                move |at| {
                    let entry = visible_entries
                        .with_untracked(|items| items.get(at.index()).cloned())
                        .unwrap_or_else(|| AppEntry {
                            id: SharedString::default(),
                            name: SharedString::default(),
                            subtitle: SharedString::default(),
                            launch_target: String::new(),
                            keywords: Vec::new(),
                            icon: None,
                            kind: EntryKind::App,
                        });
                    let has_divider = at.index() + 1 < visible_entries.with_untracked(Vec::len);
                    shortcut_binding_row(
                        entry,
                        has_divider,
                        state.entry_bindings,
                        state.entry_hotkey_error,
                        editing_alias_id,
                        editing_alias_text,
                        recording_entry_id,
                        on_update_entry_hotkey,
                        on_clear_entry_hotkey,
                    )
                },
            )
            .keys(move || {
                visible_entries
                    .with(|items| items.iter().map(|a| a.id.clone()).collect::<Vec<_>>())
            })
            .estimated_item_size(px(56.0))
            .empty(empty_view())
            .flex_1(),
        );

    view()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .flex_col()
        .gap_4()
        .child(toolbar)
        .child(when(
            move || state.entry_hotkey_error.get().is_some(),
            move || {
                text(move || {
                    SharedString::from(state.entry_hotkey_error.get().unwrap_or_default())
                })
                .px_1()
                .text_xs()
                .text_color(move || theme().destructive)
            },
        ))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .flex_col()
                .gap_2()
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(section_title("快捷键与别名"))
                        .child(
                            text(move || {
                                let total = visible_entries.with(Vec::len);
                                SharedString::from(format!("共 {total} 项"))
                            })
                            .px_1()
                            .text_xs()
                            .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(list_card),
        )
}

#[allow(clippy::too_many_arguments)]
fn shortcut_binding_row<F1, F2>(
    entry: AppEntry,
    has_divider: bool,
    entry_bindings: Signal<EntryBindings>,
    hotkey_error: Signal<Option<String>>,
    editing_alias_id: Signal<Option<String>>,
    editing_alias_text: Signal<String>,
    recording_entry_id: Signal<Option<String>>,
    on_update_entry_hotkey: F1,
    on_clear_entry_hotkey: F2,
) -> impl IntoElement
where
    F1: Fn(String, String) + Copy + 'static,
    F2: Fn(String) + Copy + 'static,
{
    let entry_id = entry.id.to_string();
    let kind = entry.kind;

    let has_app_icon = entry.icon.is_some();
    let icon_badge = view()
        .flex_shrink_0()
        .size(px(30.0))
        .rounded(px(7.0))
        .style_when(
            move || !has_app_icon,
            |s| {
                s.bg(move || match kind {
                    EntryKind::Extension
                    | EntryKind::Command
                    | EntryKind::Folder
                    | EntryKind::Link => theme().primary.opacity(0.12),
                    EntryKind::App | EntryKind::File => theme().muted.opacity(0.8),
                })
            },
        )
        .items_center()
        .justify_center()
        .child(if let Some(src) = entry.icon.clone() {
            image(src)
                .size(px(28.0))
                .rounded(px(6.0))
                .object_fit(ResizeMode::Contain)
                .into_element()
        } else {
            match kind {
                EntryKind::App => app_icon().into_element(),
                EntryKind::Folder => folder_icon(15.0).into_element(),
                EntryKind::File => file_icon(15.0).into_element(),
                EntryKind::Link => link_icon(15.0).into_element(),
                EntryKind::Extension => extension_icon(15.0).into_element(),
                EntryKind::Command => command_icon(15.0).into_element(),
            }
        });

    let trimmed_subtitle = entry.subtitle.trim();
    let show_subtitle = !trimmed_subtitle.is_empty() && trimmed_subtitle != kind.label();

    let mut info_block = view()
        .flex_1()
        .min_w(px(0.0))
        .overflow_hidden()
        .flex_col()
        .gap_0p5()
        .child(
            view()
                .w_full()
                .min_w(px(0.0))
                .overflow_hidden()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(
                    text(entry.name.clone())
                        .min_w(px(0.0))
                        .flex_shrink(1.0)
                        .number_of_lines(1)
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground)
                        .truncate(),
                )
                .child(
                    view()
                        .flex_shrink_0()
                        .px_1p5()
                        .py_0p5()
                        .rounded(px(4.0))
                        .bg(move || theme().muted.opacity(0.75))
                        .child(
                            text(kind.label())
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                        ),
                ),
        );
    if show_subtitle {
        info_block = info_block.child(
            text(entry.subtitle.clone())
                .min_w(px(0.0))
                .number_of_lines(1)
                .text_xs()
                .text_color(move || theme().muted_foreground)
                .truncate(),
        );
    }

    let tooltip_text = if matches!(
        kind,
        EntryKind::Folder | EntryKind::File | EntryKind::Link
    ) && !entry.launch_target.trim().is_empty()
        && entry.launch_target.trim() != entry.name.as_ref().trim()
    {
        SharedString::from(format!("{}\n{}", entry.name, entry.launch_target))
    } else if show_subtitle {
        SharedString::from(format!("{}\n{}", entry.name, entry.subtitle))
    } else {
        entry.name.clone()
    };

    let info_block = info_block.tooltip(
        tooltip()
            .delay(250.0)
            .px_2p5()
            .py_1p5()
            .rounded(px(6.0))
            .bg(move || theme().popover)
            .border_1()
            .border_color(move || theme().border)
            .child(
                text(tooltip_text)
                    .text_xs()
                    .text_color(move || theme().foreground),
            ),
    );

    let id_for_alias_check = entry_id.clone();
    let id_for_alias_not_editing = entry_id.clone();
    let id_for_alias_open = entry_id.clone();
    let id_for_alias_save = entry_id.clone();
    let id_for_alias_read = entry_id.clone();
    let id_for_alias_label = entry_id.clone();

    let commit_alias = move |target_id: &str| {
        let raw = editing_alias_text.get_untracked();
        entry_bindings.update(|map| {
            map.set_alias(target_id, Some(raw));
            bindings::save_bindings(map);
        });
        editing_alias_id.set(None);
    };

    let alias_editor = view()
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .child(when(
            move || editing_alias_id.get().as_deref() == Some(id_for_alias_check.as_str()),
            move || {
                let save_id = id_for_alias_save.clone();
                let blur_id = id_for_alias_save.clone();
                input()
                    .auto_focus(true)
                    .value(editing_alias_text)
                    .placeholder("输入别名")
                    .w(px(72.0))
                    .h(px(28.0))
                    .px_2()
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(move || theme().primary)
                    .bg(move || theme().background)
                    .submit_behavior(SubmitBehavior::Submit)
                    .text_xs()
                    .text_color(move || theme().foreground)
                    .on_change(move |v: &str| editing_alias_text.set(v.to_owned()))
                    .on_submit(move |_: &str| commit_alias(&save_id))
                    .on_blur(move || commit_alias(&blur_id))
                    .on_key_press(move |key: &str| {
                        if key == "Escape" {
                            editing_alias_id.set(None);
                        }
                    })
            },
        ))
        .child(when(
            move || editing_alias_id.get().as_deref() != Some(id_for_alias_not_editing.as_str()),
            move || {
                let open_id = id_for_alias_open.clone();
                let read_id = id_for_alias_read.clone();
                let label_id = id_for_alias_label.clone();
                let color_id = id_for_alias_label.clone();
                let check_id = id_for_alias_label.clone();
                button()
                    .h(px(28.0))
                    .w(px(72.0))
                    .px_2()
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || {
                        let has_alias = entry_bindings
                            .with(|map| map.alias_of(&check_id).is_some());
                        if has_alias {
                            theme().primary.opacity(0.1)
                        } else {
                            theme().muted.opacity(0.4)
                        }
                    })
                    .items_center()
                    .justify_center()
                    .on_press(move || {
                        let current = entry_bindings
                            .with_untracked(|map| map.alias_of(&read_id).unwrap_or("").to_owned());
                        editing_alias_text.set(current);
                        editing_alias_id.set(Some(open_id.clone()));
                    })
                    .child(
                        text(move || {
                            let current = entry_bindings
                                .with(|map| map.alias_of(&label_id).map(str::to_owned));
                            match current {
                                Some(alias) => SharedString::from(format!("@{alias}")),
                                None => SharedString::from("+ 别名"),
                            }
                        })
                        .text_xs()
                        .text_color(move || {
                            let has_alias = entry_bindings
                                .with(|map| map.alias_of(&color_id).is_some());
                            if has_alias {
                                theme().primary
                            } else {
                                theme().muted_foreground
                            }
                        }),
                    )
            },
        ));

    let id_for_hotkey_signal = entry_id.clone();
    let hotkey_signal = signal(
        entry_bindings.with_untracked(|map| map.hotkey_of(&id_for_hotkey_signal).unwrap_or("").to_owned()),
    );
    let id_for_hotkey_sync = entry_id.clone();
    effect(move || {
        let latest = entry_bindings
            .with(|map| map.hotkey_of(&id_for_hotkey_sync).unwrap_or("").to_owned());
        hotkey_signal.set(latest);
    });

    let id_for_recording = entry_id.clone();
    let row_recording = signal(false);
    effect(move || {
        let is_active = recording_entry_id.get().as_deref() == Some(id_for_recording.as_str());
        if row_recording.get_untracked() != is_active {
            row_recording.set(is_active);
        }
    });
    let id_for_recording_set = entry_id.clone();
    effect(move || {
        let local_rec = row_recording.get();
        if local_rec {
            recording_entry_id.set(Some(id_for_recording_set.clone()));
        } else if recording_entry_id.get_untracked().as_deref() == Some(id_for_recording_set.as_str()) {
            recording_entry_id.set(None);
        }
    });

    let id_for_update = signal(entry_id.clone());
    let id_for_clear = signal(entry_id.clone());

    let hotkey_controls = view()
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .child(clearable_shortcut_recorder(
            hotkey_signal,
            row_recording,
            hotkey_error,
            move |new_shortcut| {
                on_update_entry_hotkey(id_for_update.get_untracked(), new_shortcut);
            },
            move || {
                on_clear_entry_hotkey(id_for_clear.get_untracked());
            },
        ));

    view()
        .w_full()
        .min_h(px(56.0))
        .px_4()
        .py_2p5()
        .flex_row()
        .items_center()
        .gap_3()
        .transition_colors()
        .hover(|s| s.bg(move || theme().accent.opacity(0.25)))
        .style_when(
            move || has_divider,
            |s| s.border_b_1().border_color(move || theme().border),
        )
        .child(icon_badge)
        .child(info_block)
        .child(alias_editor)
        .child(hotkey_controls)
}
