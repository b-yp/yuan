//! SVG icon helpers from one consistent stroke family.

use nsh_base::theme;
use nsh_core::element::{ImageSrc, Svg, svg};
use nsh_core::prelude::*;

const BRAND_LOGO_SVG: &str = include_str!("../../assets/logo.svg");

const SEARCH_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="7"/><path d="m21 21-4.3-4.3"/></svg>"#;

const APP_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="8" height="8" rx="2"/><rect x="13" y="3" width="8" height="8" rx="2"/><rect x="3" y="13" width="8" height="8" rx="2"/><rect x="13" y="13" width="8" height="8" rx="2"/></svg>"#;

const ARROW_UP_DOWN_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m7 15 5 5 5-5"/><path d="m7 9 5-5 5 5"/></svg>"#;

const ENTER_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="9 10 4 15 9 20"/><path d="M20 4v7a4 4 0 0 1-4 4H4"/></svg>"#;

const INFO_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/></svg>"#;

const EXTERNAL_LINK_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/></svg>"#;

const SLIDERS_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="21" x2="14" y1="4" y2="4"/><line x1="10" x2="3" y1="4" y2="4"/><line x1="21" x2="12" y1="12" y2="12"/><line x1="8" x2="3" y1="12" y2="12"/><line x1="21" x2="16" y1="20" y2="20"/><line x1="12" x2="3" y1="20" y2="20"/><line x1="14" x2="14" y1="2" y2="6"/><line x1="8" x2="8" y1="10" y2="14"/><line x1="16" x2="16" y1="18" y2="22"/></svg>"#;

const ROTATE_CCW_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/></svg>"#;

const ZAP_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z"/></svg>"#;

const FOLDER_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/></svg>"#;

const FILE_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/></svg>"#;

const LINK_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/></svg>"#;

const TRASH_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/></svg>"#;

const EDIT_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.376 3.622a1 1 0 0 1 3.002 3.002L7.368 18.635a2 2 0 0 1-.855.506l-2.872.838a.5.5 0 0 1-.62-.62l.838-2.872a2 2 0 0 1 .506-.854z"/></svg>"#;

const UPLOAD_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" x2="12" y1="3" y2="15"/></svg>"#;

/// Search magnifier icon styled with muted foreground token.
pub fn search_icon() -> Svg {
    svg(ImageSrc::svg_markup(SEARCH_SVG))
        .size(px(18.0))
        .text_color(move || theme().muted_foreground)
}

/// Generic application grid icon for app rows.
pub fn app_icon() -> Svg {
    svg(ImageSrc::svg_markup(APP_SVG))
        .size(px(18.0))
        .text_color(move || theme().foreground)
}

/// Compact up/down chevron icon for keyboard navigation keycap.
pub fn arrow_up_down_icon() -> Svg {
    svg(ImageSrc::svg_markup(ARROW_UP_DOWN_SVG))
        .size(px(12.0))
        .text_color(move || theme().foreground.opacity(0.85))
}

/// Compact return/enter icon for submit keycap.
pub fn enter_icon() -> Svg {
    svg(ImageSrc::svg_markup(ENTER_SVG))
        .size(px(12.0))
        .text_color(move || theme().foreground.opacity(0.85))
}

/// Brand logo SVG rendered at the given pixel size.
pub fn brand_logo(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(BRAND_LOGO_SVG)).size(px(size))
}

/// 关于页面的信息图标。
pub fn about_icon() -> Svg {
    svg(ImageSrc::svg_markup(INFO_SVG))
        .size(px(16.0))
        .text_color(move || theme().foreground)
}

/// 外部链接指示图标。
pub fn external_link_icon() -> Svg {
    svg(ImageSrc::svg_markup(EXTERNAL_LINK_SVG))
        .size(px(14.0))
        .text_color(move || theme().primary)
}

/// 通用设置导航图标。
pub fn general_icon() -> Svg {
    svg(ImageSrc::svg_markup(SLIDERS_SVG))
        .size(px(16.0))
        .text_color(move || theme().foreground)
}

/// 恢复默认重置图标。
pub fn rotate_ccw_icon() -> Svg {
    svg(ImageSrc::svg_markup(ROTATE_CCW_SVG))
        .size(px(14.0))
        .text_color(move || theme().muted_foreground)
}

/// 快捷入口导航图标。
pub fn quick_entry_icon() -> Svg {
    svg(ImageSrc::svg_markup(ZAP_SVG))
        .size(px(16.0))
        .text_color(move || theme().foreground)
}

/// 文件夹图标。
pub fn folder_icon(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(FOLDER_SVG))
        .size(px(size))
        .text_color(move || theme().primary)
}

/// 文件图标。
pub fn file_icon(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(FILE_SVG))
        .size(px(size))
        .text_color(move || theme().foreground)
}

/// 链接图标。
pub fn link_icon(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(LINK_SVG))
        .size(px(size))
        .text_color(move || theme().primary)
}

/// 删除图标。
pub fn trash_icon() -> Svg {
    svg(ImageSrc::svg_markup(TRASH_SVG))
        .size(px(14.0))
        .text_color(move || theme().muted_foreground)
}

/// 重命名/编辑图标。
pub fn edit_icon() -> Svg {
    svg(ImageSrc::svg_markup(EDIT_SVG))
        .size(px(14.0))
        .text_color(move || theme().muted_foreground)
}

/// 拖放区上传/投递图标。
pub fn upload_icon() -> Svg {
    svg(ImageSrc::svg_markup(UPLOAD_SVG))
        .size(px(18.0))
        .text_color(move || theme().muted_foreground)
}
