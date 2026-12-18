//! Sogou Translate window and URL helpers.

use std::fmt::Write;
use std::time::Duration;

use nsh_base::theme;
use nsh_core::desktop::{WindowKind, WindowPosition};
use nsh_core::element::desktop::{current_window, window as app_window};
use nsh_core::element::web_view;
use nsh_core::prelude::*;

use crate::extensions::Extension;

const DEFAULT_TRANSLATE_URL: &str = "https://fanyi.sogou.com/";
const DEFAULT_TRANSLATE_SHORTCUT: &str = "ctrl+shift+t";

/// 搜狗翻译内置扩展，自行维护翻译窗口状态并实现 [`Extension`] 接口。
#[derive(Clone, Copy)]
pub struct TranslateExtension {
    open: Signal<bool>,
    url: Signal<String>,
}

impl Default for TranslateExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl TranslateExtension {
    /// 创建翻译扩展实例并初始化独立窗口状态。
    pub fn new() -> Self {
        Self {
            open: signal(false),
            url: signal(DEFAULT_TRANSLATE_URL.to_owned()),
        }
    }

    /// 打开翻译窗口；若未传入关键词则异步读取剪贴板文本。
    pub fn open_with(&self, keyword: Option<String>) {
        let open = self.open;
        let url = self.url;
        if let Some(text_value) = keyword.filter(|s| !s.trim().is_empty()) {
            url.set(build_translate_url(&text_value));
            open.set(true);
            return;
        }
        spawn(async move {
            let clip = clipboard_text().await;
            url.set(build_translate_url(&clip));
            open.set(true);
        });
    }
}

impl Extension for TranslateExtension {
    fn id(&self) -> &'static str {
        "translate"
    }

    fn name(&self) -> &'static str {
        "Translate"
    }

    fn subtitle(&self) -> &'static str {
        "扩展 · 搜狗翻译"
    }

    fn keywords(&self) -> Vec<String> {
        vec![
            "fanyi".to_owned(),
            "翻译".to_owned(),
            "sogou".to_owned(),
            "translate".to_owned(),
        ]
    }

    fn default_hotkey(&self) -> Option<&'static str> {
        Some(DEFAULT_TRANSLATE_SHORTCUT)
    }

    fn command_prefixes(&self) -> &'static [&'static str] {
        &["translate"]
    }

    fn action_hint(&self) -> &'static str {
        "翻译"
    }

    fn execute(&self, arg: Option<String>) {
        self.open_with(arg);
    }

    fn toggle(&self) {
        if self.open.get_untracked() {
            self.open.set(false);
        } else {
            self.open_with(None);
        }
    }

    fn render_window(&self) -> Option<AnyElement> {
        Some(translate_window(self.open, self.url).into_element())
    }
}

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
