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

/// 设置分组小标题，置于卡片上方。
pub fn section_title(title: &'static str) -> impl IntoElement {
    text(title)
        .px_1()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(move || theme().muted_foreground)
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

/// 卡片内带标题与可选说明文字的设置项行，右侧放置交互控件。
pub fn setting_row(
    label: &'static str,
    description: Option<&'static str>,
    right: impl IntoElement,
    divider: bool,
) -> impl IntoElement {
    let left = match description {
        Some(desc) => view()
            .flex_1()
            .min_w(px(0.0))
            .flex_col()
            .gap_0p5()
            .child(
                text(label)
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || theme().foreground),
            )
            .child(
                text(desc)
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element(),
        None => text(label)
            .text_sm()
            .text_color(move || theme().foreground)
            .into_element(),
    };

    let row = view()
        .min_h(px(56.0))
        .px_4()
        .py_2p5()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .child(left)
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

/// 扩展设置页统一头部（Raycast 风格）：居中 64×64 主色圆角图标 + 标题 + 一句话介绍。
pub fn extension_settings_header(
    icon: impl IntoElement,
    name: &'static str,
    description: &'static str,
) -> impl IntoElement {
    view()
        .w_full()
        .pt_4()
        .pb_2()
        .flex_col()
        .items_center()
        .gap_3p5()
        .child(
            view()
                .size(px(64.0))
                .rounded(px(16.0))
                .bg(move || theme().primary)
                .items_center()
                .justify_center()
                .shadow_sm()
                .flex_shrink_0()
                .child(icon),
        )
        .child(
            view()
                .flex_col()
                .items_center()
                .gap_1p5()
                .child(
                    text(name)
                        .text_2xl()
                        .font_weight(FontWeight::BOLD)
                        .text_center()
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(description)
                        .max_w(px(380.0))
                        .text_sm()
                        .text_center()
                        .text_color(move || theme().muted_foreground),
                ),
        )
}

/// 扩展设置页统一的「扩展信息」分区。
pub fn extension_info_section(
    name: &'static str,
    id: &'static str,
    prefixes: &'static [&'static str],
) -> impl IntoElement {
    let ext_id = SharedString::from(format!("ext:{id}"));
    let prefix_text = if prefixes.is_empty() {
        SharedString::from("无")
    } else {
        SharedString::from(prefixes.join(" / "))
    };

    view()
        .w_full()
        .flex_col()
        .gap_2()
        .child(section_title("扩展信息"))
        .child(settings_card([
            info_row("扩展名称", name, true).into_element(),
            info_row("扩展标识", ext_id, true).into_element(),
            info_row("命令前缀", prefix_text, false).into_element(),
        ]))
}
