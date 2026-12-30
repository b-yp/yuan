//! SVG icon helpers from one consistent stroke family.

use std::sync::OnceLock;

use nsh_base::theme;
use nsh_core::element::{Image, ImageSrc, Svg, image, svg};
use nsh_core::prelude::*;

const BRAND_LOGO_PNG: &[u8] = include_bytes!("../../assets/icon.png");

fn brand_logo_uri() -> SharedString {
    static URI: OnceLock<SharedString> = OnceLock::new();
    URI.get_or_init(|| {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::with_capacity(22 + BRAND_LOGO_PNG.len().div_ceil(3) * 4);
        out.push_str("data:image/png;base64,");
        for chunk in BRAND_LOGO_PNG.chunks(3) {
            let b0 = chunk[0] as u32;
            let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
            let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
            let n = (b0 << 16) | (b1 << 8) | b2;
            out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
            out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
            out.push(if chunk.len() > 1 {
                TABLE[((n >> 6) & 0x3f) as usize] as char
            } else {
                '='
            });
            out.push(if chunk.len() > 2 {
                TABLE[(n & 0x3f) as usize] as char
            } else {
                '='
            });
        }
        SharedString::from(out)
    })
    .clone()
}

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

const FILES_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M20 7h-3a2 2 0 0 1-2-2V2"/><path d="M9 18a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h7l4 4v10a2 2 0 0 1-2 2Z"/><path d="M3 7.6v12.8A1.6 1.6 0 0 0 4.6 22h9.8"/></svg>"#;

const LINK_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/></svg>"#;

const TRASH_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/></svg>"#;

const EDIT_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.376 3.622a1 1 0 0 1 3.002 3.002L7.368 18.635a2 2 0 0 1-.855.506l-2.872.838a.5.5 0 0 1-.62-.62l.838-2.872a2 2 0 0 1 .506-.854z"/></svg>"#;

const EXTENSION_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M19.439 7.85c-.049.322.059.648.289.878l1.568 1.568c.47.47.706 1.087.706 1.704s-.235 1.233-.706 1.704l-1.611 1.611a.98.98 0 0 1-.837.276c-.47-.07-.802-.48-.968-.925a2.501 2.501 0 1 0-3.214 3.214c.446.166.855.497.925.968a.979.979 0 0 1-.276.837l-1.61 1.61a2.404 2.404 0 0 1-1.705.707 2.402 2.402 0 0 1-1.704-.706l-1.568-1.568a1.026 1.026 0 0 0-.877-.29c-.493.074-.84.504-1.02.968a2.5 2.5 0 1 1-3.237-3.237c.464-.18.894-.527.967-1.02a1.026 1.026 0 0 0-.289-.877l-1.568-1.568A2.402 2.402 0 0 1 1.998 12c0-.617.236-1.234.706-1.704L4.23 8.77c.24-.24.581-.353.917-.303.515.077.877.528 1.073 1.01a2.5 2.5 0 1 0 3.259-3.259c-.482-.196-.933-.558-1.01-1.073-.05-.336.062-.676.303-.917l1.525-1.525A2.402 2.402 0 0 1 12 2c.617 0 1.234.236 1.704.706l1.568 1.568c.23.23.556.338.877.29.493-.074.84-.504 1.02-.968a2.5 2.5 0 1 1 3.237 3.237c-.464.18-.894.527-.967 1.02Z"/></svg>"#;

const COMMAND_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>"#;

const KEYBOARD_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect width="20" height="16" x="2" y="4" rx="2"/><path d="M6 8h.001"/><path d="M10 8h.001"/><path d="M14 8h.001"/><path d="M18 8h.001"/><path d="M8 12h.001"/><path d="M12 12h.001"/><path d="M16 12h.001"/><path d="M7 16h10"/></svg>"#;

const UPLOAD_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" x2="12" y1="3" y2="15"/></svg>"#;

const CLIPBOARD_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect width="8" height="4" x="8" y="2" rx="1" ry="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/></svg>"#;

const PIN_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/></svg>"#;

const COPY_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>"#;

const STAR_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/></svg>"#;

const STAR_FILLED_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/></svg>"#;

const IMAGE_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2" ry="2"/><circle cx="9" cy="9" r="2"/><path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"/></svg>"#;

const CHEVRON_DOWN_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>"#;

const CHECK_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5"/></svg>"#;

const ARROW_DOWN_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5v14"/><path d="m19 12-7 7-7-7"/></svg>"#;

const X_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>"#;

const TEXT_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M17 6.1H3"/><path d="M21 12.1H3"/><path d="M15.1 18H3"/></svg>"#;

const SMILE_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M8 14s1.5 2 4 2 4-2 4-2"/><line x1="9" x2="9.01" y1="9" y2="9"/><line x1="15" x2="15.01" y1="9" y2="9"/></svg>"#;

const LANGUAGES_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="m5 8 6 6"/><path d="m4 14 6-6 2-3"/><path d="M2 5h12"/><path d="M7 2h1"/><path d="m22 22-5-10-5 10"/><path d="M14 18h6"/></svg>"#;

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

/// Brand logo rendered from the pre-rendered PNG asset so the Gaussian glow
/// matches `assets/logo.svg` without triggering SVG filter warnings.
pub fn brand_logo(size: f32) -> Image {
    image(ImageSrc::from(brand_logo_uri()))
        .size(px(size))
        .object_fit(ResizeMode::Contain)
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

/// 多个文件图标（双层叠放）。
pub fn files_icon(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(FILES_SVG))
        .size(px(size))
        .text_color(move || theme().primary)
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

/// 扩展图标。
pub fn extension_icon(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(EXTENSION_SVG))
        .size(px(size))
        .text_color(move || theme().primary)
}

/// 主色背景上使用的扩展图标（使用 `primary_foreground` 令牌）。
pub fn extension_icon_on_primary(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(EXTENSION_SVG))
        .size(px(size))
        .text_color(move || theme().primary_foreground)
}

/// 翻译扩展图标。
pub fn translate_icon(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(LANGUAGES_SVG))
        .size(px(size))
        .text_color(move || theme().primary)
}

/// 主色背景上使用的翻译图标（使用 `primary_foreground` 令牌）。
pub fn translate_icon_on_primary(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(LANGUAGES_SVG))
        .size(px(size))
        .text_color(move || theme().primary_foreground)
}

/// 指令图标。
pub fn command_icon(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(COMMAND_SVG))
        .size(px(size))
        .text_color(move || theme().primary)
}

/// 快捷键导航图标。
pub fn keyboard_icon() -> Svg {
    svg(ImageSrc::svg_markup(KEYBOARD_SVG))
        .size(px(16.0))
        .text_color(move || theme().muted_foreground)
}

/// 剪贴板扩展图标。
pub fn clipboard_icon(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(CLIPBOARD_SVG))
        .size(px(size))
        .text_color(move || theme().primary)
}

/// 主色背景上使用的剪贴板图标（使用 `primary_foreground` 令牌）。
pub fn clipboard_icon_on_primary(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(CLIPBOARD_SVG))
        .size(px(size))
        .text_color(move || theme().primary_foreground)
}

/// 置顶图标。
pub fn pin_icon(size: f32, active: bool) -> Svg {
    svg(ImageSrc::svg_markup(PIN_SVG))
        .size(px(size))
        .text_color(move || {
            if active {
                theme().primary
            } else {
                theme().muted_foreground
            }
        })
}

/// 复制图标。
pub fn copy_icon() -> Svg {
    svg(ImageSrc::svg_markup(COPY_SVG))
        .size(px(14.0))
        .text_color(move || theme().muted_foreground)
}

/// 收藏星标图标。
pub fn star_icon(size: f32, active: bool) -> Svg {
    let markup = if active { STAR_FILLED_SVG } else { STAR_SVG };
    svg(ImageSrc::svg_markup(markup))
        .size(px(size))
        .text_color(move || {
            if active {
                theme().primary
            } else {
                theme().muted_foreground
            }
        })
}

/// 图片附件图标。
pub fn image_icon(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(IMAGE_SVG))
        .size(px(size))
        .text_color(move || theme().primary)
}

/// 下拉箭头图标。
pub fn chevron_down_icon(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(CHEVRON_DOWN_SVG))
        .size(px(size))
        .text_color(move || theme().muted_foreground)
}

/// 选中勾选图标。
pub fn check_icon(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(CHECK_SVG))
        .size(px(size))
        .text_color(move || theme().primary)
}

/// 主色背景上的勾选图标。
pub fn check_icon_on_primary(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(CHECK_SVG))
        .size(px(size))
        .text_color(move || theme().primary_foreground)
}

/// 下载/更新箭头图标。
pub fn arrow_down_icon(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(ARROW_DOWN_SVG))
        .size(px(size))
        .text_color(move || theme().primary_foreground)
}

/// 关闭（×）图标。
pub fn x_icon(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(X_SVG))
        .size(px(size))
        .text_color(move || theme().muted_foreground)
}

/// 文本分类图标。
pub fn text_icon(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(TEXT_SVG))
        .size(px(size))
        .text_color(move || theme().foreground)
}

/// Emoji 扩展图标。
pub fn smile_icon(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(SMILE_SVG))
        .size(px(size))
        .text_color(move || theme().primary)
}

/// 主色背景上使用的 Emoji 图标（使用 `primary_foreground` 令牌）。
pub fn smile_icon_on_primary(size: f32) -> Svg {
    svg(ImageSrc::svg_markup(SMILE_SVG))
        .size(px(size))
        .text_color(move || theme().primary_foreground)
}
