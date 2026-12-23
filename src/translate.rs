//! Sogou Translate window and URL helpers.

use std::fmt::Write;
use std::time::Duration;

use nsh_base::theme;
use nsh_core::desktop::{WindowAttributes, WindowKind, WindowPosition};
use nsh_core::element::desktop::{WindowRef, current_window, window as app_window};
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
const STORAGE_KEY_CLOSE_MODE: &str = "ext_translate_close_mode";

/// 翻译窗口关闭行为。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranslateCloseMode {
    /// 隐藏到后台并保留 WebView 实例，下次唤起秒开。
    Hide,
    /// 完全销毁窗口，释放 WebView 内存。
    Close,
}

impl TranslateCloseMode {
    fn from_storage(raw: Option<&str>) -> Self {
        match raw {
            Some("close") => Self::Close,
            _ => Self::Hide,
        }
    }

    const fn storage_value(self) -> &'static str {
        match self {
            Self::Hide => "hide",
            Self::Close => "close",
        }
    }
}

/// 支持的内置翻译引擎。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranslateEngine {
    Sogou,
    Google,
    Baidu,
}

impl TranslateEngine {
    fn from_storage(raw: Option<&str>) -> Self {
        match raw {
            Some("google") => Self::Google,
            Some("baidu") => Self::Baidu,
            _ => Self::Sogou,
        }
    }

    const fn storage_value(self) -> &'static str {
        match self {
            Self::Sogou => "sogou",
            Self::Google => "google",
            Self::Baidu => "baidu",
        }
    }

    /// 返回对应的窗口标题。
    pub const fn title(self) -> &'static str {
        match self {
            Self::Sogou => "搜狗翻译",
            Self::Google => "Google 翻译",
            Self::Baidu => "百度翻译",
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

fn load_close_mode() -> TranslateCloseMode {
    TranslateCloseMode::from_storage(Storage::get_item(STORAGE_KEY_CLOSE_MODE).as_deref())
}

fn save_close_mode(mode: TranslateCloseMode) {
    let _ = Storage::set_item(STORAGE_KEY_CLOSE_MODE, mode.storage_value());
}

fn show_translate_window(open: Signal<bool>, window_ref: Signal<Option<WindowRef>>) {
    if open.get_untracked() {
        let handled = window_ref.with_untracked(|win| {
            let Some(win) = win else {
                return false;
            };
            if win.state().is_some_and(|s| s.minimized) {
                win.restore();
            }
            if !win.state().is_some_and(|s| s.visible) {
                win.show();
            }
            win.focus();
            true
        });
        if handled {
            return;
        }
    }
    open.set(true);
}

fn dismiss_translate_window(
    open: Signal<bool>,
    window_ref: Signal<Option<WindowRef>>,
    close_mode: Signal<TranslateCloseMode>,
) {
    if close_mode.get_untracked() == TranslateCloseMode::Hide {
        let hidden = window_ref.with_untracked(|win| {
            if let Some(win) = win {
                win.hide();
                true
            } else {
                false
            }
        });
        if hidden {
            return;
        }
    }
    open.set(false);
}

/// 翻译内置扩展，自行维护翻译窗口状态、配置持久化与独立设置页面。
#[derive(Clone, Copy)]
pub struct TranslateExtension {
    open: Signal<bool>,
    window_ref: Signal<Option<WindowRef>>,
    url: Signal<String>,
    engine: Signal<TranslateEngine>,
    auto_read_clipboard: Signal<bool>,
    close_mode: Signal<TranslateCloseMode>,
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
            window_ref: signal(None),
            url: signal(build_translate_url_for(engine, "")),
            engine: signal(engine),
            auto_read_clipboard: signal(load_auto_clipboard()),
            close_mode: signal(load_close_mode()),
        }
    }

    /// 打开翻译窗口；若未传入关键词且开启了剪贴板读取，则异步读取剪贴板文本。
    pub fn open_with(&self, keyword: Option<String>) {
        let open = self.open;
        let window_ref = self.window_ref;
        let url = self.url;
        let engine = self.engine.get_untracked();
        if let Some(text_value) = keyword.filter(|s| !s.trim().is_empty()) {
            url.set(build_translate_url_for(engine, &text_value));
            show_translate_window(open, window_ref);
            return;
        }
        if !self.auto_read_clipboard.get_untracked() {
            if !open.get_untracked() {
                url.set(build_translate_url_for(engine, ""));
            }
            show_translate_window(open, window_ref);
            return;
        }
        spawn(async move {
            let clip = clipboard_text().await;
            if !clip.trim().is_empty() || !open.get_untracked() {
                url.set(build_translate_url_for(engine, &clip));
            }
            show_translate_window(open, window_ref);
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
            let state = self
                .window_ref
                .with_untracked(|win| win.as_ref().and_then(|w| w.state()));
            if let Some(state) = state {
                if !state.visible {
                    // 隐藏复用状态下再次按快捷键：等同重新唤起，按偏好读取剪贴板
                    self.open_with(None);
                } else if state.minimized || !state.focused {
                    // 最小化或未聚焦：恢复并聚焦，保留当前翻译结果
                    show_translate_window(self.open, self.window_ref);
                } else {
                    // 前台已聚焦：按偏好隐藏或关闭
                    dismiss_translate_window(self.open, self.window_ref, self.close_mode);
                }
                return;
            }
            dismiss_translate_window(self.open, self.window_ref, self.close_mode);
        } else {
            self.open_with(None);
        }
    }

    fn render_window(&self) -> Option<AnyElement> {
        Some(
            translate_window(self.open, self.window_ref, self.url, self.engine, self.close_mode)
                .into_element(),
        )
    }

    fn has_settings(&self) -> bool {
        true
    }

    fn render_settings(&self) -> Option<AnyElement> {
        let engine = self.engine;
        let auto_read_clipboard = self.auto_read_clipboard;
        let close_mode = self.close_mode;

        let engine_control = segmented_control(
            [
                ("搜狗", TranslateEngine::Sogou),
                ("Google", TranslateEngine::Google),
                ("百度", TranslateEngine::Baidu),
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

        let close_mode_control = segmented_control(
            [
                ("隐藏复用", TranslateCloseMode::Hide),
                ("完全关闭", TranslateCloseMode::Close),
            ],
            move || close_mode.get(),
            move |next| {
                close_mode.set(next);
                save_close_mode(next);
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
                            true,
                        )
                        .into_element(),
                        setting_row(
                            "关闭窗口时",
                            Some("隐藏复用可秒开不重载，完全关闭可释放 WebView 内存"),
                            close_mode_control,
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
                    "https://fanyi.sogou.com/text?keyword={}&transfrom=auto&transto=zh-CHS&model=general",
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
        TranslateEngine::Baidu => {
            if trimmed.is_empty() {
                "https://fanyi.baidu.com/".to_owned()
            } else {
                format!(
                    "https://fanyi.baidu.com/mtpe-individual/transText?query={}&lang=auto2zh",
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

const ESCAPE_DISMISS_MESSAGE: &str = "yuan:dismiss";
const ESCAPE_BRIDGE_SCRIPT: &str = r#"(function () {
  if (window.__yuanEscBound) return;
  window.__yuanEscBound = true;
  window.addEventListener('keydown', function (e) {
    if (e.key === 'Escape' && !e.isComposing && !e.ctrlKey && !e.altKey && !e.metaKey) {
      if (window.nsh && typeof window.nsh.postMessage === 'function') {
        e.preventDefault();
        e.stopPropagation();
        window.nsh.postMessage('yuan:dismiss');
      }
    }
  }, true);
})();"#;

/// Builds the standalone Translate window.
pub fn translate_window(
    open: Signal<bool>,
    window_ref: Signal<Option<WindowRef>>,
    url: Signal<String>,
    engine: Signal<TranslateEngine>,
    close_mode: Signal<TranslateCloseMode>,
) -> impl IntoElement {
    let mut attrs = WindowAttributes::default();
    // 拦截右上角关闭按钮，交给 on_close_press 按关闭模式决定隐藏或销毁
    attrs.close_on_press = Some(false);
    // 不交由系统默认销毁，统一在 on_key_down 中按关闭模式处理 Escape
    attrs.close_on_escape = Some(false);

    app_window()
        .id("translate")
        .kind(WindowKind::Normal)
        .title(move || engine.get().title())
        .attributes(attrs)
        .default_size(size(px(960.0), px(680.0)))
        .default_position(WindowPosition::Center)
        .open(open)
        .on_open_change(move |change| {
            open.set(change.open);
            if !change.open {
                window_ref.set(None);
            }
        })
        .on_close_press(move |_reason| {
            dismiss_translate_window(open, window_ref, close_mode);
        })
        .content(move || {
            let win = current_window();
            window_ref.set(Some(win.clone()));
            win.focus();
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
                .on_key_down(move |event: &nsh_core::KeyEvent| {
                    if event.key == "Escape" {
                        dismiss_translate_window(open, window_ref, close_mode);
                    }
                })
                .child(
                    web_view(url)
                        .flex_1()
                        .w_full()
                        .h_full()
                        .injected_java_script_before_content(ESCAPE_BRIDGE_SCRIPT)
                        .on_message(move |message: &str| {
                            if message == ESCAPE_DISMISS_MESSAGE {
                                dismiss_translate_window(open, window_ref, close_mode);
                            }
                        })
                        .on_load_start(bump)
                        .on_load(bump),
                )
        })
}
