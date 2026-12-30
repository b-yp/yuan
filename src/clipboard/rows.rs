//! 剪贴板弹窗中的列表行、分区标题、操作按钮与筛选菜单项组件。

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::ui::{
    check_icon, clipboard_icon, file_icon, files_icon, folder_icon, image_icon, pin_icon, text_icon,
};

use super::ClipboardTab;
use super::store::{ClipboardItem, ClipboardKind};
use super::time_section::DisplayRow;

/// 渲染时间分区标题行。
pub(super) fn section_header_row(row_kind: Memo<Option<DisplayRow>>) -> impl IntoElement {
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

/// 渲染单条剪贴板历史列表行。
pub(super) fn clipboard_row<F1, F2>(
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
        .h(px(36.0))
        .w_full()
        .px_2p5()
        .flex_row()
        .items_center()
        .gap_2()
        .rounded(px(7.0))
        .transition_colors()
        .hover(|s| s.bg(move || theme().accent.opacity(0.6)))
        .active(|s| s.opacity(0.8))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .style_when(selected, |s| s.bg(move || theme().accent))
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
            move || pin_icon(11.0, true),
        ))
}

/// 预览区头部的小型图标操作按钮。
pub(super) fn action_icon_button<F>(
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

/// 筛选下拉菜单单项。
pub(super) fn filter_menu_item<F>(
    tab: ClipboardTab,
    tab_counts: Memo<[usize; 4]>,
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
