//! 设置页通用滑块控件，基于 `nsh_base::slider` 与主题 Token 构建。

use nsh_base::{SliderValue, slider, theme};
use nsh_core::prelude::*;

/// 带百分比数值显示的水平滑块控件：拖拽时实时回调 `on_change`，松手后回调 `on_change_end`。
pub fn setting_slider<F1, F2, F3>(
    value: F1,
    min: f64,
    max: f64,
    step: f64,
    label: &'static str,
    on_change: F2,
    on_change_end: F3,
) -> impl IntoElement
where
    F1: Fn() -> f64 + Copy + 'static,
    F2: Fn(f64) + 'static,
    F3: Fn(f64) + 'static,
{
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            slider()
                .value(move || Some(SliderValue::Single(value())))
                .min(min)
                .max(max)
                .step(step)
                .accessibility_label(label)
                .track_style(|s| s.w(px(140.0)).h(px(24.0)).justify_center())
                .indicator_style(|s| {
                    s.h(px(5.0))
                        .w_full()
                        .rounded_full()
                        .bg(move || theme().muted)
                })
                .range_style(|s| {
                    s.h(px(5.0))
                        .rounded_full()
                        .bg(move || theme().primary)
                })
                .thumb_style(|s| {
                    s.size(px(14.0))
                        .rounded_full()
                        .bg(move || theme().background)
                        .border_2()
                        .border_color(move || theme().primary)
                })
                .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
                .on_change(move |v: &SliderValue| on_change(v.start()))
                .on_change_end(move |v: &SliderValue| on_change_end(v.start())),
        )
        .child(
            text(move || SharedString::from(format!("{}%", value().round() as i32)))
                .w(px(36.0))
                .text_right()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().muted_foreground),
        )
}
