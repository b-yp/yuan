//! 剪贴板历史内置扩展：
//! - 纯文本历史持久化（SQLite WAL 模式）；
//! - 基于系统变更序号的低开销后台监听；
//! - 独立双栏历史弹窗与自动粘贴；
//! - 无默认快捷键，由用户在设置页自行配置。

mod file_preview;
mod platform;
mod settings;
mod store;
mod window;

use std::rc::Rc;
use std::time::Duration;

use nsh_core::element::desktop::WindowRef;
use nsh_core::prelude::*;
use nsh_core::storage::Storage;

use crate::extensions::Extension;
use crate::ui::clipboard_icon;

use self::platform::CapturedClipboard;
use self::store::{ClipboardItem, ClipboardKind, ClipboardStore};

const STORAGE_KEY_ENABLED: &str = "ext_clipboard_enabled";
const STORAGE_KEY_AUTO_PASTE: &str = "ext_clipboard_auto_paste";
const STORAGE_KEY_MAX_ITEMS: &str = "ext_clipboard_max_items";

/// 单条纯文本最大字节数（1 MiB），防止误复制超大日志影响性能与内存。
const DEFAULT_MAX_TEXT_BYTES: usize = 1024 * 1024;
/// 单张图片最大字节数（16 MiB），按哈希去重落盘。
const DEFAULT_MAX_IMAGE_BYTES: usize = 16 * 1024 * 1024;
const DEFAULT_MAX_ITEMS: usize = 200;
const WATCH_INTERVAL_MS: u64 = 250;

fn load_enabled() -> bool {
    Storage::get_item(STORAGE_KEY_ENABLED).as_deref() != Some("0")
}

fn save_enabled(enabled: bool) {
    let _ = Storage::set_item(STORAGE_KEY_ENABLED, if enabled { "1" } else { "0" });
}

fn load_auto_paste() -> bool {
    Storage::get_item(STORAGE_KEY_AUTO_PASTE).as_deref() != Some("0")
}

fn save_auto_paste(auto_paste: bool) {
    let _ = Storage::set_item(STORAGE_KEY_AUTO_PASTE, if auto_paste { "1" } else { "0" });
}

fn load_max_items() -> usize {
    Storage::get_item(STORAGE_KEY_MAX_ITEMS)
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|n| matches!(n, 100 | 200 | 500 | 1000))
        .unwrap_or(DEFAULT_MAX_ITEMS)
}

fn save_max_items(max_items: usize) {
    let _ = Storage::set_item(STORAGE_KEY_MAX_ITEMS, max_items.to_string());
}

/// 剪贴板历史视图分类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardTab {
    All,
    Text,
    Image,
    Files,
}

impl ClipboardTab {
    pub const ALL: [Self; 4] = [Self::All, Self::Text, Self::Image, Self::Files];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Text => "文本",
            Self::Image => "图片",
            Self::Files => "文件",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::All => Self::Text,
            Self::Text => Self::Image,
            Self::Image => Self::Files,
            Self::Files => Self::All,
        }
    }

    pub fn matches(self, item: &ClipboardItem) -> bool {
        match self {
            Self::All => true,
            Self::Text => item.kind == ClipboardKind::Text,
            Self::Image => item.kind == ClipboardKind::Image,
            Self::Files => item.kind == ClipboardKind::Files,
        }
    }
}

/// 剪贴板历史内置扩展。
#[derive(Clone)]
pub struct ClipboardExtension {
    owner: Owner,
    open: Signal<bool>,
    window_ref: Signal<Option<WindowRef>>,
    prev_window: Signal<isize>,
    query: Signal<String>,
    selected_index: Signal<usize>,
    active_tab: Signal<ClipboardTab>,
    items: Signal<Vec<ClipboardItem>>,
    enabled: Signal<bool>,
    auto_paste: Signal<bool>,
    max_items: Signal<usize>,
    ignore_sequence: Signal<u64>,
    store: Option<ClipboardStore>,
}

impl Default for ClipboardExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipboardExtension {
    /// 创建剪贴板扩展实例，初始化 SQLite 存储并启动低开销序号监听。
    pub fn new() -> Self {
        let enabled = signal(load_enabled());
        let auto_paste = signal(load_auto_paste());
        let max_items = signal(load_max_items());
        let items = signal(Vec::<ClipboardItem>::new());
        let ignore_sequence = signal(platform::clipboard_sequence());

        let store = match ClipboardStore::open_default() {
            Ok(s) => Some(s),
            Err(err) => {
                eprintln!("ClipboardStore init failed: {err}");
                None
            }
        };

        let owner = Owner::current();
        let prev_window = signal(platform::capture_external_foreground_window());
        let ext = Self {
            owner,
            open: signal(false),
            window_ref: signal(None),
            prev_window,
            query: signal(String::new()),
            selected_index: signal(0),
            active_tab: signal(ClipboardTab::All),
            items,
            enabled,
            auto_paste,
            max_items,
            ignore_sequence,
            store,
        };

        ext.load_initial_history();
        ext.start_watcher();
        ext
    }

    fn load_initial_history(&self) {
        let Some(store) = self.store.clone() else {
            return;
        };
        let items = self.items;
        let max_items = self.max_items.get_untracked();
        spawn(async move {
            if let Ok(Ok(loaded)) = blocking(move || store.list_recent(max_items)).await {
                items.set(loaded);
            }
        });
    }

    /// 定时仅读取系统剪贴板变更序号（纳秒级）；仅序号变化时才在后台线程读文本并落库。
    fn start_watcher(&self) {
        let Some(store) = self.store.clone() else {
            return;
        };
        let enabled = self.enabled;
        let max_items = self.max_items;
        let items = self.items;
        let ignore_sequence = self.ignore_sequence;
        let prev_window = self.prev_window;

        spawn(async move {
            let mut last_seq = platform::clipboard_sequence();
            loop {
                timer(Duration::from_millis(WATCH_INTERVAL_MS)).await;
                // 低开销记录最近一次非本进程的前台窗口句柄，确保从启动器打开也能正确自动粘贴。
                let fg = platform::capture_external_foreground_window();
                if fg != 0 && fg != prev_window.get_untracked() {
                    prev_window.set(fg);
                }
                if !enabled.get_untracked() {
                    last_seq = platform::clipboard_sequence();
                    continue;
                }
                let seq = platform::clipboard_sequence();
                if seq == 0 || seq == last_seq {
                    continue;
                }
                last_seq = seq;

                if seq == ignore_sequence.get_untracked() {
                    continue;
                }

                let limit = max_items.get_untracked();
                let store_bg = store.clone();
                let result = blocking(move || {
                    let captured = platform::read_clipboard()?;
                    let recorded = match captured {
                        CapturedClipboard::Text(text) => {
                            store_bg.record_text(&text, limit, DEFAULT_MAX_TEXT_BYTES)
                        }
                        CapturedClipboard::Image {
                            bytes,
                            ext,
                            width,
                            height,
                        } => store_bg.record_image(
                            &bytes,
                            ext,
                            width,
                            height,
                            limit,
                            DEFAULT_MAX_IMAGE_BYTES,
                        ),
                        CapturedClipboard::Files(paths) => store_bg.record_files(&paths, limit),
                    }
                    .ok()??;
                    let list = store_bg.list_recent(limit).ok()?;
                    Some((recorded.id, list))
                })
                .await;

                if let Ok(Some((_id, list))) = result {
                    items.set(list);
                }
            }
        });
    }

    fn show_window(&self) {
        let current_fg = platform::capture_external_foreground_window();
        if current_fg != 0 {
            self.prev_window.set(current_fg);
        }
        self.query.set(String::new());
        self.active_tab.set(ClipboardTab::All);
        // 置顶项排在最前，默认跳过置顶项直接选中第一条普通记录（全置顶时回退第 0 项）。
        let initial_index = self.items.with_untracked(|all| {
            let pinned_count = all.iter().filter(|item| item.pinned).count();
            if pinned_count < all.len() {
                pinned_count
            } else {
                0
            }
        });
        self.selected_index.set(initial_index);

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

    fn reload_async(&self) {
        let Some(store) = self.store.clone() else {
            return;
        };
        let items = self.items;
        let limit = self.max_items.get_untracked();
        spawn(async move {
            if let Ok(Ok(list)) = blocking(move || store.list_recent(limit)).await {
                items.set(list);
            }
        });
    }

    fn apply_item(&self, item: &ClipboardItem) {
        let kind = item.kind;
        let asset_path = item.asset_path.clone();
        let meta = item.meta.clone();
        let item_id = item.id;
        let target_hwnd = self.prev_window.get_untracked();
        let should_paste = self.auto_paste.get_untracked();
        let ignore_sequence = self.ignore_sequence;
        let store = self.store.clone();
        let items = self.items;
        let limit = self.max_items.get_untracked();

        self.hide_window();

        // 必须挂在应用级 Owner 上，避免窗口隐藏/销毁后异步写剪贴板与自动粘贴任务被取消。
        self.owner.run(|| {
            spawn(async move {
                let write_result = blocking(move || {
                    let seq = match kind {
                        ClipboardKind::Image => {
                            let path = asset_path
                                .as_deref()
                                .ok_or_else(|| "图片附件路径缺失".to_owned())?;
                            let ext = if meta.is_empty() { "png" } else { meta.as_str() };
                            // 仅 PNG/BMP 需要读取图片字节写入像素格式；其他格式直接走 CF_HDROP 文件引用，跳过多余读盘。
                            if ext.eq_ignore_ascii_case("png") || ext.eq_ignore_ascii_case("bmp") {
                                let bytes = std::fs::read(path)
                                    .map_err(|err| format!("读取图片附件失败：{err}"))?;
                                platform::write_clipboard_image(&bytes, ext, path)?
                            } else {
                                platform::write_clipboard_image(&[], ext, path)?
                            }
                        }
                        ClipboardKind::Text => {
                            let text = store
                                .as_ref()
                                .and_then(|s| s.get_content(item_id).ok().flatten())
                                .ok_or_else(|| "未找到剪贴板记录正文".to_owned())?;
                            platform::write_clipboard_text(&text)?
                        }
                        ClipboardKind::Files => {
                            let raw = store
                                .as_ref()
                                .and_then(|s| s.get_content(item_id).ok().flatten())
                                .ok_or_else(|| "未找到剪贴板文件路径记录".to_owned())?;
                            let paths: Vec<String> = raw
                                .lines()
                                .map(str::trim)
                                .filter(|p| !p.is_empty())
                                .map(str::to_owned)
                                .collect();
                            if paths.is_empty() {
                                return Err("文件路径列表为空".to_owned());
                            }
                            platform::write_clipboard_files(&paths)?
                        }
                    };
                    if let Some(s) = &store {
                        let _ = s.touch_item(item_id);
                        let list = s.list_recent(limit).ok();
                        return Ok::<(u64, Option<Vec<ClipboardItem>>), String>((seq, list));
                    }
                    Ok((seq, None))
                })
                .await;

                match write_result {
                    Ok(Ok((seq, list))) => {
                        ignore_sequence.set(seq);
                        if let Some(updated) = list {
                            items.set(updated);
                        }
                        if should_paste && target_hwnd != 0 {
                            let _ = blocking(move || {
                                platform::paste_to_window(target_hwnd);
                            })
                            .await;
                        }
                    }
                    Ok(Err(err)) => {
                        eprintln!("clipboard write failed: {err}");
                    }
                    Err(err) => {
                        eprintln!("clipboard write task failed: {err}");
                    }
                }
            });
        });
    }

    fn toggle_pin(&self, id: i64) {
        let Some(store) = self.store.clone() else {
            return;
        };
        let items = self.items;
        let limit = self.max_items.get_untracked();
        self.owner.run(|| {
            spawn(async move {
                if let Ok(Ok(list)) = blocking(move || {
                    let _ = store.toggle_pin(id);
                    store.list_recent(limit)
                })
                .await
                {
                    items.set(list);
                }
            });
        });
    }

    fn delete_item(&self, id: i64) {
        let Some(store) = self.store.clone() else {
            return;
        };
        let items = self.items;
        let limit = self.max_items.get_untracked();
        self.owner.run(|| {
            spawn(async move {
                if let Ok(Ok(list)) = blocking(move || {
                    let _ = store.delete_item(id);
                    store.list_recent(limit)
                })
                .await
                {
                    items.set(list);
                }
            });
        });
    }

    fn clear_history(&self, include_pinned: bool) {
        let Some(store) = self.store.clone() else {
            return;
        };
        let items = self.items;
        let limit = self.max_items.get_untracked();
        self.owner.run(|| {
            spawn(async move {
                if let Ok(Ok(list)) = blocking(move || {
                    let _ = store.clear(include_pinned);
                    store.list_recent(limit)
                })
                .await
                {
                    items.set(list);
                }
            });
        });
    }
}

impl Extension for ClipboardExtension {
    fn id(&self) -> &'static str {
        "clipboard"
    }

    fn name(&self) -> &'static str {
        "Clipboard"
    }

    fn subtitle(&self) -> &'static str {
        "扩展 · 剪贴板历史"
    }

    fn keywords(&self) -> Vec<String> {
        vec![
            "clipboard".to_owned(),
            "paste".to_owned(),
            "history".to_owned(),
            "jianqieban".to_owned(),
            "剪贴板".to_owned(),
            "历史".to_owned(),
            "图片".to_owned(),
            "文件".to_owned(),
            "文件夹".to_owned(),
        ]
    }

    /// 按用户要求不设默认快捷键，由用户在设置「快捷键」页自行配置。
    fn default_hotkey(&self) -> Option<&'static str> {
        None
    }

    fn command_prefixes(&self) -> &'static [&'static str] {
        &["cb", "clip"]
    }

    fn action_hint(&self) -> &'static str {
        "打开"
    }

    fn execute(&self, arg: Option<String>) {
        self.show_window();
        if let Some(keyword) = arg.filter(|s| !s.trim().is_empty()) {
            self.query.set(keyword);
        }
    }

    fn toggle(&self) {
        if self.open.get_untracked() {
            let state = self
                .window_ref
                .with_untracked(|win| win.as_ref().and_then(|w| w.state()));
            if let Some(state) = state {
                if !state.visible || state.minimized || !state.focused {
                    self.show_window();
                } else {
                    self.hide_window();
                }
                return;
            }
            self.hide_window();
        } else {
            self.show_window();
        }
    }

    fn render_window(&self) -> Option<AnyElement> {
        let ext_close = self.clone();
        let ext_apply = self.clone();
        let ext_pin = self.clone();
        let ext_del = self.clone();
        let store_for_preview = self.store.clone();
        let owner = self.owner;

        Some(
            window::clipboard_window(
                self.open,
                self.window_ref,
                self.items,
                self.query,
                self.selected_index,
                self.active_tab,
                self.auto_paste,
                store_for_preview,
                owner,
                Rc::new(move || ext_close.hide_window()),
                Rc::new(move |item| ext_apply.apply_item(item)),
                Rc::new(move |id| ext_pin.toggle_pin(id)),
                Rc::new(move |id| ext_del.delete_item(id)),
            )
            .into_element(),
        )
    }

    fn has_settings(&self) -> bool {
        true
    }

    fn settings_icon(&self) -> AnyElement {
        clipboard_icon(16.0).into_element()
    }

    fn render_settings(&self) -> Option<AnyElement> {
        let enabled = self.enabled;
        let auto_paste = self.auto_paste;
        let max_items = self.max_items;
        let items = self.items;
        let item_count = computed(move || items.with(Vec::len));
        let db_path_label = self
            .store
            .as_ref()
            .map(|s| s.db_path().display().to_string())
            .unwrap_or_else(|| "数据库初始化失败".to_owned());
        let assets_dir_label = self
            .store
            .as_ref()
            .map(|s| s.assets_dir().display().to_string())
            .unwrap_or_else(|| "附件目录不可用".to_owned());
        let ext_prune = self.clone();
        let ext_clear = self.clone();

        Some(settings::render_clipboard_settings(
            enabled,
            auto_paste,
            max_items,
            item_count,
            db_path_label,
            assets_dir_label,
            move |next| {
                enabled.set(next);
                save_enabled(next);
            },
            move |next| {
                auto_paste.set(next);
                save_auto_paste(next);
            },
            move |next| {
                max_items.set(next);
                save_max_items(next);
                if let Some(store) = ext_prune.store.clone() {
                    spawn(async move {
                        let _ = blocking(move || store.prune(next)).await;
                    });
                }
                ext_prune.reload_async();
            },
            move |include_pinned| {
                ext_clear.clear_history(include_pinned);
            },
        ))
    }
}
