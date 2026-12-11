//! Sogou Translate window and URL helpers.

use std::fmt::Write;
use std::time::Duration;

use nsh_base::theme;
use nsh_core::desktop::{WindowKind, WindowPosition};
use nsh_core::element::desktop::{current_window, window as app_window};
use nsh_core::element::web_view;
use nsh_core::prelude::*;

/// Encodes a query parameter value using percent-encoding (RFC 3986).
fn encode_uri_component(input_text: &str) -> String {
    let mut out = String::with_capacity(input_text.len());
    for byte in input_text.bytes() {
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

/// Builds the Sogou Translate URL for `text_value`, or the home page when empty.
pub fn build_translate_url(text_value: &str) -> String {
    let trimmed = text_value.trim();
    if trimmed.is_empty() {
        "https://fanyi.sogou.com/".to_owned()
    } else {
        format!(
            "https://fanyi.sogou.com/text?keyword={}&transfrom=auto",
            encode_uri_component(trimmed)
        )
    }
}

/// Builds the standalone Sogou Translate window.
pub fn translate_window(open: Signal<bool>, url: Signal<String>) -> impl IntoElement {
    app_window()
        .id("translate")
        .kind(WindowKind::Normal)
        .title("搜狗翻译")
        .default_size(size(px(960.0), px(680.0)))
        .default_position(WindowPosition::Center)
        .open(open)
        .on_open_change(move |change| open.set(change.open))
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
                    web_view(url)
                        .flex_1()
                        .w_full()
                        .h_full()
                        .on_load_start(bump)
                        .on_load(bump),
                )
        })
}
