//! Styled list row for launcher application entries.

use nsh_base::{button, theme};
use nsh_core::element::{ImageSrc, image};
use nsh_core::prelude::*;

use crate::apps::EntryKind;
use super::icons::{app_icon, command_icon, extension_icon, file_icon, folder_icon, link_icon};

/// Renders a single virtualized launcher result row.
///
/// All dynamic values are passed as closures so a recycled cell tracks its current index.
pub fn app_row<F1, F2, F3, F4, F5, F6>(
    name: F1,
    subtitle: F2,
    icon: F3,
    kind: F4,
    selected: F5,
    on_press: F6,
) -> impl IntoElement
where
    F1: Fn() -> SharedString + 'static,
    F2: Fn() -> SharedString + 'static,
    F3: Fn() -> Option<ImageSrc> + Copy + 'static,
    F4: Fn() -> EntryKind + Copy + 'static,
    F5: Fn() -> bool + 'static,
    F6: Fn() + 'static,
{
    let name_text = text(name)
        .flex_1()
        .min_w(px(0.0))
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .number_of_lines(1)
        .text_color(move || theme().foreground);

    let subtitle_text = text(subtitle)
        .text_xs()
        .number_of_lines(1)
        .text_color(move || theme().muted_foreground);

    button()
        .on_press(on_press)
        .h(px(44.0))
        .w_full()
        .px_3()
        .flex_row()
        .items_center()
        .gap_3()
        .rounded(px(8.0))
        .hover(|s| s.bg(move || theme().accent.opacity(0.6)))
        .active(|s| s.opacity(0.8))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .style_when(selected, |s| s.bg(move || theme().accent))
        .child(
            view()
                .relative()
                .size(px(28.0))
                .rounded(px(6.0))
                .style_when(move || icon().is_none(), |s| s.bg(move || theme().muted))
                .items_center()
                .justify_center()
                .child(
                    view()
                        .items_center()
                        .justify_center()
                        .style_when(move || icon().is_some(), |s| s.hidden())
                        .child(when(move || kind() == EntryKind::Folder, || folder_icon(17.0)))
                        .child(when(move || kind() == EntryKind::File, || file_icon(17.0)))
                        .child(when(move || kind() == EntryKind::Link, || link_icon(17.0)))
                        .child(when(move || kind() == EntryKind::Extension, || extension_icon(17.0)))
                        .child(when(move || kind() == EntryKind::Command, || command_icon(17.0)))
                        .child(when(move || kind() == EntryKind::App, app_icon)),
                )
                .child(when(
                    move || icon().is_some(),
                    move || {
                        let last = icon();
                        image(move || icon().or_else(|| last.clone()).expect("icon present"))
                            .absolute()
                            .inset_0()
                            .size(px(28.0))
                            .rounded(px(6.0))
                            .object_fit(ResizeMode::Contain)
                    },
                )),
        )
        .child(name_text)
        .child(subtitle_text)
}
