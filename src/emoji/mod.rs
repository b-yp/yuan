//! Emoji 内置扩展（基于 `nsh_base::emoji_picker`）：
//! - 复用 NSH 内置完整 Unicode Emoji 数据、CLDR 英文名称/关键词与虚拟网格；
//! - 支持最近使用持久化、肤色切换与分类筛选；
//! - 选中后写入剪贴板并自动粘贴到上一个外部前台窗口。

mod settings;
mod window;

use std::rc::Rc;

use nsh_base::EmojiSkinTone;
use nsh_core::element::desktop::WindowRef;
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;
use nsh_core::storage::Storage;

use crate::clipboard::platform;
use crate::extensions::Extension;
use crate::ui::{emoji_ext_icon, emoji_ext_icon_src};

const STORAGE_KEY_RECENT: &str = "ext_emoji_recent";
const STORAGE_KEY_SKIN_TONE: &str = "ext_emoji_skin_tone";
const MAX_RECENT: usize = 36;

/// 支持的全部肤色选项（用于持久化与设置页展示）。
pub(crate) const ALL_SKIN_TONES: [(EmojiSkinTone, &str, &str); 6] = [
    (EmojiSkinTone::None, "默认", "👋"),
    (EmojiSkinTone::Light, "浅色", "👋🏻"),
    (EmojiSkinTone::MediumLight, "较浅", "👋🏼"),
    (EmojiSkinTone::Medium, "中等", "👋🏽"),
    (EmojiSkinTone::MediumDark, "较深", "👋🏾"),
    (EmojiSkinTone::Dark, "深色", "👋🏿"),
];

fn load_recent() -> Vec<SharedString> {
    Storage::get_item(STORAGE_KEY_RECENT)
        .map(|raw| {
            raw.lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .take(MAX_RECENT)
                .map(|s| SharedString::from(s.to_owned()))
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn save_recent(list: &[SharedString]) {
    let mut out = String::new();
    for (i, item) in list.iter().take(MAX_RECENT).enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(item.as_ref());
    }
    let _ = Storage::set_item(STORAGE_KEY_RECENT, out);
}

fn load_skin_tone() -> EmojiSkinTone {
    match Storage::get_item(STORAGE_KEY_SKIN_TONE).as_deref() {
        Some("light") => EmojiSkinTone::Light,
        Some("mediumLight") => EmojiSkinTone::MediumLight,
        Some("medium") => EmojiSkinTone::Medium,
        Some("mediumDark") => EmojiSkinTone::MediumDark,
        Some("dark") => EmojiSkinTone::Dark,
        _ => EmojiSkinTone::None,
    }
}

pub(crate) fn save_skin_tone(tone: EmojiSkinTone) {
    let value = match tone {
        EmojiSkinTone::None => "none",
        EmojiSkinTone::Light => "light",
        EmojiSkinTone::MediumLight => "mediumLight",
        EmojiSkinTone::Medium => "medium",
        EmojiSkinTone::MediumDark => "mediumDark",
        EmojiSkinTone::Dark => "dark",
    };
    let _ = Storage::set_item(STORAGE_KEY_SKIN_TONE, value);
}

/// Emoji 选择器内置扩展。
#[derive(Clone)]
pub struct EmojiExtension {
    owner: Owner,
    open: Signal<bool>,
    window_ref: Signal<Option<WindowRef>>,
    prev_window: Signal<isize>,
    query: Signal<SharedString>,
    recent: Signal<Vec<SharedString>>,
    skin_tone: Signal<EmojiSkinTone>,
}

impl Default for EmojiExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl EmojiExtension {
    /// 创建 Emoji 扩展实例并读取最近使用与肤色偏好。
    pub fn new() -> Self {
        Self {
            owner: Owner::current(),
            open: signal(false),
            window_ref: signal(None),
            prev_window: signal(0),
            query: signal(SharedString::from("")),
            recent: signal(load_recent()),
            skin_tone: signal(load_skin_tone()),
        }
    }

    fn show_window(&self, initial_query: Option<String>) {
        // 唤起前记录上一个外部前台窗口；若从启动器打开则回退到最近记录的外部窗口。
        let current_fg = platform::last_external_foreground_window();
        if current_fg != 0 {
            self.prev_window.set(current_fg);
        }
        let q = initial_query.unwrap_or_default();
        self.query.set(SharedString::from(q));

        if self.open.get_untracked() {
            let handled = self.window_ref.with_untracked(|win| {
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
        self.open.set(true);
    }

    fn hide_window(&self) {
        self.open.set(false);
    }

    fn record_recent(&self, base: &SharedString) {
        if self.recent.with_untracked(|list| list.first() == Some(base)) {
            return;
        }
        self.recent.update(|list| {
            list.retain(|item| item != base);
            list.insert(0, base.clone());
            if list.len() > MAX_RECENT {
                list.truncate(MAX_RECENT);
            }
            save_recent(list);
        });
    }

    fn select_emoji(&self, emoji: SharedString, base: SharedString) {
        self.record_recent(&base);
        let target_hwnd = self.prev_window.get_untracked();
        let text = emoji.to_string();

        self.hide_window();

        // 挂载在应用级 Owner 上，避免弹窗隐藏后写剪贴板与自动粘贴任务被取消。
        self.owner.run(|| {
            spawn(async move {
                let res = blocking(move || {
                    platform::write_clipboard_text(&text)?;
                    if target_hwnd != 0 {
                        platform::paste_to_window(target_hwnd);
                    }
                    Ok::<(), String>(())
                })
                .await;
                if let Ok(Err(err)) = res {
                    eprintln!("emoji paste failed: {err}");
                }
            });
        });
    }
}

impl Extension for EmojiExtension {
    fn id(&self) -> &'static str {
        "emoji"
    }

    fn name(&self) -> &'static str {
        "Emoji"
    }

    fn subtitle(&self) -> &'static str {
        "扩展 · Emoji 表情选择器"
    }

    fn description(&self) -> &'static str {
        "内置 Unicode Emoji 选择器，回车自动粘贴到上一个窗口。"
    }

    fn keywords(&self) -> Vec<String> {
        vec![
            "emoji".to_owned(),
            "symbol".to_owned(),
            "smiley".to_owned(),
            "biaoqing".to_owned(),
            "表情".to_owned(),
            "符号".to_owned(),
        ]
    }

    /// 默认不设全局快捷键，由用户在设置「快捷键」页按需绑定。
    fn default_hotkey(&self) -> Option<&'static str> {
        None
    }

    fn command_prefixes(&self) -> &'static [&'static str] {
        &["emoji", "em"]
    }

    fn action_hint(&self) -> &'static str {
        "打开"
    }

    fn execute(&self, arg: Option<String>) {
        let initial = arg.filter(|s| !s.trim().is_empty());
        self.show_window(initial);
    }

    fn toggle(&self) {
        if self.open.get_untracked() {
            let state = self
                .window_ref
                .with_untracked(|win| win.as_ref().and_then(|w| w.state()));
            if let Some(state) = state {
                if !state.visible || state.minimized || !state.focused {
                    self.show_window(None);
                } else {
                    self.hide_window();
                }
                return;
            }
            self.hide_window();
        } else {
            self.show_window(None);
        }
    }

    fn render_window(&self) -> Option<AnyElement> {
        let ext_close = self.clone();
        let ext_select = self.clone();

        Some(
            window::emoji_window(
                self.open,
                self.window_ref,
                self.query,
                self.recent,
                self.skin_tone,
                Rc::new(move || ext_close.hide_window()),
                Rc::new(move |emoji, base| ext_select.select_emoji(emoji, base)),
            )
            .into_element(),
        )
    }

    fn has_settings(&self) -> bool {
        true
    }

    fn launcher_icon(&self) -> Option<ImageSrc> {
        Some(emoji_ext_icon_src())
    }

    fn settings_icon(&self) -> AnyElement {
        emoji_ext_icon(18.0).into_element()
    }

    fn settings_header_icon(&self) -> AnyElement {
        emoji_ext_icon(64.0).into_element()
    }

    fn render_settings(&self) -> Option<AnyElement> {
        Some(settings::render_emoji_settings(self.skin_tone, self.recent))
    }
}
