//! 全局快捷键的持久化、格式化与按键事件转换。

use nsh_core::KeyEvent;
use nsh_core::desktop::Shortcut;
use nsh_core::element::desktop::{register_global_shortcut, unregister_global_shortcut};
use nsh_core::element::{Os, os};
use nsh_core::keymap::Modifiers;
use nsh_core::prelude::*;
use nsh_core::storage::Storage;

/// 主窗口全局快捷键默认值。
pub const DEFAULT_LAUNCHER_SHORTCUT: &str = "alt+space";

const STORAGE_KEY_LAUNCHER_SHORTCUT: &str = "launcher_shortcut";
const STORAGE_KEY_DEFAULTS_SEEDED: &str = "entry_bindings_seeded";

/// 若首次运行尚未初始化默认条目快捷键，则预置扩展或核心条目的默认快捷键。
pub fn ensure_default_entry_bindings(defaults: &[(String, &str)]) -> crate::bindings::EntryBindings {
    let mut bindings = crate::bindings::load_bindings();
    if Storage::get_item(STORAGE_KEY_DEFAULTS_SEEDED).is_none() {
        let mut changed = false;
        for (entry_id, hotkey) in defaults {
            if bindings.hotkey_of(entry_id).is_none() {
                bindings.set_hotkey(entry_id, Some((*hotkey).to_owned()));
                changed = true;
            }
        }
        if changed {
            crate::bindings::save_bindings(&bindings);
        }
        let _ = Storage::set_item(STORAGE_KEY_DEFAULTS_SEEDED, "1");
    }
    bindings
}

/// 启动时批量注册全部已绑定全局快捷键的条目。
pub fn register_all_entry_hotkeys<F>(bindings: &crate::bindings::EntryBindings, on_trigger: F)
where
    F: Fn(&str) + Copy + 'static,
{
    for (entry_id, hotkey) in bindings.hotkey_entries() {
        let id = entry_id.clone();
        drop(register_global_shortcut(&hotkey, move || on_trigger(&id)));
    }
}

/// 清除指定条目的全局快捷键并持久化。
pub fn clear_entry_hotkey(bindings: Signal<crate::bindings::EntryBindings>, entry_id: &str) {
    let old_hotkey = bindings.with_untracked(|map| map.hotkey_of(entry_id).map(str::to_owned));
    if let Some(old) = old_hotkey {
        unregister_global_shortcut(&old);
    }
    bindings.update(|map| {
        map.set_hotkey(entry_id, None);
        crate::bindings::save_bindings(map);
    });
}

/// 更新或绑定指定条目的全局快捷键：包含与主窗口快捷键、其他条目快捷键的冲突检测及失败回滚。
pub fn update_entry_hotkey<F, FName>(
    owner: Owner,
    bindings: Signal<crate::bindings::EntryBindings>,
    launcher_shortcut: Signal<String>,
    error_signal: Signal<Option<String>>,
    entry_id: String,
    new_shortcut: String,
    resolve_name: FName,
    on_trigger: F,
) where
    F: Fn(&str) + Copy + 'static,
    FName: Fn(&str) -> String + Copy + 'static,
{
    let normalized = new_shortcut.trim().to_lowercase();
    let old_shortcut = bindings.with_untracked(|map| map.hotkey_of(&entry_id).map(str::to_owned));

    if old_shortcut.as_deref() == Some(normalized.as_str()) {
        error_signal.set(None);
        return;
    }

    if normalized.eq_ignore_ascii_case(&launcher_shortcut.get_untracked()) {
        let label = format_shortcut_label(&normalized);
        error_signal.set(Some(format!(
            "快捷键 {label} 已被「显示主窗口」占用，请使用其他组合"
        )));
        return;
    }

    let conflict_id = bindings.with_untracked(|map| {
        map.find_entry_by_hotkey(&normalized)
            .filter(|other| *other != entry_id.as_str())
            .map(str::to_owned)
    });
    if let Some(other_id) = conflict_id {
        let label = format_shortcut_label(&normalized);
        let conflict_name = resolve_name(&other_id);
        error_signal.set(Some(format!(
            "快捷键 {label} 已被「{conflict_name}」占用，请先清除后再绑定"
        )));
        return;
    }

    if let Some(ref old) = old_shortcut {
        unregister_global_shortcut(old);
    }

    let trigger_id = entry_id.clone();
    let answer = owner.run(|| {
        register_global_shortcut(&normalized, move || {
            on_trigger(&trigger_id);
        })
    });

    owner.run(|| {
        spawn(async move {
            if answer.await {
                bindings.update(|map| {
                    map.set_hotkey(&entry_id, Some(normalized));
                    crate::bindings::save_bindings(map);
                });
                error_signal.set(None);
            } else {
                if let Some(old) = old_shortcut {
                    let rollback_id = entry_id.clone();
                    drop(owner.run(|| {
                        register_global_shortcut(&old, move || {
                            on_trigger(&rollback_id);
                        })
                    }));
                }
                let label = format_shortcut_label(&normalized);
                error_signal.set(Some(format!(
                    "快捷键 {label} 已被系统或其他应用占用，请尝试其他组合"
                )));
            }
        });
    });
}

/// 从本地存储读取主窗口快捷键，若未设置或格式无效则返回默认值。
pub fn load_launcher_shortcut() -> String {
    let is_mac = cfg!(target_os = "macos");
    if let Some(saved) = Storage::get_item(STORAGE_KEY_LAUNCHER_SHORTCUT)
        && Shortcut::parse(&saved, is_mac).is_ok()
    {
        return saved;
    }
    DEFAULT_LAUNCHER_SHORTCUT.to_owned()
}

/// 将主窗口快捷键写入本地存储。
pub fn save_launcher_shortcut(shortcut: &str) {
    let _ = Storage::set_item(STORAGE_KEY_LAUNCHER_SHORTCUT, shortcut);
}

/// 更新主窗口全局快捷键：在 `owner` 生命周期下先检查条目冲突，再注销旧热键并尝试注册新热键，
/// 失败时自动回滚并写入错误提示。
pub fn update_launcher_shortcut<F1, F2, FName>(
    owner: Owner,
    launcher_shortcut: Signal<String>,
    entry_bindings: Signal<crate::bindings::EntryBindings>,
    shortcut_error: Signal<Option<String>>,
    new_shortcut: String,
    resolve_name: FName,
    on_trigger: F1,
    on_applied: F2,
) where
    F1: Fn() + Copy + 'static,
    F2: Fn(&str) + Copy + 'static,
    FName: Fn(&str) -> String + Copy + 'static,
{
    let old_shortcut = launcher_shortcut.get_untracked();
    if new_shortcut == old_shortcut {
        shortcut_error.set(None);
        return;
    }

    let conflict_id = entry_bindings
        .with_untracked(|map| map.find_entry_by_hotkey(&new_shortcut).map(str::to_owned));
    if let Some(other_id) = conflict_id {
        let label = format_shortcut_label(&new_shortcut);
        let conflict_name = resolve_name(&other_id);
        shortcut_error.set(Some(format!(
            "快捷键 {label} 已被「{conflict_name}」占用，请先清除后再绑定"
        )));
        return;
    }

    unregister_global_shortcut(&old_shortcut);
    let answer = owner.run(|| register_global_shortcut(&new_shortcut, on_trigger));
    owner.run(|| {
        spawn(async move {
            if answer.await {
                launcher_shortcut.set(new_shortcut.clone());
                save_launcher_shortcut(&new_shortcut);
                shortcut_error.set(None);
                on_applied(&new_shortcut);
            } else {
                drop(owner.run(|| register_global_shortcut(&old_shortcut, on_trigger)));
                let label = format_shortcut_label(&new_shortcut);
                shortcut_error.set(Some(format!(
                    "快捷键 {label} 已被系统或其他应用占用，请尝试其他组合"
                )));
            }
        });
    });
}

/// 将内部快捷键字符串格式化为当前系统可读的显示标签（如 `Alt+Space` 或 `⌥Space`）。
pub fn format_shortcut_label(keystroke: &str) -> String {
    let current_os = os();
    match Shortcut::parse(keystroke, current_os == Os::MacOs) {
        Ok(parsed) => parsed.label_for(current_os),
        Err(_) => keystroke.to_owned(),
    }
}

/// 将当前按住的修饰键格式化为录制预览文本，无修饰键时返回 `None`。
pub fn format_modifiers_preview(modifiers: Modifiers) -> Option<String> {
    format_modifiers_preview_for(modifiers, cfg!(target_os = "macos"))
}

fn format_modifiers_preview_for(modifiers: Modifiers, is_mac: bool) -> Option<String> {
    let mut out = String::new();
    if is_mac {
        if modifiers.ctrl {
            out.push('⌃');
        }
        if modifiers.alt {
            out.push('⌥');
        }
        if modifiers.shift {
            out.push('⇧');
        }
        if modifiers.cmd {
            out.push('⌘');
        }
    } else {
        for (on, name) in [
            (modifiers.ctrl, "Ctrl+"),
            (modifiers.alt, "Alt+"),
            (modifiers.shift, "Shift+"),
            (modifiers.cmd, "Win+"),
        ] {
            if on {
                out.push_str(name);
            }
        }
    }

    if out.is_empty() { None } else { Some(out) }
}

/// 将按键事件转换为规范的 NSH 快捷键字符串。
///
/// - 纯修饰键或 `Escape` 返回 `None`（由调用方决定忽略或取消录制）。
/// - 缺少修饰键的非功能键返回 `Some(Err(...))` 提示。
/// - 合法组合返回 `Some(Ok(canonical))`。
pub fn key_event_to_shortcut(event: &KeyEvent) -> Option<Result<String, &'static str>> {
    if is_modifier_only(&event.key) || event.key == "Escape" || event.key == "Unidentified" {
        return None;
    }

    let (key_name, is_function_key) = extract_key_name(event)?;

    let m = event.modifiers;
    let has_modifier = m.ctrl || m.alt || m.shift || m.cmd;
    if !has_modifier && !is_function_key {
        return Some(Err("请至少包含一个修饰键（如 Alt、Ctrl、Shift）"));
    }

    let mut parts = Vec::new();
    if m.ctrl {
        parts.push("ctrl");
    }
    if m.alt {
        parts.push("alt");
    }
    if m.shift {
        parts.push("shift");
    }
    if m.cmd {
        parts.push("meta");
    }
    parts.push(&key_name);

    let candidate = parts.join("+");
    if Shortcut::parse(&candidate, cfg!(target_os = "macos")).is_ok() {
        Some(Ok(candidate))
    } else {
        Some(Err("不支持该按键作为全局快捷键"))
    }
}

fn is_modifier_only(key: &str) -> bool {
    matches!(
        key,
        "Control" | "Shift" | "Alt" | "Meta" | "Super" | "OS" | "AltGraph"
    )
}

/// 优先使用物理键位 `code`，缺失时回退到逻辑键 `key`，返回 `(规范键名, 是否为 F1..F24 功能键)`。
fn extract_key_name(event: &KeyEvent) -> Option<(String, bool)> {
    let code = event.code.as_str();
    if !code.is_empty() {
        if let Some(mapped) = map_dom_code(code) {
            let is_fn = is_f_key(&mapped);
            return Some((mapped, is_fn));
        }
    }

    let key = event.key.as_str();
    let mapped = match key {
        " " | "Spacebar" => "space".to_owned(),
        "Enter" => "enter".to_owned(),
        "Tab" => "tab".to_owned(),
        "Backspace" => "backspace".to_owned(),
        "Delete" => "delete".to_owned(),
        "Insert" => "insert".to_owned(),
        "ArrowUp" => "up".to_owned(),
        "ArrowDown" => "down".to_owned(),
        "ArrowLeft" => "left".to_owned(),
        "ArrowRight" => "right".to_owned(),
        "Home" => "home".to_owned(),
        "End" => "end".to_owned(),
        "PageUp" => "pageup".to_owned(),
        "PageDown" => "pagedown".to_owned(),
        other => {
            let lower = other.to_ascii_lowercase();
            if is_f_key(&lower) {
                return Some((lower, true));
            }
            let mut chars = other.chars();
            let (Some(c), None) = (chars.next(), chars.next()) else {
                return None;
            };
            let base = unshift_us_char(c).to_ascii_lowercase();
            if !base.is_ascii_graphic() {
                return None;
            }
            base.to_string()
        }
    };
    let is_fn = is_f_key(&mapped);
    Some((mapped, is_fn))
}

fn map_dom_code(code: &str) -> Option<String> {
    if let Some(letter) = code.strip_prefix("Key")
        && letter.len() == 1
    {
        return Some(letter.to_ascii_lowercase());
    }
    if let Some(digit) = code.strip_prefix("Digit")
        && digit.len() == 1
    {
        return Some(digit.to_owned());
    }
    if is_f_key(&code.to_ascii_lowercase()) {
        return Some(code.to_ascii_lowercase());
    }
    let mapped = match code {
        "Space" => "space",
        "Enter" | "NumpadEnter" => "enter",
        "Tab" => "tab",
        "Backspace" => "backspace",
        "Delete" => "delete",
        "Insert" => "insert",
        "ArrowUp" => "up",
        "ArrowDown" => "down",
        "ArrowLeft" => "left",
        "ArrowRight" => "right",
        "Home" => "home",
        "End" => "end",
        "PageUp" => "pageup",
        "PageDown" => "pagedown",
        "Minus" => "-",
        "Equal" => "=",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Backslash" => "\\",
        "Semicolon" => ";",
        "Quote" => "'",
        "Backquote" => "`",
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        _ => return None,
    };
    Some(mapped.to_owned())
}

fn is_f_key(lower: &str) -> bool {
    lower
        .strip_prefix('f')
        .filter(|n| !n.starts_with('0'))
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n))
}

fn unshift_us_char(c: char) -> char {
    match c {
        '~' => '`',
        '!' => '1',
        '@' => '2',
        '#' => '3',
        '$' => '4',
        '%' => '5',
        '^' => '6',
        '&' => '7',
        '*' => '8',
        '(' => '9',
        ')' => '0',
        '_' => '-',
        '+' => '=',
        '{' => '[',
        '}' => ']',
        '|' => '\\',
        ':' => ';',
        '"' => '\'',
        '<' => ',',
        '>' => '.',
        '?' => '/',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_core::element::SharedString;
    use nsh_core::keymap::Modifiers;

    fn make_key_event(key: &str, code: &str, modifiers: Modifiers) -> KeyEvent {
        let mut ev = KeyEvent::default();
        ev.key = SharedString::from(key.to_owned());
        ev.code = SharedString::from(code.to_owned());
        ev.modifiers = modifiers;
        ev
    }

    #[test]
    fn ignores_modifier_only_and_escape() {
        let m = Modifiers {
            alt: true,
            ..Default::default()
        };
        assert_eq!(key_event_to_shortcut(&make_key_event("Alt", "AltLeft", m)), None);
        assert_eq!(
            key_event_to_shortcut(&make_key_event("Escape", "Escape", Modifiers::default())),
            None
        );
    }

    #[test]
    fn rejects_single_non_function_key_without_modifier() {
        let ev = make_key_event("a", "KeyA", Modifiers::default());
        assert!(matches!(key_event_to_shortcut(&ev), Some(Err(_))));
    }

    #[test]
    fn converts_valid_shortcut_combos() {
        let ctrl_shift = Modifiers {
            ctrl: true,
            shift: true,
            ..Default::default()
        };
        assert_eq!(
            key_event_to_shortcut(&make_key_event("K", "KeyK", ctrl_shift)),
            Some(Ok("ctrl+shift+k".to_owned()))
        );

        let alt = Modifiers {
            alt: true,
            ..Default::default()
        };
        assert_eq!(
            key_event_to_shortcut(&make_key_event(" ", "Space", alt)),
            Some(Ok("alt+space".to_owned()))
        );

        // 功能键允许单独作为全局快捷键
        assert_eq!(
            key_event_to_shortcut(&make_key_event("F8", "F8", Modifiers::default())),
            Some(Ok("f8".to_owned()))
        );
    }

    #[test]
    fn formats_held_modifiers_preview() {
        assert_eq!(format_modifiers_preview_for(Modifiers::default(), false), None);

        let mods = Modifiers {
            ctrl: true,
            shift: true,
            ..Default::default()
        };
        assert_eq!(
            format_modifiers_preview_for(mods, false),
            Some("Ctrl+Shift+".to_owned())
        );
        assert_eq!(
            format_modifiers_preview_for(mods, true),
            Some("⌃⇧".to_owned())
        );
    }
}
