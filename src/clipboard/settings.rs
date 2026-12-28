//! 剪贴板扩展的独立设置页面（Raycast 风格展示空页面）。

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::ui::clipboard_icon_on_primary;

/// 渲染剪贴板扩展设置页（居中大图标 + 标题 + 副标题说明）。
pub fn render_clipboard_settings() -> AnyElement {
    view()
        .w_full()
        .pt(px(72.0))
        .pb(px(56.0))
        .px_6()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_4()
        .child(
            view()
                .size(px(64.0))
                .rounded(px(16.0))
                .bg(move || theme().primary)
                .items_center()
                .justify_center()
                .shadow_sm()
                .child(clipboard_icon_on_primary(34.0)),
        )
        .child(
            view()
                .flex_col()
                .items_center()
                .gap_2()
                .child(
                    text("剪贴板历史")
                        .text_2xl()
                        .font_weight(FontWeight::BOLD)
                        .text_center()
                        .text_color(move || theme().foreground),
                )
                .child(
                    text("搜索并重新粘贴之前复制过的文本、图片与文件。")
                        .max_w(px(360.0))
                        .text_sm()
                        .text_center()
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .into_element()
}
