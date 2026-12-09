//! The app's Rust UI: its root component, which `nsh run`, `nsh package`
//! and `cargo run` mount.

use std::fmt::Write;
use std::time::Duration;

use nsh_base::theme;
use nsh_core::desktop::{QuitMode, WindowAttributes, WindowKind, WindowPosition};
use nsh_core::element::desktop::{
    MenuItem, current_window, main_window, quit, register_global_shortcut, set_quit_mode, set_tray,
    tray, window as app_window,
};
use nsh_core::element::{ImageSrc, input, web_view};
use nsh_core::prelude::*;

const TRAY_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="7"/><path d="m21 21-4.3-4.3"/></svg>"#;

/// The app's UI set (`nsh.json` `"rust"`): what a TSX entry may import from
/// `yuan/native` (`README.md`, "Adding a TSX entry").
#[native_module("yuan/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// Encodes a query parameter value using percent-encoding (RFC 3986).
fn encode_uri_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

/// Builds the Sogou Translate URL for `text`, or the home page when empty.
fn build_translate_url(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        "https://fanyi.sogou.com/".to_owned()
    } else {
        format!(
            "https://fanyi.sogou.com/text?keyword={}&transfrom=auto",
            encode_uri_component(trimmed)
        )
    }
}

/// The application's root component: a launcher popup toggled by `Alt+Space`,
/// auto-hiding when it loses focus or Escape is pressed, with a system tray.
#[component]
pub fn App() -> impl IntoElement {
    set_quit_mode(QuitMode::Explicit);
    main_window().hide();

    let open = signal(true);
    let translate_open = signal(false);
    let translate_url = signal("https://fanyi.sogou.com/".to_owned());
    let query = signal(String::new());

    let open_translate_with = move |keyword: Option<String>| {
        open.set(false);
        query.set(String::new());
        if let Some(text) = keyword.filter(|s| !s.trim().is_empty()) {
            translate_url.set(build_translate_url(&text));
            translate_open.set(true);
            return;
        }
        spawn(async move {
            let clip = clipboard_string().await;
            translate_url.set(build_translate_url(&clip));
            translate_open.set(true);
        });
    };

    let toggle_launcher = move || open.update(|visible| *visible = !*visible);
    let run_translate = move || open_translate_with(None);

    drop(register_global_shortcut("alt+space", toggle_launcher));

    drop(register_global_shortcut("ctrl+shift+t", move || {
        open.set(false);
        if translate_open.get() {
            translate_open.set(false);
        } else {
            open_translate_with(None);
        }
    }));

    set_tray(
        tray()
            .icon(ImageSrc::svg_markup(TRAY_SVG))
            .tooltip("Yuan")
            .on_click(move |_| toggle_launcher())
            .menu([
                MenuItem::new("Toggle Launcher")
                    .shortcut("alt+space")
                    .on_select(toggle_launcher),
                MenuItem::new("Translate")
                    .shortcut("ctrl+shift+t")
                    .on_select(run_translate),
                MenuItem::separator(),
                MenuItem::new("Quit").on_select(quit),
            ]),
    );

    let mut attrs = WindowAttributes::default();
    attrs.transparent = Some(true);

    let content = move || {
        current_window().focus();
        view()
            .flex_1()
            .windows_backdrop(nsh_core::WindowsBackdrop::default())
            .bg(move || theme().popover.opacity(0.75))
            .border_1()
            .border_color(move || theme().border)
            .rounded(px(12.0))
            .px_4()
            .justify_center()
            .on_key_down(move |event: &nsh_core::KeyEvent| {
                if event.key == "Escape" {
                    open.set(false);
                } else if event.modifiers.ctrl
                    && event.modifiers.shift
                    && event.key.eq_ignore_ascii_case("t")
                {
                    run_translate();
                }
            })
            .child(
                input()
                    .auto_focus(true)
                    .placeholder("输入搜索...")
                    .value(query)
                    .on_change(move |value: &str| query.set(value.to_owned()))
                    .on_submit(move |value: &str| {
                        let trimmed = value.trim();
                        let (cmd, arg) = trimmed
                            .split_once(char::is_whitespace)
                            .map_or((trimmed, None), |(c, a)| (c, Some(a.to_owned())));
                        if cmd.eq_ignore_ascii_case("translate") {
                            open_translate_with(arg);
                        }
                    })
                    .on_key_press(move |key: &str| {
                        if key == "Escape" {
                            open.set(false);
                        }
                    })
                    .text_size(px(18.0))
                    .text_color(move || theme().foreground)
                    .w_full(),
            )
    };

    let launcher_window = app_window()
        .id("launcher")
        .kind(WindowKind::Popup)
        .attributes(attrs)
        .default_size(size(px(640.0), px(64.0)))
        .default_position(WindowPosition::Center)
        .open(open)
        .on_open_change(move |change| open.set(change.open))
        .content(content);

    let translate_window = app_window()
        .id("translate")
        .kind(WindowKind::Normal)
        .title("搜狗翻译")
        .default_size(size(px(960.0), px(680.0)))
        .default_position(WindowPosition::Center)
        .open(translate_open)
        .on_open_change(move |change| translate_open.set(change.open))
        .content(move || {
            current_window().focus();
            let nudge = signal(0u8);
            spawn(async move {
                timer(Duration::from_millis(120)).await;
                nudge.update(|n| *n = n.wrapping_add(1));
            });
            let bump = move |_: &nsh_core::element::WebNavigation| {
                nudge.update(|n| *n = n.wrapping_add(1));
            };
            view()
                .flex_1()
                .bg(move || theme().background)
                .pb(move || px((nudge.get() % 2) as f32))
                .child(
                    web_view(translate_url)
                        .flex_1()
                        .w_full()
                        .h_full()
                        .on_load_start(bump)
                        .on_load(bump),
                )
        });

    view().children([launcher_window, translate_window])
}
