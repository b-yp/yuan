//! 设置页面卡片与信息行组件。

use nsh_base::{link, theme};
use nsh_core::prelude::*;

use super::icons::external_link_icon;

/// 分组设置卡片容器。
pub fn settings_card<I>(children: I) -> impl IntoElement
where
    I: IntoIterator,
    I::Item: IntoElement,
{
    view()
        .w_full()
        .rounded(px(10.0))
        .bg(move || theme().card)
        .border_1()
        .border_color(move || theme().border)
        .flex_col()
        .children(children)
}

/// 卡片内通用双栏行容器，可选底部分隔线。
fn card_row(
    label: &'static str,
    right: impl IntoElement,
    divider: bool,
) -> impl IntoElement {
    let row = view()
        .h(px(44.0))
        .px_4()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            text(label)
                .text_sm()
                .text_color(move || theme().foreground),
        )
        .child(right);

    if divider {
        view()
            .w_full()
            .flex_col()
            .child(row)
            .child(view().h(px(1.0)).w_full().bg(move || theme().border))
    } else {
        row
    }
}

/// 卡片内的单行键值信息展示，可选底部分隔线。
pub fn info_row(
    label: &'static str,
    value: impl IntoReactive<SharedString>,
    divider: bool,
) -> impl IntoElement {
    card_row(
        label,
        text(value)
            .text_sm()
            .text_color(move || theme().muted_foreground),
        divider,
    )
}

/// 卡片内的外部链接行，点击后通过系统默认浏览器打开 `href`。
pub fn link_row(
    label: &'static str,
    link_text: &'static str,
    href: &'static str,
    divider: bool,
) -> impl IntoElement {
    let right = link()
        .href(href)
        .accessibility_label(format!("{label}: {link_text}"))
        .flex_row()
        .items_center()
        .gap_1p5()
        .rounded(px(4.0))
        .transition_colors()
        .hover(|s| s.opacity(0.8))
        .active(|s| s.opacity(0.65))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(
            text(link_text)
                .text_sm()
                .text_color(move || theme().primary),
        )
        .child(external_link_icon());

    card_row(label, right, divider)
}
