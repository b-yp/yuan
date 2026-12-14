//! 通用交互按钮组件，基于 `nsh_base::button` 与主题 Token 构建。

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use super::icons::brand_logo;

/// 搜索框右侧的品牌 Logo 入口按钮，用于打开设置页面。
pub fn logo_button<F>(
    logo_size: f32,
    label: &'static str,
    on_press: F,
) -> impl IntoElement
where
    F: Fn() + 'static,
{
    button()
        .on_press(on_press)
        .accessibility_label(label)
        .p(px(4.0))
        .rounded(px(8.0))
        .items_center()
        .justify_center()
        .transition_colors()
        .transition_transform()
        .hover(|s| s.bg(move || theme().accent.opacity(0.6)))
        .active(|s| s.scale(0.95).opacity(0.85))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(brand_logo(logo_size))
}

/// 设置页面左侧边栏导航项。
pub fn sidebar_nav_item<F1, F2>(
    label: &'static str,
    icon: impl IntoElement,
    selected: F1,
    on_press: F2,
) -> impl IntoElement
where
    F1: Fn() -> bool + 'static,
    F2: Fn() + 'static,
{
    button()
        .on_press(on_press)
        .accessibility_label(label)
        .h(px(36.0))
        .w_full()
        .px_3()
        .flex_row()
        .items_center()
        .gap_2p5()
        .rounded(px(8.0))
        .transition_colors()
        .hover(|s| s.bg(move || theme().accent.opacity(0.6)))
        .active(|s| s.opacity(0.8))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .style_when(selected, |s| s.bg(move || theme().accent))
        .child(icon)
        .child(
            text(label)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().foreground),
        )
}
