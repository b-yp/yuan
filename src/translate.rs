//! Sogou Translate window and URL helpers.

use std::fmt::Write;
use std::time::Duration;

use nsh_base::theme;
use nsh_core::desktop::{WindowKind, WindowPosition};
use nsh_core::element::desktop::{current_window, window as app_window};
use nsh_core::element::web_view;
use nsh_core::prelude::*;
use nsh_core::storage::Storage;

use crate::extensions::Extension;
use crate::ui::{
    info_row, section_title, segmented_control, setting_row, setting_switch, settings_card,
};

const DEFAULT_TRANSLATE_SHORTCUT: &str = "ctrl+shift+t";
const STORAGE_KEY_ENGINE: &str = "ext_translate_engine";
const STORAGE_KEY_AUTO_CLIPBOARD: &str = "ext_translate_auto_clipboard";

/// 支持的内置翻译引擎。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranslateEngine {
    Sogou,
    Google,
    DeepL,
}

impl TranslateEngine {
    fn from_storage(raw: Option<&str>) -> Self {
        match raw {
            Some("google") => Self::Google,
            Some("deepl") => Self::DeepL,
            _ => Self::Sogou,
        }
    }

    const fn storage_value(self) -> &'static str {
        match self {
            Self::Sogou => "sogou",
            Self::Google => "google",
            Self::DeepL => "deepl",
        }
    }

    /// 返回对应的窗口标题。
    pub const fn title(self) -> &'static str {
        match self {
            Self::Sogou => "搜狗翻译",
            Self::Google => "Google 翻译",
            Self::DeepL => "DeepL 翻译",
        }
    }
}

fn load_engine() -> TranslateEngine {
    TranslateEngine::from_storage(Storage::get_item(STORAGE_KEY_ENGINE).as_deref())
}

fn save_engine(engine: TranslateEngine) {
    let _ = Storage::set_item(STORAGE_KEY_ENGINE, engine.storage_value());
}

fn load_auto_clipboard() -> bool {
    Storage::get_item(STORAGE_KEY_AUTO_CLIPBOARD).as_deref() != Some("0")
}

fn save_auto_clipboard(enabled: bool) {
    let _ = Storage::set_item(STORAGE_KEY_AUTO_CLIPBOARD, if enabled { "1" } else { "0" });
}

/// 翻译内置扩展，自行维护翻译窗口状态、配置持久化与独立设置页面。
#[derive(Clone, Copy)]
pub struct TranslateExtension {
    open: Signal<bool>,
    url: Signal<String>,
    engine: Signal<TranslateEngine>,
    auto_read_clipboard: Signal<bool>,
}

impl Default for TranslateExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl TranslateExtension {
    /// 创建翻译扩展实例并初始化独立窗口与配置状态。
    pub fn new() -> Self {
        let engine = load_engine();
        Self {
            open: signal(false),
            url: signal(build_translate_url_for(engine, "")),
            engine: signal(engine),
            auto_read_clipboard: signal(load_auto_clipboard()),
        }
    }

    /// 打开翻译窗口；若未传入关键词且开启了剪贴板读取，则异步读取剪贴板文本。
    pub fn open_with(&self, keyword: Option<String>) {
        let open = self.open;
        let url = self.url;
        let engine = self.engine.get_untracked();
        if let Some(text_value) = keyword.filter(|s| !s.trim().is_empty()) {
            url.set(build_translate_url_for(engine, &text_value));
            open.set(true);
            return;
        }
        if !self.auto_read_clipboard.get_untracked() {
            url.set(build_translate_url_for(engine, ""));
            open.set(true);
            return;
        }
        spawn(async move {
            let clip = clipboard_text().await;
            url.set(build_translate_url_for(engine, &clip));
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
        Some(translate_window(self.open, self.url, self.engine).into_element())
    }

    fn has_settings(&self) -> bool {
        true
    }

    fn render_settings(&self) -> Option<AnyElement> {
        let engine = self.engine;
        let auto_read_clipboard = self.auto_read_clipboard;

        let engine_control = segmented_control(
            [
                ("搜狗", TranslateEngine::Sogou),
                ("Google", TranslateEngine::Google),
                ("DeepL", TranslateEngine::DeepL),
            ],
            move || engine.get(),
            move |next| {
                engine.set(next);
                save_engine(next);
            },
        );

        let clipboard_switch = setting_switch(
            move || auto_read_clipboard.get(),
            || false,
            "自动读取剪贴板",
            move |next| {
                auto_read_clipboard.set(next);
                save_auto_clipboard(next);
            },
        );

        let page = view()
            .w_full()
            .flex_col()
            .gap_5()
            .child(
                view()
                    .flex_col()
                    .gap_2()
                    .child(section_title("翻译偏好"))
                    .child(settings_card([
                        setting_row(
                            "翻译引擎",
                            Some("选择打开翻译窗口时默认使用的在线服务"),
                            engine_control,
                            true,
                        )
                        .into_element(),
                        setting_row(
                            "自动读取剪贴板",
                            Some("通过快捷键或无参数打开时自动翻译剪贴板文本"),
                            clipboard_switch,
                            false,
                        )
                        .into_element(),
                    ])),
            )
            .child(
                view()
                    .flex_col()
                    .gap_2()
                    .child(section_title("扩展信息"))
                    .child(settings_card([
                        info_row("扩展名称", "Translate", true).into_element(),
                        info_row("扩展标识", "ext:translate", true).into_element(),
                        info_row("说明", "内嵌 WebView 网页翻译窗口", false).into_element(),
                    ])),
            );

        Some(page.into_element())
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

/// 根据指定引擎与文本构造翻译 URL；文本为空时返回对应引擎首页。
pub fn build_translate_url_for(engine: TranslateEngine, text_value: &str) -> String {
    let trimmed = text_value.trim();
    match engine {
        TranslateEngine::Sogou => {
            if trimmed.is_empty() {
                "https://fanyi.sogou.com/".to_owned()
            } else {
                format!(
                    "https://fanyi.sogou.com/text?keyword={}&transfrom=auto",
                    encode_uri_component(trimmed)
                )
            }
        }
        TranslateEngine::Google => {
            if trimmed.is_empty() {
                "https://translate.google.com/".to_owned()
            } else {
                format!(
                    "https://translate.google.com/?sl=auto&tl=zh-CN&text={}&op=translate",
                    encode_uri_component(trimmed)
                )
            }
        }
        TranslateEngine::DeepL => {
            if trimmed.is_empty() {
                "https://www.deepl.com/translator".to_owned()
            } else {
                format!(
                    "https://www.deepl.com/translator#auto/zh/{}",
                    encode_uri_component(trimmed)
                )
            }
        }
    }
}

/// Builds the default Sogou Translate URL for `text_value`, or the home page when empty.
pub fn build_translate_url(text_value: &str) -> String {
    build_translate_url_for(TranslateEngine::Sogou, text_value)
}

/// Builds the standalone Translate window.
pub fn translate_window(
    open: Signal<bool>,
    url: Signal<String>,
    engine: Signal<TranslateEngine>,
) -> impl IntoElement {
    app_window()
        .id("translate")
        .kind(WindowKind::Normal)
        .title(move || engine.get().title())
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
