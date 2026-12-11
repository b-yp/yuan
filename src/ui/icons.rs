//! SVG icon helpers from one consistent stroke family.

use nsh_base::theme;
use nsh_core::element::{ImageSrc, Svg, svg};
use nsh_core::prelude::*;

const SEARCH_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="7"/><path d="m21 21-4.3-4.3"/></svg>"#;

const APP_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="8" height="8" rx="2"/><rect x="13" y="3" width="8" height="8" rx="2"/><rect x="3" y="13" width="8" height="8" rx="2"/><rect x="13" y="13" width="8" height="8" rx="2"/></svg>"#;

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
