//! Emoji 扩展设置页。

use nsh_base::{EmojiSkinTone, button, theme};
use nsh_core::prelude::*;

use crate::ui::{section_title, setting_row, settings_card};

use super::{ALL_SKIN_TONES, save_recent, save_skin_tone};

/// 渲染 Emoji 扩展的设置页面。
pub fn render_emoji_settings(
    skin_tone: Signal<EmojiSkinTone>,
    recent: Signal<Vec<SharedString>>,
) -> AnyElement {
    let tone_picker = view()
        .flex_row()
        .items_center()
        .gap_1()
        .children(ALL_SKIN_TONES.into_iter().map(|(tone, label, sample)| {
            let is_selected = move || skin_tone.get() == tone;
            button()
                .on_press(move || {
                    skin_tone.set(tone);
                    save_skin_tone(tone);
                })
                .accessibility_label(label)
                .size(px(30.0))
                .rounded(px(7.0))
                .items_center()
                .justify_center()
                .border_1()
                .border_color(move || {
                    if is_selected() {
                        theme().primary
                    } else {
                        theme().border.opacity(0.6)
                    }
                })
                .bg(move || {
                    if is_selected() {
                        theme().primary.opacity(0.12)
                    } else {
                        theme().muted.opacity(0.35)
                    }
                })
                .hover(|s| s.bg(move || theme().accent.opacity(0.6)))
                .active(|s| s.scale(0.94))
                .child(text(sample).text_base())
        }));

    let clear_recent_btn = button()
        .on_press(move || {
            if recent.with_untracked(|r| r.is_empty()) {
                return;
            }
            recent.set(Vec::new());
            save_recent(&[]);
        })
        .accessibility_label("清空最近使用")
        .h(px(28.0))
        .px_3()
        .rounded(px(6.0))
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().muted.opacity(0.5))
        .items_center()
        .justify_center()
        .hover(|s| s.bg(move || theme().accent.opacity(0.7)))
        .active(|s| s.scale(0.96))
        .child(
            text(move || {
                let count = recent.with(|r| r.len());
                if count == 0 {
                    SharedString::from("暂无记录")
                } else {
                    SharedString::from(format!("清空（{count}）"))
                }
            })
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || theme().foreground),
        );

    view()
        .w_full()
        .flex_col()
        .gap_2()
        .child(section_title("偏好设置"))
        .child(settings_card([
            setting_row(
                "默认肤色",
                Some("应用于所有支持肤色修饰符的 Emoji"),
                tone_picker,
                true,
            )
            .into_element(),
            setting_row(
                "最近使用",
                Some("保存在本地的最近使用 Emoji 记录"),
                clear_recent_btn,
                false,
            )
            .into_element(),
        ]))
        .into_element()
}
