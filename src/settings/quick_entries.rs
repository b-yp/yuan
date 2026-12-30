//! 「快捷入口」设置页面：拖放、粘贴或输入路径与链接，以及内联重命名/删除。

use nsh_base::{button, input, theme};
use nsh_core::prelude::*;

use crate::quick_entries::{self, AddResult, QuickEntry, QuickEntryKind};
use crate::ui::{edit_icon, file_icon, folder_icon, link_icon, settings_card, trash_icon, upload_icon};

/// 「快捷入口」设置页面内容：支持拖入文件/文件夹、粘贴或输入链接，以及名称管理。
pub(super) fn quick_entries_page(entries: Signal<Vec<QuickEntry>>) -> impl IntoElement {
    let dragging_over = signal(false);
    let manual_input = signal(String::new());
    let editing_id = signal(None::<String>);
    let editing_name = signal(String::new());
    let status_message = signal(None::<(String, bool)>);

    let set_feedback = move |result: AddResult, empty_hint: &str| {
        if result.added > 0 {
            let mut msg = format!("已添加 {} 项", result.added);
            if result.skipped > 0 {
                msg.push_str(&format!("，跳过 {} 项重复", result.skipped));
            }
            if result.invalid > 0 {
                msg.push_str(&format!("，{} 项无效", result.invalid));
            }
            status_message.set(Some((msg, false)));
        } else if result.skipped > 0 {
            status_message.set(Some(("目标已存在，已跳过重复项".to_owned(), false)));
        } else if result.invalid > 0 {
            status_message.set(Some((
                "未识别到有效的文件路径或 http(s) 链接".to_owned(),
                true,
            )));
        } else {
            status_message.set(Some((empty_hint.to_owned(), true)));
        }
    };

    let paste_from_clipboard = move || {
        spawn(async move {
            let clip = clipboard_text().await;
            let trimmed = clip.trim();
            if trimmed.is_empty() {
                status_message.set(Some(("剪贴板为空，请先复制链接或路径".to_owned(), true)));
                return;
            }
            let result = quick_entries::add_from_text(entries, trimmed);
            set_feedback(result, "未识别到有效的链接或路径");
        });
    };

    let pick_folders = move || {
        spawn(async move {
            if let Ok(paths) = file_dialog().open_folders().await
                && !paths.is_empty()
            {
                let result = quick_entries::add_paths(entries, paths);
                set_feedback(result, "未选择有效文件夹");
            }
        });
    };

    let pick_files = move || {
        spawn(async move {
            if let Ok(paths) = file_dialog().open_files().await
                && !paths.is_empty()
            {
                let result = quick_entries::add_paths(entries, paths);
                set_feedback(result, "未选择有效文件");
            }
        });
    };

    let submit_manual_input = move |raw: &str| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return;
        }
        let result = quick_entries::add_from_text(entries, trimmed);
        if result.added > 0 || result.skipped > 0 {
            manual_input.set(String::new());
        }
        set_feedback(result, "请输入有效的 http(s) 链接或本地路径");
    };

    // 页面内按下 Ctrl+V / Cmd+V 时，若未处于重命名或输入框编辑态，则直接读取剪贴板添加。
    on_key("mod+v", move |_| {
        if editing_id.get_untracked().is_some() {
            return;
        }
        if !manual_input.with_untracked(|v| v.is_empty()) {
            return;
        }
        paste_from_clipboard();
    });

    let picker_btn = |label: &'static str, on_press: Box<dyn Fn() + 'static>| {
        button()
            .on_press(move || on_press())
            .accessibility_label(label)
            .h(px(32.0))
            .px_2p5()
            .rounded(px(6.0))
            .bg(move || theme().card)
            .border_1()
            .border_color(move || theme().border)
            .items_center()
            .justify_center()
            .transition_colors()
            .transition_transform()
            .hover(|s| s.bg(move || theme().accent.opacity(0.6)))
            .active(|s| s.scale(0.97).opacity(0.85))
            .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
            .child(
                text(label)
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || theme().foreground),
            )
    };

    // 独立的虚线拖拽框：保留足够留白，仅承载图标与核心拖放/粘贴提示。
    let drop_zone = view()
        .w_full()
        .py_6()
        .px_6()
        .rounded(px(12.0))
        .border_1()
        .border_dashed()
        .border_color(move || {
            if dragging_over.get() {
                theme().primary
            } else {
                theme().border
            }
        })
        .bg(move || {
            if dragging_over.get() {
                theme().primary.opacity(0.08)
            } else {
                theme().muted.opacity(0.25)
            }
        })
        .flex_col()
        .items_center()
        .gap_2p5()
        .transition_colors()
        .child(
            view()
                .size(px(36.0))
                .rounded(px(10.0))
                .bg(move || {
                    if dragging_over.get() {
                        theme().primary.opacity(0.16)
                    } else {
                        theme().background.opacity(0.9)
                    }
                })
                .border_1()
                .border_color(move || {
                    if dragging_over.get() {
                        theme().primary.opacity(0.35)
                    } else {
                        theme().border
                    }
                })
                .items_center()
                .justify_center()
                .child(upload_icon()),
        )
        .child(
            view()
                .flex_col()
                .items_center()
                .gap_1()
                .child(
                    text(move || {
                        if dragging_over.get() {
                            SharedString::from("松开鼠标即可添加")
                        } else {
                            SharedString::from("将文件或文件夹拖放到此处")
                        }
                    })
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || {
                        if dragging_over.get() {
                            theme().primary
                        } else {
                            theme().foreground
                        }
                    }),
                )
                .child(
                    text("或按 Ctrl/Cmd + V 直接粘贴链接")
                        .text_xs()
                        .text_color(move || theme().muted_foreground),
                ),
        );

    let quick_bar = view()
        .w_full()
        .flex_row()
        .items_center()
        .gap_1p5()
        .child(
            input()
                .flex_1()
                .h(px(32.0))
                .px_2p5()
                .rounded(px(6.0))
                .bg(move || theme().card)
                .border_1()
                .border_color(move || theme().border)
                .placeholder("输入或粘贴链接 / 路径，回车添加...")
                .placeholder_color(|| color(theme().muted_foreground))
                .caret_color(|| color(theme().primary))
                .submit_behavior(SubmitBehavior::Submit)
                .value(manual_input)
                .on_change(move |value: &str| {
                    manual_input.set(value.to_owned());
                })
                .on_submit(move |value: &str| {
                    submit_manual_input(value);
                })
                .text_size(px(12.0))
                .text_color(move || theme().foreground),
        )
        .child(
            button()
                .on_press(move || {
                    let val = manual_input.get_untracked();
                    submit_manual_input(&val);
                })
                .accessibility_label("添加入口")
                .h(px(32.0))
                .px_3()
                .rounded(px(6.0))
                .bg(move || theme().primary)
                .items_center()
                .justify_center()
                .transition_colors()
                .transition_transform()
                .hover(|s| s.opacity(0.9))
                .active(|s| s.scale(0.97).opacity(0.85))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
                .child(
                    text("添加")
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().primary_foreground),
                ),
        )
        .child(picker_btn("文件夹", Box::new(pick_folders)))
        .child(picker_btn("文件", Box::new(pick_files)));

    let add_section = view()
        .w_full()
        .flex_col()
        .gap_2p5()
        .child(drop_zone)
        .child(quick_bar)
        .child(when(
            move || status_message.get().is_some(),
            move || {
                text(move || {
                    status_message
                        .get()
                        .map(|(msg, _)| SharedString::from(msg))
                        .unwrap_or_default()
                })
                .px_1()
                .text_xs()
                .text_color(move || {
                    let is_err = status_message.get().is_some_and(|(_, err)| err);
                    if is_err {
                        theme().destructive
                    } else {
                        theme().muted_foreground
                    }
                })
            },
        ));

    let list_section = view()
        .w_full()
        .flex_col()
        .gap_2()
        .child(
            view()
                .w_full()
                .px_1()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text("已添加")
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().muted_foreground),
                )
                .child(
                    text(move || {
                        let count = entries.with(Vec::len);
                        if count == 0 {
                            SharedString::from("")
                        } else {
                            SharedString::from(format!("{count} 项"))
                        }
                    })
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
                ),
        )
        .child(dynamic(move || {
            let items = entries.get();
            if items.is_empty() {
                return view()
                    .w_full()
                    .py_6()
                    .items_center()
                    .justify_center()
                    .child(
                        text("暂无快捷入口，拖入文件或粘贴链接即可开始")
                            .text_xs()
                            .text_color(move || theme().muted_foreground),
                    )
                    .into_element();
            }

            let total = items.len();
            let rows = items
                .into_iter()
                .enumerate()
                .map(|(idx, item)| {
                    let has_divider = idx + 1 < total;
                    quick_entry_row(entries, item, editing_id, editing_name, has_divider)
                        .into_element()
                })
                .collect::<Vec<_>>();
            settings_card(rows).into_element()
        }));

    view()
        .w_full()
        .flex_col()
        .gap_5()
        .on_file_drag_enter(move || {
            dragging_over.set(true);
        })
        .on_file_drag_leave(move || {
            dragging_over.set(false);
        })
        .on_file_drop(move |event: &nsh_core::element::FileDropEvent| {
            dragging_over.set(false);
            let result = quick_entries::add_dropped_uris(entries, &event.uris);
            set_feedback(result, "未检测到有效的文件或文件夹");
        })
        .child(add_section)
        .child(list_section)
}

/// 单条快捷入口设置行，支持内联重命名与删除。
fn quick_entry_row(
    entries: Signal<Vec<QuickEntry>>,
    item: QuickEntry,
    editing_id: Signal<Option<String>>,
    editing_name: Signal<String>,
    has_divider: bool,
) -> impl IntoElement {
    let entry_id = item.id.clone();
    let entry_id_view = item.id.clone();
    let entry_id_edit = item.id.clone();
    let entry_id_input = item.id.clone();
    let entry_id_save = item.id.clone();
    let entry_id_blur = item.id.clone();
    let entry_id_delete = item.id.clone();
    let initial_name = item.name.clone();
    let display_name = item.name.clone();
    let kind_label = item.kind.label();
    let target_text = item.target.clone();
    let kind = item.kind;

    let icon_badge = view()
        .size(px(32.0))
        .rounded(px(8.0))
        .bg(move || match kind {
            QuickEntryKind::Folder | QuickEntryKind::Link => theme().primary.opacity(0.12),
            QuickEntryKind::File => theme().muted.opacity(0.8),
        })
        .items_center()
        .justify_center()
        .child(match kind {
            QuickEntryKind::Folder => folder_icon(16.0).into_element(),
            QuickEntryKind::File => file_icon(16.0).into_element(),
            QuickEntryKind::Link => link_icon(16.0).into_element(),
        });

    let name_block = view()
        .flex_1()
        .min_w(px(0.0))
        .flex_col()
        .gap_0p5()
        .child(when(
            move || editing_id.with(|current| current.as_deref() == Some(entry_id.as_str())),
            move || {
                let save_id = entry_id_save.clone();
                let blur_id = entry_id_blur.clone();
                input()
                    .auto_focus(true)
                    .h(px(26.0))
                    .px_2()
                    .rounded(px(5.0))
                    .bg(move || theme().background)
                    .border_1()
                    .border_color(move || theme().primary)
                    .caret_color(|| color(theme().primary))
                    .submit_behavior(SubmitBehavior::Submit)
                    .value(editing_name)
                    .on_change(move |v: &str| editing_name.set(v.to_owned()))
                    .on_submit(move |v: &str| {
                        quick_entries::rename_entry(entries, &save_id, v);
                        editing_id.set(None);
                    })
                    .on_blur(move || {
                        if editing_id.with_untracked(|c| c.as_deref() == Some(blur_id.as_str())) {
                            let draft = editing_name.get_untracked();
                            quick_entries::rename_entry(entries, &blur_id, &draft);
                            editing_id.set(None);
                        }
                    })
                    .on_key_press(move |key: &str| {
                        if key == "Escape" {
                            editing_id.set(None);
                        }
                    })
                    .text_size(px(13.0))
                    .text_color(move || theme().foreground)
            },
        ))
        .child(when(
            move || editing_id.with(|current| current.as_deref() != Some(entry_id_view.as_str())),
            move || {
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .min_w(px(0.0))
                    .child(
                        text(display_name.clone())
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .number_of_lines(1)
                            .text_color(move || theme().foreground),
                    )
                    .child(
                        view()
                            .px_1p5()
                            .py_0p5()
                            .rounded(px(4.0))
                            .bg(move || theme().muted.opacity(0.85))
                            .child(
                                text(kind_label)
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || theme().muted_foreground),
                            ),
                    )
            },
        ))
        .child(
            text(target_text)
                .text_xs()
                .number_of_lines(1)
                .text_color(move || theme().muted_foreground),
        );

    let actions = view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            button()
                .on_press(move || {
                    let is_same = editing_id
                        .with_untracked(|c| c.as_deref() == Some(entry_id_edit.as_str()));
                    if is_same {
                        let draft = editing_name.get_untracked();
                        quick_entries::rename_entry(entries, &entry_id_input, &draft);
                        editing_id.set(None);
                    } else {
                        editing_name.set(initial_name.clone());
                        editing_id.set(Some(entry_id_edit.clone()));
                    }
                })
                .accessibility_label("重命名")
                .size(px(28.0))
                .rounded(px(6.0))
                .items_center()
                .justify_center()
                .transition_colors()
                .hover(|s| s.bg(move || theme().accent.opacity(0.6)))
                .active(|s| s.opacity(0.8))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
                .child(edit_icon()),
        )
        .child(
            button()
                .on_press(move || {
                    if editing_id
                        .with_untracked(|c| c.as_deref() == Some(entry_id_delete.as_str()))
                    {
                        editing_id.set(None);
                    }
                    quick_entries::remove_entry(entries, &entry_id_delete);
                })
                .accessibility_label("删除入口")
                .size(px(28.0))
                .rounded(px(6.0))
                .items_center()
                .justify_center()
                .transition_colors()
                .hover(|s| s.bg(move || theme().destructive.opacity(0.15)))
                .active(|s| s.opacity(0.8))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
                .child(trash_icon()),
        );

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
        .child(name_block)
        .child(actions)
}
