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
