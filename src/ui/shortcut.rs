//! 快捷键录制器与重置按钮组件，基于 `nsh_base::button` 与主题 Token 构建。

use std::rc::Rc;

use nsh_base::{button, theme};
use nsh_core::element::desktop::current_window;
use nsh_core::prelude::*;

use super::icons::rotate_ccw_icon;
use crate::shortcut::{format_modifiers_preview, format_shortcut_label, key_event_to_shortcut};

/// 全局快捷键录制按钮：点击进入录制态，按下组合键后回调新快捷键。
pub fn shortcut_recorder<F>(
    shortcut: Signal<String>,
    recording: Signal<bool>,
    error_message: Signal<Option<String>>,
    on_change: F,
) -> impl IntoElement
where
    F: Fn(String) + 'static,
{
    shortcut_recorder_inner(shortcut, recording, error_message, on_change, None::<fn()>)
}

/// 带内嵌清除按钮（`×`）的全局快捷键录制框：已绑定时在框内右侧显示清除按钮，保持固定宽度对齐。
pub fn clearable_shortcut_recorder<F1, F2>(
    shortcut: Signal<String>,
    recording: Signal<bool>,
    error_message: Signal<Option<String>>,
    on_change: F1,
    on_clear: F2,
) -> impl IntoElement
where
    F1: Fn(String) + 'static,
    F2: Fn() + 'static,
{
    shortcut_recorder_inner(shortcut, recording, error_message, on_change, Some(on_clear))
}

fn shortcut_recorder_inner<F1, F2>(
    shortcut: Signal<String>,
    recording: Signal<bool>,
    error_message: Signal<Option<String>>,
    on_change: F1,
    on_clear: Option<F2>,
) -> impl IntoElement
where
    F1: Fn(String) + 'static,
    F2: Fn() + 'static,
{
    let wrap_ref = element_ref();
    let held_preview = signal(None::<String>);
    let has_clear = on_clear.is_some();

    current_window().on_focus_change(move |focused| {
        if !focused && recording.get_untracked() {
            if held_preview.get_untracked().is_some() {
                error_message.set(Some(
                    "录制被中断，该组合键可能已被系统或其他应用占用".to_owned(),
                ));
            }
            recording.set(false);
            held_preview.set(None);
        }
    });

    let trigger_button = button()
        .accessibility_label(move || {
            if recording.get() {
                SharedString::from("正在录制快捷键，请按下组合键或按 Escape 取消")
            } else {
                let label = format_shortcut_label(&shortcut.get());
                SharedString::from(format!("当前快捷键 {label}，点击修改"))
            }
        })
        .flex_1()
        .h_full()
        .px_2p5()
        .rounded(px(5.0))
        .items_center()
        .justify_center()
        .transition_colors()
        .hover(|s| s.bg(move || theme().accent.opacity(0.6)))
        .active(|s| s.opacity(0.85))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .on_press(move || {
            if !recording.get() {
                error_message.set(None);
                held_preview.set(None);
                recording.set(true);
                wrap_ref.focus();
            }
        })
        .child(
            text(move || {
                if recording.get() {
                    SharedString::from(
                        held_preview
                            .get()
                            .unwrap_or_else(|| "按下快捷键...".to_owned()),
                    )
                } else {
                    let current = shortcut.get();
                    if current.trim().is_empty() {
                        SharedString::from("录制快捷键")
                    } else {
                        SharedString::from(format_shortcut_label(&current))
                    }
                }
            })
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || {
                if recording.get() {
                    theme().primary
                } else if shortcut.get().trim().is_empty() {
                    theme().muted_foreground
                } else {
                    theme().foreground
                }
            }),
        );

    let mut container = view()
        .h(px(28.0))
        .min_w(px(if has_clear { 132.0 } else { 112.0 }))
        .rounded(px(6.0))
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().muted.opacity(0.6))
        .flex_row()
        .items_center()
        .transition_colors()
        .style_when(
            move || recording.get(),
            |s| {
                s.bg(move || theme().primary.opacity(0.1))
                    .border_color(move || theme().primary)
            },
        )
        .child(trigger_button);

    if let Some(clear_cb) = on_clear {
        let clear_rc = Rc::new(clear_cb);
        container = container.child(when(
            move || !recording.get() && !shortcut.get().trim().is_empty(),
            move || {
                let clear_for_press = Rc::clone(&clear_rc);
                button()
                    .accessibility_label("清除快捷键")
                    .flex_shrink_0()
                    .size(px(22.0))
                    .mr_1()
                    .rounded(px(4.0))
                    .items_center()
                    .justify_center()
                    .transition_colors()
                    .hover(|s| s.bg(move || theme().destructive.opacity(0.15)))
                    .active(|s| s.opacity(0.8))
                    .on_press(move || {
                        error_message.set(None);
                        clear_for_press();
                    })
                    .child(
                        text("×")
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || theme().muted_foreground),
                    )
            },
        ));
    }

    view()
        .element_ref(&wrap_ref)
        .focusable(true)
        .on_blur(move || {
            if recording.get() {
                recording.set(false);
                held_preview.set(None);
            }
        })
        .on_key_down(move |event: &nsh_core::KeyEvent| {
            if !recording.get() {
                return;
            }
            if event.key == "Escape" {
                recording.set(false);
                held_preview.set(None);
                error_message.set(None);
                return;
            }
            match key_event_to_shortcut(event) {
                None => {
                    held_preview.set(format_modifiers_preview(event.modifiers));
                }
                Some(Ok(candidate)) => {
                    recording.set(false);
                    held_preview.set(None);
                    error_message.set(None);
                    on_change(candidate);
                }
                Some(Err(msg)) => {
                    held_preview.set(None);
                    error_message.set(Some(msg.to_owned()));
                }
            }
        })
        .on_key_up(move |event: &nsh_core::KeyEvent| {
            if recording.get() {
                held_preview.set(format_modifiers_preview(event.modifiers));
            }
        })
        .child(container)
}

/// 恢复默认快捷键的紧凑图标按钮。
pub fn reset_shortcut_button<F1, F2>(visible: F1, on_press: F2) -> impl IntoElement
where
    F1: Fn() -> bool + 'static,
    F2: Fn() + Copy + 'static,
{
    when(visible, move || {
        button()
            .on_press(on_press)
            .accessibility_label("恢复默认快捷键")
            .size(px(28.0))
            .rounded(px(6.0))
            .items_center()
            .justify_center()
            .transition_colors()
            .transition_transform()
            .hover(|s| s.bg(move || theme().accent.opacity(0.6)))
            .active(|s| s.scale(0.95).opacity(0.85))
            .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
            .child(rotate_ccw_icon())
    })
}
