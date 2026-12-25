//! 分段选择控件，基于 `nsh_base::toggle_group` 与 `nsh_base::toggle` 构建。

use std::rc::Rc;

use nsh_base::{theme, toggle, toggle_group};
use nsh_core::geometry::Axis;
use nsh_core::prelude::*;

/// 横向分段单选控件，支持滑动选中胶囊动效、键盘左右方向键导航与无障碍工具栏语义。
pub fn segmented_control<T, I, F1, F2>(
    options: I,
    current: F1,
    on_select: F2,
) -> impl IntoElement
where
    T: Copy + PartialEq + 'static,
    I: IntoIterator<Item = (&'static str, T)>,
    F1: Fn() -> T + Copy + 'static,
    F2: Fn(T) + 'static,
{
    const ITEM_WIDTH: f32 = 68.0;
    const ITEM_GAP: f32 = 2.0;

    let on_select = Rc::new(on_select);
    let items: Vec<(&'static str, T)> = options.into_iter().collect();
    let values: Vec<T> = items.iter().map(|(_, v)| *v).collect();

    let selected_index = move || {
        let active = current();
        values.iter().position(|v| *v == active).unwrap_or(0)
    };

    let indicator = view()
        .absolute()
        .left(px(2.0))
        .top(px(2.0))
        .w(px(ITEM_WIDTH))
        .h(px(24.0))
        .rounded(px(6.0))
        .bg(move || theme().background)
        .transition_transform()
        .translate_x(move || px(selected_index() as f32 * (ITEM_WIDTH + ITEM_GAP)));

    toggle_group()
        .axis(Axis::Horizontal)
        .relative()
        .h(px(30.0))
        .p(px(2.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().muted.opacity(0.7))
        .flex_row()
        .items_center()
        .gap(px(ITEM_GAP))
        .child(indicator)
        .children(items.into_iter().map(move |(label, value)| {
            let on_select = Rc::clone(&on_select);
            toggle()
                .pressed(move || current() == value)
                .accessibility_label(label)
                .w(px(ITEM_WIDTH))
                .h(px(24.0))
                .rounded(px(6.0))
                .items_center()
                .justify_center()
                .transition_colors()
                .hover(|s| s.bg(move || theme().accent.opacity(0.45)))
                .active(|s| s.opacity(0.85))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
                .on_change(move |_: &bool| {
                    if current() != value {
                        on_select(value);
                    }
                })
                .child(
                    text(label)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || {
                            if current() == value {
                                theme().foreground
                            } else {
                                theme().muted_foreground
                            }
                        }),
                )
        }))
}
