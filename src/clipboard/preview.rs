//! 剪贴板右侧单文件预览区渲染。

use nsh_base::theme;
use nsh_core::element::{ImageSrc, image};
use nsh_core::prelude::*;

use crate::ui::{file_icon, folder_icon};

use super::file_preview::{FilePreviewContent, FilePreviewData, MAX_PREVIEW_BYTES};
use super::store::{file_display_name, format_byte_size, format_relative_time};

/// 渲染单个文件/文件夹的右侧预览内容。
pub(super) fn render_single_file_preview(
    path_str: String,
    data: Option<FilePreviewData>,
) -> impl IntoElement {
    let name = file_display_name(&path_str);
    let is_dir = matches!(
        data.as_ref().map(|d| &d.content),
        Some(FilePreviewContent::Directory)
    );
    let is_missing = matches!(
        data.as_ref().map(|d| &d.content),
        Some(FilePreviewContent::Missing)
    );
    let detail_label = match data.as_ref() {
        None => "正在读取文件信息...".to_owned(),
        Some(d) => match &d.content {
            FilePreviewContent::Missing => "文件已移动或删除".to_owned(),
            FilePreviewContent::Directory => match d.modified_ms {
                Some(ms) => format!("文件夹 · 修改于 {}", format_relative_time(ms)),
                None => "文件夹".to_owned(),
            },
            _ => {
                let size = format_byte_size(d.size_bytes as usize);
                match d.modified_ms {
                    Some(ms) => format!("{size} · 修改于 {}", format_relative_time(ms)),
                    None => size,
                }
            }
        },
    };

    let header = view()
        .w_full()
        .px_3()
        .py_2()
        .rounded(px(8.0))
        .bg(move || theme().muted.opacity(0.45))
        .border_1()
        .border_color(move || theme().border.opacity(0.6))
        .flex_row()
        .items_center()
        .gap_2p5()
        .child(if is_dir {
            folder_icon(16.0).into_element()
        } else {
            file_icon(16.0).into_element()
        })
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_col()
                .gap_0p5()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            text(name)
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .number_of_lines(1)
                                .text_color(move || theme().foreground),
                        )
                        .child(when(
                            move || is_missing,
                            move || {
                                text("已失效")
                                    .text_size(px(10.0))
                                    .text_color(move || theme().destructive)
                            },
                        )),
                )
                .child(
                    text(detail_label)
                        .text_size(px(11.0))
                        .number_of_lines(1)
                        .text_color(move || theme().muted_foreground),
                )
                .child(
                    text(path_str)
                        .text_size(px(11.0))
                        .number_of_lines(1)
                        .text_color(move || theme().muted_foreground),
                ),
        );

    let body: AnyElement = match data.map(|d| d.content) {
        None => view()
            .flex_1()
            .items_center()
            .justify_center()
            .child(
                text("正在加载预览...")
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element(),
        Some(FilePreviewContent::Image { uri }) => view()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .items_center()
            .justify_center()
            .child(
                image(ImageSrc::from(uri))
                    .w_full()
                    .h_full()
                    .rounded(px(8.0))
                    .object_fit(ResizeMode::Contain),
            )
            .into_element(),
        Some(FilePreviewContent::Text { text: content, truncated }) => {
            let max_kb = MAX_PREVIEW_BYTES / 1024;
            let body_text = if content.is_empty() {
                "（空文件）".to_owned()
            } else {
                content
            };
            view()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .flex_col()
                .gap_2()
                .child(
                    scroll()
                        .flex_1()
                        .w_full()
                        .rounded(px(8.0))
                        .bg(move || theme().muted.opacity(0.3))
                        .border_1()
                        .border_color(move || theme().border.opacity(0.5))
                        .child(
                            view().w_full().p_3().child(
                                text(body_text)
                                    .text_xs()
                                    .text_color(move || theme().foreground),
                            ),
                        ),
                )
                .child(when(
                    move || truncated,
                    move || {
                        text(format!("内容较大，仅预览前 {max_kb} KB"))
                            .text_size(px(11.0))
                            .text_color(move || theme().muted_foreground)
                    },
                ))
                .into_element()
        }
        Some(FilePreviewContent::Directory) => view()
            .flex_1()
            .items_center()
            .justify_center()
            .child(
                text("文件夹暂不支持内容预览")
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element(),
        Some(FilePreviewContent::Missing) => view()
            .flex_1()
            .items_center()
            .justify_center()
            .child(
                text("原文件不存在，无法预览")
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element(),
        Some(FilePreviewContent::Unsupported) => view()
            .flex_1()
            .items_center()
            .justify_center()
            .child(
                text("当前文件类型暂不支持预览")
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element(),
    };

    view()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .p_4()
        .flex_col()
        .gap_3()
        .child(header)
        .child(body)
}
