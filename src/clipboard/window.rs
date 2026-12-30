//! 剪贴板历史独立弹窗窗口（左列表 + 右预览，键盘优先）。

use std::rc::Rc;
use std::time::Duration;

use nsh_base::{button, input, theme};
use nsh_core::desktop::{WindowAttributes, WindowKind, WindowPosition};
use nsh_core::element::{ImageSrc, image};
use nsh_core::element::desktop::{WindowRef, current_window, window as app_window};
use nsh_core::prelude::*;

use crate::ui::{
    chevron_down_icon, copy_icon, file_icon, files_icon, folder_icon, pin_icon, search_icon,
    status_bar, trash_icon,
};

use super::ClipboardTab;
use super::file_preview::{FilePreviewData, load_file_preview, path_to_file_uri};
use super::preview::render_single_file_preview;
use super::rows::{action_icon_button, clipboard_row, filter_menu_item, section_header_row};
use super::store::{
    ClipboardItem, ClipboardKind, ClipboardStore, file_display_name, format_byte_size,
    format_relative_time, now_millis,
};
use super::time_section::{DisplayRow, TimeSection, local_day_index, local_utc_offset_ms};

/// 列表行双击判定时间窗口（毫秒）。
const DOUBLE_CLICK_MS: i64 = 380;

/// 构建独立剪贴板历史弹窗。
#[allow(clippy::too_many_arguments)]
pub fn clipboard_window(
    open: Signal<bool>,
    window_ref: Signal<Option<WindowRef>>,
    items: Signal<Vec<ClipboardItem>>,
    query: Signal<String>,
    selected_index: Signal<usize>,
    active_tab: Signal<ClipboardTab>,
    auto_paste: Signal<bool>,
    store: Option<ClipboardStore>,
    owner: Owner,
    on_close: Rc<dyn Fn()>,
    on_apply: Rc<dyn Fn(&ClipboardItem)>,
    on_toggle_pin: Rc<dyn Fn(i64)>,
    on_delete: Rc<dyn Fn(i64)>,
) -> impl IntoElement {
    let mut attrs = WindowAttributes::default();
    attrs.transparent = Some(true);

    app_window()
        .id("clipboard")
        .kind(WindowKind::Popup)
        .attributes(attrs)
        .default_size(size(px(760.0), px(480.0)))
        .default_position(WindowPosition::Center)
        .open(open)
        .on_open_change(move |change| {
            open.set(change.open);
            if !change.open {
                window_ref.set(None);
            }
        })
        .content(move || {
            let win = current_window();
            window_ref.set(Some(win.clone()));
            win.focus();
            clipboard_panel(
                open,
                items,
                query,
                selected_index,
                active_tab,
                auto_paste,
                store.clone(),
                owner,
                Rc::clone(&on_close),
                Rc::clone(&on_apply),
                Rc::clone(&on_toggle_pin),
                Rc::clone(&on_delete),
            )
        })
}

/// 剪贴板历史面板：搜索栏 + 虚拟化列表 + 右侧完整纯文本预览 + 底部状态栏。
#[allow(clippy::too_many_arguments)]
fn clipboard_panel(
    open: Signal<bool>,
    items: Signal<Vec<ClipboardItem>>,
    query: Signal<String>,
    selected_index: Signal<usize>,
    active_tab: Signal<ClipboardTab>,
    auto_paste: Signal<bool>,
    store: Option<ClipboardStore>,
    owner: Owner,
    on_close: Rc<dyn Fn()>,
    on_apply: Rc<dyn Fn(&ClipboardItem)>,
    on_toggle_pin: Rc<dyn Fn(i64)>,
    on_delete: Rc<dyn Fn(i64)>,
) -> impl IntoElement {
    let list_ref = element_ref();
    let preview_cache = signal(None::<(i64, String)>);
    let file_preview_cache = signal(None::<(i64, String, FilePreviewData)>);
    let filter_open = signal(false);
    let last_click = signal(None::<(i64, i64)>);

    let tab_counts = computed(move || {
        if !open.get() {
            return [0usize; 4];
        }
        items.with(|all| {
            let mut text_count = 0usize;
            let mut image_count = 0usize;
            let mut file_count = 0usize;
            for item in all {
                match item.kind {
                    ClipboardKind::Text => text_count += 1,
                    ClipboardKind::Image => image_count += 1,
                    ClipboardKind::Files => file_count += 1,
                }
            }
            [all.len(), text_count, image_count, file_count]
        })
    });

    // 仅返回匹配项在 `items` 中的下标；置顶项固定排在最前，各自保持原有时间倒序。
    let filtered_indices = computed(move || {
        if !open.get() {
            return Vec::new();
        }
        let tab = active_tab.get();
        let q = query.get();
        let trimmed = q.trim();
        let needle = (!trimmed.is_empty()).then(|| trimmed.to_lowercase());
        items.with(|all| {
            let mut pinned = Vec::new();
            let mut normal = Vec::new();
            for (idx, item) in all.iter().enumerate() {
                if !tab.matches(item) {
                    continue;
                }
                if let Some(ref needle) = needle {
                    let hit = item.preview_lower.contains(needle)
                        || (item.kind == ClipboardKind::Image
                            && ("image".contains(needle.as_str())
                                || "图片".contains(needle.as_str())
                                || item.meta.to_lowercase().contains(needle.as_str())))
                        || (item.kind == ClipboardKind::Files
                            && ("file".contains(needle.as_str())
                                || "folder".contains(needle.as_str())
                                || "文件".contains(needle.as_str())
                                || "文件夹".contains(needle.as_str())));
                    if !hit {
                        continue;
                    }
                }
                if item.pinned {
                    pinned.push(idx);
                } else {
                    normal.push(idx);
                }
            }
            pinned.extend(normal);
            pinned
        })
    });

    // 将筛选后的记录按置顶 + 本地自然日扁平化，插入普通（非吸顶）分区标题。
    let display_rows = computed(move || {
        let offset_ms = local_utc_offset_ms();
        let today_idx = local_day_index(now_millis(), offset_ms);
        filtered_indices.with(|indices| {
            items.with(|all| {
                let mut rows = Vec::with_capacity(indices.len() + 5);
                let mut current_section: Option<TimeSection> = None;
                for (logical_pos, &item_idx) in indices.iter().enumerate() {
                    let Some(item) = all.get(item_idx) else {
                        continue;
                    };
                    let section = if item.pinned {
                        TimeSection::Pinned
                    } else {
                        let days_ago = today_idx - local_day_index(item.updated_at, offset_ms);
                        TimeSection::from_days_ago(days_ago)
                    };
                    if current_section != Some(section) {
                        rows.push(DisplayRow::Header {
                            section,
                            first: current_section.is_none(),
                        });
                        current_section = Some(section);
                    }
                    rows.push(DisplayRow::Item(logical_pos));
                }
                rows
            })
        })
    });

    let active_item = computed(move || {
        filtered_indices.with(|indices| {
            if indices.is_empty() {
                return None;
            }
            let pos = selected_index.get().min(indices.len() - 1);
            let idx = indices[pos];
            items.with(|all| all.get(idx).cloned())
        })
    });

    let scroll_to_logical = move |logical_idx: usize, animated: bool| {
        let visual_idx = display_rows
            .with(|rows| {
                rows.iter()
                    .position(|r| matches!(r, DisplayRow::Item(pos) if *pos == logical_idx))
            })
            .unwrap_or(logical_idx);
        list_ref.scroll_to_index(visual_idx as u32, percentage(0.5), px(0.0), animated);
    };

    let move_selection = move |delta: isize| {
        let count = filtered_indices.with(Vec::len);
        if count == 0 {
            selected_index.set(0);
            return;
        }
        let current = selected_index.get_untracked().min(count - 1);
        let next = if delta < 0 {
            current.saturating_sub(delta.unsigned_abs())
        } else {
            (current + delta as usize).min(count - 1)
        };
        selected_index.set(next);
        scroll_to_logical(next, true);
    };

    let nav_options = KeyOptions {
        when: nsh_core::keymap::When::Always,
        repeat: true,
        for_focus: true,
        ..Default::default()
    };
    on_key_with("down", nav_options.clone(), move |_| move_selection(1));
    on_key_with("up", nav_options, move |_| move_selection(-1));

    let reset_to_default_selection = move || {
        let next = filtered_indices.with(|indices| {
            items.with(|all| {
                indices
                    .iter()
                    .position(|&idx| all.get(idx).is_some_and(|item| !item.pinned))
                    .unwrap_or(0)
            })
        });
        selected_index.set(next);
        if next > 0 {
            scroll_to_logical(next, false);
        }
    };

    // 窗口首次打开或重开时，若置顶项较多导致默认选中项在首屏外，等列表完成首次布局后将其居中滚入视野。
    // TODO: NSH 的 `list::initial_scroll_index` 目前写死贴顶（view_position=0.0），待支持自定义对齐或居中后再替换掉此处 16ms 延迟滚动。
    effect(move || {
        if !open.get() {
            return;
        }
        let target = selected_index.get_untracked();
        if target == 0 {
            return;
        }
        owner.run(|| {
            spawn(async move {
                timer(Duration::from_millis(16)).await;
                if open.get_untracked() && selected_index.get_untracked() == target {
                    scroll_to_logical(target, false);
                }
            });
        });
    });

    let toggle_tab = move || {
        let next = active_tab.get_untracked().next();
        active_tab.set(next);
        reset_to_default_selection();
    };
    let tab_options = KeyOptions {
        when: nsh_core::keymap::When::Always,
        repeat: false,
        for_focus: true,
        ..Default::default()
    };
    on_key_with("tab", tab_options, move |_| toggle_tab());

    let on_apply_submit = Rc::clone(&on_apply);
    let apply_selected = move || {
        if filter_open.get_untracked() {
            filter_open.set(false);
            return;
        }
        if let Some(item) = active_item.get_untracked() {
            on_apply_submit(&item);
        }
    };

    let backdrop_layer = view()
        .absolute()
        .inset_0()
        .rounded(px(12.0))
        .windows_backdrop(nsh_core::WindowsBackdrop::default());

    let filter_trigger = button()
        .on_press(move || {
            filter_open.set(!filter_open.get_untracked());
        })
        .h(px(28.0))
        .px_2p5()
        .rounded(px(7.0))
        .border_1()
        .border_color(move || theme().border)
        .bg(move || {
            if filter_open.get() || active_tab.get() != ClipboardTab::All {
                theme().accent.opacity(0.65)
            } else {
                theme().muted.opacity(0.65)
            }
        })
        .flex_row()
        .items_center()
        .gap_1p5()
        .transition_colors()
        .hover(|s| s.bg(move || theme().accent.opacity(0.75)))
        .active(|s| s.opacity(0.85))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(
            text(move || SharedString::from(active_tab.get().label()))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().foreground),
        )
        .child(chevron_down_icon(13.0));

    let on_close_input = Rc::clone(&on_close);
    let search_bar = view()
        .h(px(52.0))
        .px_4()
        .flex_row()
        .items_center()
        .gap_3()
        .child(search_icon())
        .child(
            input()
                .flex_1()
                .auto_focus(true)
                .placeholder(move || match active_tab.get() {
                    ClipboardTab::All => "搜索剪贴板历史...",
                    ClipboardTab::Text => "搜索文本记录...",
                    ClipboardTab::Image => "搜索图片记录...",
                    ClipboardTab::Files => "搜索文件记录...",
                })
                .placeholder_color(|| color(theme().muted_foreground))
                .caret_color(|| color(theme().primary))
                .submit_behavior(SubmitBehavior::Submit)
                .value(query)
                .on_change(move |value: &str| {
                    query.set(value.to_owned());
                    reset_to_default_selection();
                })
                .on_submit(move |_: &str| apply_selected())
                .on_key_press(move |key: &str| {
                    if key == "Escape" {
                        if filter_open.get_untracked() {
                            filter_open.set(false);
                        } else {
                            on_close_input();
                        }
                    }
                })
                .text_size(px(16.0))
                .text_color(move || theme().foreground)
                .w_full(),
        )
        .child(filter_trigger);

    let empty_list = move || {
        view()
            .flex_1()
            .py_8()
            .items_center()
            .justify_center()
            .child(
                text(move || {
                    if !query.with(|q| q.trim().is_empty()) {
                        SharedString::from("未找到匹配记录")
                    } else {
                        match active_tab.get() {
                            ClipboardTab::All => SharedString::from("暂无剪贴板记录"),
                            ClipboardTab::Text => SharedString::from("暂无文本记录"),
                            ClipboardTab::Image => SharedString::from("暂无图片记录"),
                            ClipboardTab::Files => SharedString::from("暂无文件记录"),
                        }
                    }
                })
                .text_sm()
                .text_color(move || theme().muted_foreground),
            )
    };

    let on_apply_list = Rc::clone(&on_apply);
    let list_pane = view()
        .w(px(300.0))
        .h_full()
        .p_2()
        .flex_col()
        .child(
            list(
                move || display_rows.with(Vec::len),
                move |at| {
                    let on_apply_row = Rc::clone(&on_apply_list);
                    let row_kind = computed(move || {
                        display_rows.with(|rows| rows.get(at.index()).copied())
                    });
                    let row_item = computed(move || {
                        let Some(DisplayRow::Item(logical_pos)) = row_kind.get() else {
                            return None;
                        };
                        filtered_indices.with(|indices| {
                            let idx = *indices.get(logical_pos)?;
                            items.with(|all| all.get(idx).cloned())
                        })
                    });
                    let is_header = move || {
                        matches!(row_kind.get(), Some(DisplayRow::Header { .. }))
                    };
                    let is_item = move || {
                        matches!(row_kind.get(), Some(DisplayRow::Item(_)))
                    };
                    let is_selected = move || {
                        matches!(
                            row_kind.get(),
                            Some(DisplayRow::Item(logical_pos))
                                if selected_index.get() == logical_pos
                        )
                    };

                    view()
                        .w_full()
                        .child(when(is_header, move || section_header_row(row_kind)))
                        .child(when(is_item, move || {
                            let on_apply_item = Rc::clone(&on_apply_row);
                            clipboard_row(row_item, is_selected, move || {
                                if let Some(DisplayRow::Item(logical_pos)) = row_kind.get_untracked()
                                {
                                    selected_index.set(logical_pos);
                                }
                                let Some(item) = row_item.get_untracked() else {
                                    return;
                                };
                                let now = now_millis();
                                let is_double = last_click.get_untracked().is_some_and(
                                    |(prev_id, prev_ms)| {
                                        prev_id == item.id && now - prev_ms <= DOUBLE_CLICK_MS
                                    },
                                );
                                if is_double {
                                    last_click.set(None);
                                    on_apply_item(&item);
                                } else {
                                    last_click.set(Some((item.id, now)));
                                }
                            })
                        }))
                },
            )
            .keys(move || {
                display_rows.with(|rows| {
                    filtered_indices.with(|indices| {
                        items.with(|all| {
                            rows.iter()
                                .filter_map(|row| match row {
                                    DisplayRow::Header { section, .. } => {
                                        Some(SharedString::from(section.key()))
                                    }
                                    DisplayRow::Item(logical_pos) => {
                                        let idx = *indices.get(*logical_pos)?;
                                        all.get(idx)
                                            .map(|item| SharedString::from(item.id.to_string()))
                                    }
                                })
                                .collect::<Vec<_>>()
                        })
                    })
                })
            })
            .estimated_item_size(px(36.0))
            .row_gap(px(2.0))
            .empty(empty_list())
            .element_ref(&list_ref)
            .flex_1(),
        );

    let on_apply_preview = Rc::clone(&on_apply);
    let on_toggle_pin_preview = Rc::clone(&on_toggle_pin);
    let on_delete_preview = Rc::clone(&on_delete);
    let preview_pane = view()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .flex_col()
        .child(dynamic(move || {
            let Some(item) = active_item.get() else {
                return view()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .child(
                        text("选择左侧记录查看完整内容")
                            .text_xs()
                            .text_color(move || theme().muted_foreground),
                    )
                    .into_element();
            };

            let item_for_pin = item.id;
            let item_for_del = item.id;
            let item_for_copy = item.clone();
            let on_pin_cb = Rc::clone(&on_toggle_pin_preview);
            let on_copy_cb = Rc::clone(&on_apply_preview);
            let on_del_cb = Rc::clone(&on_delete_preview);
            let pinned = item.pinned;
            let meta = match item.kind {
                ClipboardKind::Image => {
                    let dim = if item.width > 0 && item.height > 0 {
                        format!("{}×{}", item.width, item.height)
                    } else {
                        "未知尺寸".to_owned()
                    };
                    format!(
                        "图片 · {dim} · {} · {}",
                        format_byte_size(item.byte_len),
                        format_relative_time(item.updated_at)
                    )
                }
                ClipboardKind::Files => {
                    let kind_label = if item.line_count == 1 && item.meta == "folder" {
                        "文件夹"
                    } else {
                        "文件"
                    };
                    format!(
                        "{kind_label} · {} 项 · {}",
                        item.line_count,
                        format_relative_time(item.updated_at)
                    )
                }
                ClipboardKind::Text => format!(
                    "{} 字符 · {} 行 · {}",
                    item.char_len,
                    item.line_count,
                    format_relative_time(item.updated_at)
                ),
            };
            let preview_body = match item.kind {
                ClipboardKind::Image => {
                    let asset = item.asset_path.clone().unwrap_or_default();
                    let src = ImageSrc::from(path_to_file_uri(&asset));
                    view()
                        .flex_1()
                        .w_full()
                        .p_4()
                        .items_center()
                        .justify_center()
                        .child(
                            image(src)
                                .w_full()
                                .h_full()
                                .rounded(px(8.0))
                                .object_fit(ResizeMode::Contain),
                        )
                        .into_element()
                }
                ClipboardKind::Files => {
                    let target_id = item.id;
                    let cached = preview_cache.with(|entry| {
                        entry
                            .as_ref()
                            .filter(|(id, _)| *id == target_id)
                            .map(|(_, text)| text.clone())
                    });
                    let paths: Vec<String> = if let Some(raw) = cached {
                        raw.lines()
                            .map(str::trim)
                            .filter(|p| !p.is_empty())
                            .map(str::to_owned)
                            .collect()
                    } else {
                        if let Some(s) = store.clone() {
                            owner.run(|| {
                                spawn(async move {
                                    if let Ok(Ok(Some(raw))) =
                                        blocking(move || s.get_content(target_id)).await
                                    {
                                        preview_cache.set(Some((target_id, raw)));
                                    }
                                });
                            });
                        }
                        Vec::new()
                    };

                    if paths.len() == 1 {
                        let single_path = paths[0].clone();
                        let cached_file = file_preview_cache.with(|entry| {
                            entry
                                .as_ref()
                                .filter(|(id, p, _)| *id == target_id && *p == single_path)
                                .map(|(_, _, data)| data.clone())
                        });

                        let data = if let Some(d) = cached_file {
                            Some(d)
                        } else {
                            let path_bg = single_path.clone();
                            owner.run(|| {
                                spawn(async move {
                                    if let Ok(loaded) =
                                        blocking(move || load_file_preview(&path_bg)).await
                                    {
                                        file_preview_cache.set(Some((
                                            target_id,
                                            loaded.path.clone(),
                                            loaded,
                                        )));
                                    }
                                });
                            });
                            None
                        };

                        render_single_file_preview(single_path, data).into_element()
                    } else {
                        scroll()
                            .flex_1()
                            .w_full()
                            .child(
                                view().w_full().p_4().flex_col().gap_2().children(
                                    paths.into_iter().map(|path_str| {
                                        let p = std::path::Path::new(&path_str);
                                        let exists = p.exists();
                                        let is_dir = exists && p.is_dir();
                                        let name = file_display_name(&path_str);
                                        view()
                                            .w_full()
                                            .px_3()
                                            .py_2()
                                            .rounded(px(8.0))
                                            .bg(move || theme().muted.opacity(0.45))
                                            .border_1()
                                            .border_color(move || theme().border.opacity(0.6))
                                            .flex_row()
                                            .items_center()
                                            .gap_2p5()
                                            .child(if is_dir {
                                                folder_icon(16.0).into_element()
                                            } else {
                                                file_icon(16.0).into_element()
                                            })
                                            .child(
                                                view()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .flex_col()
                                                    .gap_0p5()
                                                    .child(
                                                        view()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap_2()
                                                            .child(
                                                                text(name)
                                                                    .text_sm()
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .number_of_lines(1)
                                                                    .text_color(move || {
                                                                        theme().foreground
                                                                    }),
                                                            )
                                                            .child(when(
                                                                move || !exists,
                                                                move || {
                                                                    text("已失效")
                                                                        .text_size(px(10.0))
                                                                        .text_color(move || {
                                                                            theme().destructive
                                                                        })
                                                                },
                                                            )),
                                                    )
                                                    .child(
                                                        text(path_str)
                                                            .text_xs()
                                                            .number_of_lines(1)
                                                            .text_color(move || {
                                                                theme().muted_foreground
                                                            }),
                                                    ),
                                            )
                                    }),
                                ),
                            )
                            .into_element()
                    }
                }
                ClipboardKind::Text => {
                    let target_id = item.id;
                    let cached = preview_cache.with(|entry| {
                        entry
                            .as_ref()
                            .filter(|(id, _)| *id == target_id)
                            .map(|(_, text)| text.clone())
                    });
                    let display_text = if let Some(text_value) = cached {
                        text_value
                    } else {
                        if let Some(s) = store.clone() {
                            owner.run(|| {
                                spawn(async move {
                                    if let Ok(Ok(Some(full_text))) =
                                        blocking(move || s.get_content(target_id)).await
                                    {
                                        preview_cache.set(Some((target_id, full_text)));
                                    }
                                });
                            });
                        }
                        item.preview.to_string()
                    };
                    scroll()
                        .flex_1()
                        .w_full()
                        .child(
                            view().w_full().p_4().child(
                                text(display_text)
                                    .text_sm()
                                    .text_color(move || theme().foreground),
                            ),
                        )
                        .into_element()
                }
            };

            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_col()
                .child(
                    view()
                        .h(px(40.0))
                        .px_4()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .border_b_1()
                        .border_color(move || theme().border.opacity(0.6))
                        .child(
                            text(meta)
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(action_icon_button(
                                    if pinned { "取消置顶" } else { "置顶" },
                                    pin_icon(14.0, pinned),
                                    move || on_pin_cb(item_for_pin),
                                ))
                                .child(action_icon_button(
                                    "复制并粘贴",
                                    copy_icon(),
                                    move || on_copy_cb(&item_for_copy),
                                ))
                                .child(action_icon_button("删除", trash_icon(), move || {
                                    on_del_cb(item_for_del);
                                })),
                        ),
                )
                .child(preview_body)
                .into_element()
        }));

    let body = view()
        .flex_1()
        .min_h(px(0.0))
        .flex_row()
        .child(list_pane)
        .child(view().w(px(1.0)).h_full().bg(move || theme().border))
        .child(preview_pane);

    let filter_menu = when(
        move || filter_open.get(),
        move || {
            view()
                .absolute()
                .inset_0()
                .child(
                    button()
                        .absolute()
                        .inset_0()
                        .on_press(move || filter_open.set(false)),
                )
                .child(
                    view()
                        .absolute()
                        .top(px(46.0))
                        .right(px(16.0))
                        .w(px(148.0))
                        .p_1()
                        .rounded(px(9.0))
                        .bg(move || theme().popover)
                        .border_1()
                        .border_color(move || theme().border)
                        .flex_col()
                        .gap(px(2.0))
                        .children(ClipboardTab::ALL.into_iter().enumerate().map(|(idx, tab)| {
                            filter_menu_item(tab, tab_counts, idx, active_tab, move || {
                                active_tab.set(tab);
                                reset_to_default_selection();
                                filter_open.set(false);
                            })
                        })),
                )
        },
    );

    let on_close_key = Rc::clone(&on_close);
    let on_delete_key = Rc::clone(&on_delete);
    view()
        .relative()
        .flex_1()
        .bg(move || theme().popover)
        .border_1()
        .border_color(move || theme().border)
        .rounded(px(12.0))
        .flex_col()
        .child(backdrop_layer)
        .on_key_down(move |event: &nsh_core::KeyEvent| {
            if event.key == "Escape" {
                if filter_open.get_untracked() {
                    filter_open.set(false);
                } else {
                    on_close_key();
                }
            } else if event.key == "Delete"
                && !filter_open.get_untracked()
                && let Some(item) = active_item.get_untracked()
            {
                on_delete_key(item.id);
            }
        })
        .child(search_bar)
        .child(view().h(px(1.0)).w_full().bg(move || theme().border))
        .child(body)
        .child(filter_menu)
        .child(status_bar(
            move || {
                let count = filtered_indices.with(Vec::len);
                let has_query = query.with(|q| !q.trim().is_empty());
                if has_query {
                    SharedString::from(format!("匹配 {count} 条记录"))
                } else {
                    SharedString::from(format!("共 {count} 条记录"))
                }
            },
            move || {
                if auto_paste.get() {
                    SharedString::from("粘贴")
                } else {
                    SharedString::from("复制")
                }
            },
        ))
}
