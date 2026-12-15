//! 设置页通用开关组件，基于 `nsh_base::switch` 与主题 Token 构建。

use nsh_base::{switch, theme};
use nsh_core::prelude::*;

/// 通用设置开关：支持选中态滑块平移动画、禁用态、聚焦环与无障碍标签。
pub fn setting_switch<F1, F2, F3>(
    checked: F1,
    disabled: F2,
    label: &'static str,
    on_change: F3,
) -> impl IntoElement
where
    F1: Fn() -> bool + 'static,
    F2: Fn() -> bool + Copy + 'static,
    F3: Fn(bool) + 'static,
{
    switch()
        .checked(checked)
        .disabled(disabled)
        .accessibility_label(label)
        .track_style(|s| {
            s.w(px(38.0))
                .h(px(22.0))
                .p(px(2.0))
                .rounded_full()
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().muted)
                .flex_row()
                .items_center()
                .transition_colors()
                .checked(|s| {
                    s.bg(move || theme().primary)
                        .border_color(move || theme().primary)
                })
        })
        .thumb_style(|s| {
            s.size(px(16.0))
                .rounded_full()
                .bg(move || theme().background)
                .transition_transform()
                .checked(|s| s.translate_x(px(16.0)))
        })
        .rounded_full()
        .transition_transform()
        .hover(|s| s.opacity(0.9))
        .active(|s| s.scale(0.97))
        .style_when(disabled, |s| s.opacity(0.5))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .on_change(move |next: &bool| on_change(*next))
}
