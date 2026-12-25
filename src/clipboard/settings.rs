//! 剪贴板扩展的独立设置页面。

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::ui::{
    info_row, section_title, segmented_control, setting_row, setting_switch, settings_card,
};

/// 渲染剪贴板扩展设置页。
#[allow(clippy::too_many_arguments)]
pub fn render_clipboard_settings<F1, F2, F3, F4>(
    enabled: Signal<bool>,
    auto_paste: Signal<bool>,
    max_items: Signal<usize>,
    item_count: Memo<usize>,
    db_path_label: String,
    assets_dir_label: String,
    on_toggle_enabled: F1,
    on_toggle_auto_paste: F2,
    on_change_max_items: F3,
    on_clear: F4,
) -> AnyElement
where
    F1: Fn(bool) + 'static,
    F2: Fn(bool) + 'static,
    F3: Fn(usize) + 'static,
    F4: Fn(bool) + 'static,
{
    let feedback = signal(None::<String>);
    let on_clear = std::rc::Rc::new(on_clear);
    let on_clear_unpinned = std::rc::Rc::clone(&on_clear);

    let enable_switch = setting_switch(
        move || enabled.get(),
        || false,
        "监听剪贴板历史",
        on_toggle_enabled,
    );

    let auto_paste_switch = setting_switch(
        move || auto_paste.get(),
        || false,
        "选中后自动粘贴",
        on_toggle_auto_paste,
    );

    let max_items_control = segmented_control(
        [
            ("100", 100usize),
            ("200", 200usize),
            ("500", 500usize),
            ("1000", 1000usize),
        ],
        move || max_items.get(),
        on_change_max_items,
    );

    let clear_buttons = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(action_button("清空未收藏", false, move || {
            on_clear_unpinned(false);
            feedback.set(Some("已清空所有未收藏记录".to_owned()));
        }))
        .child(action_button("清空全部", true, move || {
            on_clear(true);
            feedback.set(Some("已清空全部剪贴板记录".to_owned()));
        }));

    view()
        .w_full()
        .flex_col()
        .gap_5()
        .child(
            view()
                .flex_col()
                .gap_2()
                .child(section_title("剪贴板偏好"))
                .child(settings_card([
                    setting_row(
                        "监听剪贴板历史",
                        Some("基于系统变更序号检测变化，几乎零 CPU 占用"),
                        enable_switch,
                        true,
                    )
                    .into_element(),
                    setting_row(
                        "选中后自动粘贴",
                        Some("按 Enter 写入剪贴板后切回上一个窗口并模拟 Ctrl+V"),
                        auto_paste_switch,
                        true,
                    )
                    .into_element(),
                    setting_row(
                        "最大保留条数",
                        Some("超出上限后自动淘汰最旧的非收藏记录"),
                        max_items_control,
                        false,
                    )
                    .into_element(),
                ])),
        )
        .child(
            view()
                .flex_col()
                .gap_2()
                .child(section_title("存储与清理"))
                .child(settings_card([
                    info_row("存储引擎", "SQLite（WAL 高性能模式）", true).into_element(),
                    setting_row(
                        "当前记录",
                        Some("数据库中缓存的纯文本历史条数"),
                        text(move || SharedString::from(format!("{} 条", item_count.get())))
                            .text_xs()
                            .text_color(move || theme().muted_foreground),
                        true,
                    )
                    .into_element(),
                    info_row("数据库路径", db_path_label, true).into_element(),
                    info_row("图片附件目录", assets_dir_label, true).into_element(),
                    setting_row("清理历史", Some("收藏记录可单独保留"), clear_buttons, false)
                        .into_element(),
                ]))
                .child(when(
                    move || feedback.get().is_some(),
                    move || {
                        text(move || SharedString::from(feedback.get().unwrap_or_default()))
                            .px_1()
                            .text_xs()
                            .text_color(move || theme().muted_foreground)
                    },
                )),
        )
        .child(
            view()
                .flex_col()
                .gap_2()
                .child(section_title("扩展信息"))
                .child(settings_card([
                    info_row("扩展名称", "Clipboard", true).into_element(),
                    info_row("扩展标识", "ext:clipboard", true).into_element(),
                    info_row("快捷键", "无默认绑定，请在「快捷键」设置页自行配置", false)
                        .into_element(),
                ])),
        )
        .into_element()
}

fn action_button<F>(label: &'static str, destructive: bool, on_press: F) -> impl IntoElement
where
    F: Fn() + 'static,
{
    button()
        .on_press(on_press)
        .accessibility_label(label)
        .h(px(28.0))
        .px_2p5()
        .rounded(px(6.0))
        .bg(move || {
            if destructive {
                theme().destructive.opacity(0.12)
            } else {
                theme().card
            }
        })
        .border_1()
        .border_color(move || {
            if destructive {
                theme().destructive.opacity(0.3)
            } else {
                theme().border
            }
        })
        .items_center()
        .justify_center()
        .transition_colors()
        .transition_transform()
        .hover(|s| {
            s.bg(move || {
                if destructive {
                    theme().destructive.opacity(0.2)
                } else {
                    theme().accent.opacity(0.6)
                }
            })
        })
        .active(|s| s.scale(0.97).opacity(0.85))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(
            text(label)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if destructive {
                        theme().destructive
                    } else {
                        theme().foreground
                    }
                }),
        )
}
