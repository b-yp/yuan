//! System tray icon and menu configuration.

use nsh_core::element::ImageSrc;
use nsh_core::element::desktop::{MenuItem, quit, set_tray, tray};

#[cfg(target_os = "macos")]
const TRAY_SVG: &str = include_str!("../assets/tray-icon.svg");
#[cfg(not(target_os = "macos"))]
const TRAY_SVG: &str = include_str!("../assets/logo.svg");

/// Registers the application's system tray icon and menu actions.
pub fn setup_tray<F1, F2>(on_toggle_launcher: F1, on_translate: F2, launcher_shortcut: &str)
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
                    .shortcut(launcher_shortcut)
                    .on_select(on_toggle_launcher),
                MenuItem::new("Translate")
                    .shortcut("ctrl+shift+t")
                    .on_select(on_translate),
                MenuItem::separator(),
                MenuItem::new("Quit").on_select(quit),
            ]),
    );
}
