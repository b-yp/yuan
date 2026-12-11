//! System tray icon and menu configuration.

use nsh_core::element::ImageSrc;
use nsh_core::element::desktop::{MenuItem, quit, set_tray, tray};

const TRAY_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="7"/><path d="m21 21-4.3-4.3"/></svg>"#;

/// Registers the application's system tray icon and menu actions.
pub fn setup_tray<F1, F2>(on_toggle_launcher: F1, on_translate: F2)
where
    F1: Fn() + Copy + 'static,
    F2: Fn() + Copy + 'static,
{
    set_tray(
        tray()
            .icon(ImageSrc::svg_markup(TRAY_SVG))
            .tooltip("Yuan")
            .on_click(move |_| on_toggle_launcher())
            .menu([
                MenuItem::new("Toggle Launcher")
                    .shortcut("alt+space")
                    .on_select(on_toggle_launcher),
                MenuItem::new("Translate")
                    .shortcut("ctrl+shift+t")
                    .on_select(on_translate),
                MenuItem::separator(),
                MenuItem::new("Quit").on_select(quit),
            ]),
    );
}
