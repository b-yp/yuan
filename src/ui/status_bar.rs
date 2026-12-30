//! Bottom status bar for the launcher popup.

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use super::icons::{arrow_up_down_icon, enter_icon};

/// Renders a refined keycap container with uniform `20px` height and alignment.
pub fn keycap(content: impl IntoElement, wide: bool) -> impl IntoElement {
    view()
        .h(px(20.0))
        .min_w(px(20.0))
        .px(px(if wide { 6.0 } else { 4.0 }))
        .items_center()
        .justify_center()
        .rounded(px(5.0))
        .bg(move || theme().muted.opacity(0.75))
        .border_1()
        .border_color(move || theme().border.opacity(0.8))
        .child(content)
}

/// Renders a compact keycap hint (`[key] label`).
fn key_hint<F>(cap: impl IntoElement, label: F) -> impl IntoElement
where
    F: Fn() -> SharedString + 'static,
{
    view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .child(cap)
        .child(
            text(label)
                .text_xs()
                .text_color(move || theme().muted_foreground),
        )
}

/// Renders the launcher's bottom status bar with left status text and right shortcut hints.
pub fn status_bar<F1, F2>(status_text: F1, submit_label: F2) -> impl IntoElement
where
    F1: Fn() -> SharedString + 'static,
    F2: Fn() -> SharedString + 'static,
{
    status_bar_with_update(status_text, submit_label, || None, || {})
}

/// Renders the bottom status bar with an optional clickable update badge on the left.
pub fn status_bar_with_update<F1, F2, F3, F4>(
    status_text: F1,
    submit_label: F2,
    update_badge: F3,
    on_press_update: F4,
) -> impl IntoElement
where
    F1: Fn() -> SharedString + 'static,
    F2: Fn() -> SharedString + 'static,
    F3: Fn() -> Option<SharedString> + Copy + 'static,
    F4: Fn() + Copy + 'static,
{
    let esc_label = text("Esc")
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(move || theme().foreground.opacity(0.85));

    view()
        .w_full()
        .flex_col()
        .child(view().h(px(1.0)).w_full().bg(move || theme().border))
        .child(
            view()
                .h(px(34.0))
                .px_4()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2p5()
                        .child(
                            text(status_text)
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                        )
                        .child(when(
                            move || update_badge().is_some(),
                            move || {
                                button()
                                    .h(px(20.0))
                                    .px_2()
                                    .rounded_full()
                                    .flex_row()
                                    .items_center()
                                    .gap_1p5()
                                    .bg(move || theme().primary.opacity(0.12))
                                    .hover(|s| s.bg(move || theme().primary.opacity(0.2)))
                                    .active(|s| s.bg(move || theme().primary.opacity(0.25)))
                                    .on_press(on_press_update)
                                    .child(
                                        view()
                                            .size(px(6.0))
                                            .rounded_full()
                                            .bg(move || theme().primary),
                                    )
                                    .child(
                                        text(move || {
                                            update_badge().unwrap_or_else(|| SharedString::from(""))
                                        })
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(move || theme().primary),
                                    )
                            },
                        )),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_3p5()
                        .child(key_hint(keycap(arrow_up_down_icon(), false), || {
                            SharedString::from("选择")
                        }))
                        .child(key_hint(keycap(enter_icon(), false), submit_label))
                        .child(key_hint(keycap(esc_label, true), || {
                            SharedString::from("关闭")
                        })),
                ),
        )
}
