//! 剪贴板历史独立弹窗窗口（左列表 + 右预览，键盘优先）。

use std::rc::Rc;

use nsh_base::{button, input, theme};
use nsh_core::desktop::{WindowAttributes, WindowKind, WindowPosition};
use nsh_core::element::{ImageSrc, image};
use nsh_core::element::desktop::{WindowRef, current_window, window as app_window};
use nsh_core::prelude::*;

use crate::ui::{
    check_icon, chevron_down_icon, clipboard_icon, copy_icon, file_icon, files_icon, folder_icon,
    image_icon, search_icon, star_icon, status_bar, text_icon, trash_icon,
};

use super::ClipboardTab;
use super::file_preview::{
    FilePreviewContent, FilePreviewData, MAX_PREVIEW_BYTES, load_file_preview, path_to_file_uri,
};
use super::store::{
    ClipboardItem, ClipboardKind, ClipboardStore, file_display_name, format_byte_size,
    format_relative_time, now_millis,
};

/// 剪贴板列表时间分区（与 `format_relative_time` 口径一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TimeSection {
    Today,
    Yesterday,
    Last7Days,
    Earlier,
}

impl TimeSection {
    const fn from_days_ago(days_ago: i64) -> Self {
        if days_ago <= 0 {
            Self::Today
        } else if days_ago == 1 {
            Self::Yesterday
        } else if days_ago < 7 {
            Self::Last7Days
        } else {
            Self::Earlier
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Today => "今天",
            Self::Yesterday => "昨天",
            Self::Last7Days => "最近 7 天",
            Self::Earlier => "更早",
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::Today => "hdr:today",
            Self::Yesterday => "hdr:yesterday",
            Self::Last7Days => "hdr:last7days",
            Self::Earlier => "hdr:earlier",
        }
    }
}

const MILLIS_PER_DAY: i64 = 86_400_000;

/// 计算本地自然日序号，用于精确区分「今天 / 昨天 / 最近 7 天 / 更早」。
fn local_day_index(timestamp_ms: i64, offset_ms: i64) -> i64 {
    (timestamp_ms + offset_ms).div_euclid(MILLIS_PER_DAY)
}

/// 获取当前本地时区相对 UTC 的偏移（毫秒）。
fn local_utc_offset_ms() -> i64 {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct WinSystemTime {
            year: u16,
            month: u16,
            day_of_week: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            milliseconds: u16,
        }

        unsafe extern "system" {
            fn GetLocalTime(lp_system_time: *mut WinSystemTime);
            fn GetSystemTime(lp_system_time: *mut WinSystemTime);
        }

        let mut local = WinSystemTime {
            year: 0,
            month: 0,
            day_of_week: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            milliseconds: 0,
        };
        let mut utc = WinSystemTime {
            year: 0,
            month: 0,
            day_of_week: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            milliseconds: 0,
        };
        unsafe {
            GetLocalTime(&mut local);
            GetSystemTime(&mut utc);
        }
        let to_ms = |t: &WinSystemTime| {
            let days = days_from_civil(i64::from(t.year), u32::from(t.month), u32::from(t.day));
            days * MILLIS_PER_DAY
                + i64::from(t.hour) * 3_600_000
                + i64::from(t.minute) * 60_000
                + i64::from(t.second) * 1_000
                + i64::from(t.milliseconds)
        };
        // 四舍五入到分钟，消除两次系统调用之间的毫秒抖动。
        let diff_ms = to_ms(&local) - to_ms(&utc);
        ((diff_ms + if diff_ms >= 0 { 30_000 } else { -30_000 }) / 60_000) * 60_000
    }
    #[cfg(not(target_os = "windows"))]
    {
        #[repr(C)]
        struct Tm {
            tm_sec: i32,
            tm_min: i32,
            tm_hour: i32,
            tm_mday: i32,
            tm_mon: i32,
            tm_year: i32,
            tm_wday: i32,
            tm_yday: i32,
            tm_isdst: i32,
            tm_gmtoff: isize,
            tm_zone: *const std::ffi::c_char,
        }

        unsafe extern "C" {
            fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm;
        }

        let now_secs = now_millis() / 1000;
        let mut tm = Tm {
            tm_sec: 0,
            tm_min: 0,
            tm_hour: 0,
            tm_mday: 0,
            tm_mon: 0,
            tm_year: 0,
            tm_wday: 0,
            tm_yday: 0,
            tm_isdst: 0,
            tm_gmtoff: 0,
            tm_zone: std::ptr::null(),
        };
        unsafe {
            if !localtime_r(&now_secs, &mut tm).is_null() {
                return (tm.tm_gmtoff as i64) * 1000;
            }
        }
        0
    }
}

/// Howard Hinnant 算法：将公历年月日换算为相对 1970-01-01 的天数。
#[cfg(target_os = "windows")]
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400) as u64;
    let m = u64::from(month);
    let d = u64::from(day);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

/// 虚拟列表中的扁平化行：时间分区标题或真实记录（保存 `filtered_indices` 内的逻辑下标）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DisplayRow {
    Header { section: TimeSection, first: bool },
    Item(usize),
}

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

    let tab_counts = computed(move || {
        if !open.get() {
            return [0usize; 5];
        }
        items.with(|all| {
            let mut text_count = 0usize;
            let mut image_count = 0usize;
            let mut file_count = 0usize;
            let mut fav_count = 0usize;
            for item in all {
                match item.kind {
                    ClipboardKind::Text => text_count += 1,
                    ClipboardKind::Image => image_count += 1,
                    ClipboardKind::Files => file_count += 1,
                }
                if item.pinned {
                    fav_count += 1;
                }
            }
            [all.len(), text_count, image_count, file_count, fav_count]
        })
    });

    // 仅返回匹配项在 `items` 中的下标，避免搜索时克隆整批记录或反复扫描大文本。
    let filtered_indices = computed(move || {
        if !open.get() {
            return Vec::new();
        }
        let tab = active_tab.get();
        let q = query.get();
        let trimmed = q.trim();
        items.with(|all| {
            if trimmed.is_empty() {
                return all
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, item)| tab.matches(item).then_some(idx))
                    .collect();
            }
            let needle = trimmed.to_lowercase();
            all.iter()
                .enumerate()
                .filter_map(|(idx, item)| {
                    if !tab.matches(item) {
                        return None;
                    }
                    let hit = item.preview_lower.contains(&needle)
                        || (item.kind == ClipboardKind::Image
                            && ("image".contains(&needle)
                                || "图片".contains(&needle)
                                || item.meta.to_lowercase().contains(&needle)))
                        || (item.kind == ClipboardKind::Files
                            && ("file".contains(&needle)
                                || "folder".contains(&needle)
                                || "文件".contains(&needle)
                                || "文件夹".contains(&needle)));
                    hit.then_some(idx)
                })
                .collect()
        })
    });

    // 将筛选后的记录按本地自然日扁平化，插入普通（非吸顶）分区标题。
    let display_rows = computed(move || {
        let offset_ms = local_utc_offset_ms();
        let today_idx = local_day_index(now_millis(), offset_ms);
        filtered_indices.with(|indices| {
            items.with(|all| {
                let mut rows = Vec::with_capacity(indices.len() + 4);
                let mut current_section: Option<TimeSection> = None;
                for (logical_pos, &item_idx) in indices.iter().enumerate() {
                    let Some(item) = all.get(item_idx) else {
                        continue;
                    };
                    let days_ago = today_idx - local_day_index(item.updated_at, offset_ms);
                    let section = TimeSection::from_days_ago(days_ago);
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
        let visual_idx = display_rows
            .with(|rows| {
                rows.iter()
                    .position(|r| matches!(r, DisplayRow::Item(pos) if *pos == next))
            })
            .unwrap_or(next);
        list_ref.scroll_to_index(visual_idx as u32, percentage(0.5), px(0.0), true);
    };

    let nav_options = KeyOptions {
        when: nsh_core::keymap::When::Always,
        repeat: true,
        for_focus: true,
        ..Default::default()
    };
    on_key_with("down", nav_options.clone(), move |_| move_selection(1));
    on_key_with("up", nav_options, move |_| move_selection(-1));

    let toggle_tab = move || {
        let next = active_tab.get_untracked().next();
        active_tab.set(next);
        selected_index.set(0);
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
                    ClipboardTab::Favorites => "搜索收藏记录...",
                })
                .placeholder_color(|| color(theme().muted_foreground))
                .caret_color(|| color(theme().primary))
                .submit_behavior(SubmitBehavior::Submit)
                .value(query)
                .on_change(move |value: &str| {
                    query.set(value.to_owned());
                    selected_index.set(0);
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
                            ClipboardTab::Favorites => SharedString::from("暂无收藏记录"),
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
                                if let Some(item) = row_item.get_untracked() {
                                    on_apply_item(&item);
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
            .estimated_item_size(px(48.0))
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
                                    if pinned { "取消收藏" } else { "收藏" },
                                    star_icon(14.0, pinned),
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
                                selected_index.set(0);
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

fn section_header_row(row_kind: Memo<Option<DisplayRow>>) -> impl IntoElement {
    let is_first = move || {
        matches!(
            row_kind.get(),
            Some(DisplayRow::Header { first: true, .. })
        )
    };
    view()
        .w_full()
        .px_2p5()
        .pb_1()
        .style_when(move || !is_first(), |s| s.pt_2p5())
        .style_when(is_first, |s| s.pt_0p5())
        .child(
            text(move || match row_kind.get() {
                Some(DisplayRow::Header { section, .. }) => SharedString::from(section.label()),
                _ => SharedString::default(),
            })
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || theme().muted_foreground),
        )
}

fn clipboard_row<F1, F2>(
    item: Memo<Option<ClipboardItem>>,
    selected: F1,
    on_activate: F2,
) -> impl IntoElement
where
    F1: Fn() -> bool + 'static,
    F2: Fn() + 'static,
{
    button()
        .on_press(on_activate)
        .h(px(52.0))
        .w_full()
        .px_2p5()
        .flex_col()
        .justify_center()
        .gap_0p5()
        .rounded(px(8.0))
        .transition_colors()
        .hover(|s| s.bg(move || theme().accent.opacity(0.6)))
        .active(|s| s.opacity(0.8))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .style_when(selected, |s| s.bg(move || theme().accent))
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    view()
                        .size(px(16.0))
                        .items_center()
                        .justify_center()
                        .child(when(
                            move || {
                                item.with(|i| {
                                    i.as_ref().is_some_and(|x| x.kind == ClipboardKind::Text)
                                })
                            },
                            move || text_icon(14.0),
                        ))
                        .child(when(
                            move || {
                                item.with(|i| {
                                    i.as_ref().is_some_and(|x| x.kind == ClipboardKind::Image)
                                })
                            },
                            move || image_icon(14.0),
                        ))
                        .child(when(
                            move || {
                                item.with(|i| {
                                    i.as_ref().is_some_and(|x| {
                                        x.kind == ClipboardKind::Files
                                            && x.line_count == 1
                                            && x.meta == "folder"
                                    })
                                })
                            },
                            move || folder_icon(14.0),
                        ))
                        .child(when(
                            move || {
                                item.with(|i| {
                                    i.as_ref().is_some_and(|x| {
                                        x.kind == ClipboardKind::Files && x.line_count > 1
                                    })
                                })
                            },
                            move || files_icon(14.0),
                        ))
                        .child(when(
                            move || {
                                item.with(|i| {
                                    i.as_ref().is_some_and(|x| {
                                        x.kind == ClipboardKind::Files
                                            && x.line_count == 1
                                            && x.meta != "folder"
                                    })
                                })
                            },
                            move || file_icon(14.0),
                        )),
                )
                .child(
                    text(move || {
                        item.with(|i| {
                            i.as_ref()
                                .map(|x| x.preview.clone())
                                .unwrap_or_default()
                        })
                    })
                    .flex_1()
                    .min_w(px(0.0))
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .number_of_lines(1)
                    .text_color(move || theme().foreground),
                )
                .child(when(
                    move || item.with(|i| i.as_ref().is_some_and(|x| x.pinned)),
                    move || star_icon(11.0, true),
                )),
        )
        .child(
            text(move || {
                item.with(|i| {
                    i.as_ref()
                        .map(|x| match x.kind {
                            ClipboardKind::Image => SharedString::from(format!(
                                "{} · {} · {}",
                                x.meta.to_uppercase(),
                                format_byte_size(x.byte_len),
                                format_relative_time(x.updated_at)
                            )),
                            ClipboardKind::Files => SharedString::from(format!(
                                "{} · {} 项 · {}",
                                if x.line_count == 1 && x.meta == "folder" {
                                    "文件夹"
                                } else {
                                    "文件"
                                },
                                x.line_count,
                                format_relative_time(x.updated_at)
                            )),
                            ClipboardKind::Text => SharedString::from(format!(
                                "{} 字符 · {}",
                                x.char_len,
                                format_relative_time(x.updated_at)
                            )),
                        })
                        .unwrap_or_default()
                })
            })
            .text_size(px(11.0))
            .number_of_lines(1)
            .text_color(move || theme().muted_foreground),
        )
}

fn action_icon_button<F>(
    label: &'static str,
    icon: impl IntoElement,
    on_press: F,
) -> impl IntoElement
where
    F: Fn() + 'static,
{
    button()
        .on_press(on_press)
        .accessibility_label(label)
        .size(px(26.0))
        .rounded(px(6.0))
        .items_center()
        .justify_center()
        .transition_colors()
        .hover(|s| s.bg(move || theme().accent.opacity(0.7)))
        .active(|s| s.opacity(0.8))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(icon)
}

fn render_single_file_preview(path_str: String, data: Option<FilePreviewData>) -> impl IntoElement {
    let name = file_display_name(&path_str);
    let is_dir = matches!(
        data.as_ref().map(|d| &d.content),
        Some(FilePreviewContent::Directory)
    );
    let is_missing = matches!(
        data.as_ref().map(|d| &d.content),
        Some(FilePreviewContent::Missing)
    );
    let detail_label = match data.as_ref() {
        None => "正在读取文件信息...".to_owned(),
        Some(d) => match &d.content {
            FilePreviewContent::Missing => "文件已移动或删除".to_owned(),
            FilePreviewContent::Directory => match d.modified_ms {
                Some(ms) => format!("文件夹 · 修改于 {}", format_relative_time(ms)),
                None => "文件夹".to_owned(),
            },
            _ => {
                let size = format_byte_size(d.size_bytes as usize);
                match d.modified_ms {
                    Some(ms) => format!("{size} · 修改于 {}", format_relative_time(ms)),
                    None => size,
                }
            }
        },
    };

    let header = view()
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
                                .text_color(move || theme().foreground),
                        )
                        .child(when(
                            move || is_missing,
                            move || {
                                text("已失效")
                                    .text_size(px(10.0))
                                    .text_color(move || theme().destructive)
                            },
                        )),
                )
                .child(
                    text(detail_label)
                        .text_size(px(11.0))
                        .number_of_lines(1)
                        .text_color(move || theme().muted_foreground),
                )
                .child(
                    text(path_str)
                        .text_size(px(11.0))
                        .number_of_lines(1)
                        .text_color(move || theme().muted_foreground),
                ),
        );

    let body: AnyElement = match data.map(|d| d.content) {
        None => view()
            .flex_1()
            .items_center()
            .justify_center()
            .child(
                text("正在加载预览...")
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element(),
        Some(FilePreviewContent::Image { uri }) => view()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .items_center()
            .justify_center()
            .child(
                image(ImageSrc::from(uri))
                    .w_full()
                    .h_full()
                    .rounded(px(8.0))
                    .object_fit(ResizeMode::Contain),
            )
            .into_element(),
        Some(FilePreviewContent::Text { text: content, truncated }) => {
            let max_kb = MAX_PREVIEW_BYTES / 1024;
            let body_text = if content.is_empty() {
                "（空文件）".to_owned()
            } else {
                content
            };
            view()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .flex_col()
                .gap_2()
                .child(
                    scroll()
                        .flex_1()
                        .w_full()
                        .rounded(px(8.0))
                        .bg(move || theme().muted.opacity(0.3))
                        .border_1()
                        .border_color(move || theme().border.opacity(0.5))
                        .child(
                            view().w_full().p_3().child(
                                text(body_text)
                                    .text_xs()
                                    .text_color(move || theme().foreground),
                            ),
                        ),
                )
                .child(when(
                    move || truncated,
                    move || {
                        text(format!("内容较大，仅预览前 {max_kb} KB"))
                            .text_size(px(11.0))
                            .text_color(move || theme().muted_foreground)
                    },
                ))
                .into_element()
        }
        Some(FilePreviewContent::Directory) => view()
            .flex_1()
            .items_center()
            .justify_center()
            .child(
                text("文件夹暂不支持内容预览")
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element(),
        Some(FilePreviewContent::Missing) => view()
            .flex_1()
            .items_center()
            .justify_center()
            .child(
                text("原文件不存在，无法预览")
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element(),
        Some(FilePreviewContent::Unsupported) => view()
            .flex_1()
            .items_center()
            .justify_center()
            .child(
                text("当前文件类型暂不支持预览")
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element(),
    };

    view()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .p_4()
        .flex_col()
        .gap_3()
        .child(header)
        .child(body)
}

fn filter_menu_item<F>(
    tab: ClipboardTab,
    tab_counts: Memo<[usize; 5]>,
    count_index: usize,
    active_tab: Signal<ClipboardTab>,
    on_select: F,
) -> impl IntoElement
where
    F: Fn() + 'static,
{
    let is_active = move || active_tab.get() == tab;
    let icon: AnyElement = match tab {
        ClipboardTab::All => clipboard_icon(13.0).into_element(),
        ClipboardTab::Text => text_icon(13.0).into_element(),
        ClipboardTab::Image => image_icon(13.0).into_element(),
        ClipboardTab::Files => file_icon(13.0).into_element(),
        ClipboardTab::Favorites => star_icon(13.0, true).into_element(),
    };

    button()
        .on_press(on_select)
        .h(px(30.0))
        .w_full()
        .px_2()
        .rounded(px(6.0))
        .flex_row()
        .items_center()
        .justify_between()
        .transition_colors()
        .style_when(is_active, |s| s.bg(move || theme().accent.opacity(0.65)))
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| s.opacity(0.85))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(icon)
                .child(
                    text(tab.label())
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(
                    text(move || {
                        let count = tab_counts.with(|counts| counts[count_index]);
                        SharedString::from(count.to_string())
                    })
                    .text_size(px(11.0))
                    .text_color(move || theme().muted_foreground),
                )
                .child(when(is_active, move || check_icon(12.0))),
        )
}
