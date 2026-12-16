//! 统一条目标识（EntryId）与别名 / 全局快捷键绑定表（EntryBindings）的持久化管理。

use std::collections::HashMap;

use nsh_core::storage::Storage;

const STORAGE_KEY_ENTRY_BINDINGS: &str = "entry_bindings";

/// 单个条目的用户自定义绑定元数据（别名与全局快捷键）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntryBinding {
    pub alias: Option<String>,
    pub hotkey: Option<String>,
}

impl EntryBinding {
    /// 判断该条绑定是否已全部清空。
    pub fn is_empty(&self) -> bool {
        self.alias.is_none() && self.hotkey.is_none()
    }
}

/// 所有条目的绑定注册表：`entry_id -> EntryBinding`。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntryBindings {
    entries: HashMap<String, EntryBinding>,
}

/// 构造应用条目的稳定 `EntryId`。
pub fn app_entry_id(raw: &str) -> String {
    ensure_prefixed("app:", raw)
}

/// 构造快捷入口条目的稳定 `EntryId`。
pub fn quick_entry_id(raw: &str) -> String {
    ensure_prefixed("quick:", raw)
}

/// 构造扩展条目的稳定 `EntryId`。
pub fn extension_entry_id(raw: &str) -> String {
    ensure_prefixed("ext:", raw)
}

/// 构造指令条目的稳定 `EntryId`。
pub fn command_entry_id(raw: &str) -> String {
    ensure_prefixed("cmd:", raw)
}

fn ensure_prefixed(prefix: &str, raw: &str) -> String {
    if raw.starts_with(prefix) {
        raw.to_owned()
    } else {
        format!("{prefix}{raw}")
    }
}

/// 规范化别名输入：去除首尾空白并转为小写；空字符串返回 `None`。
pub fn normalize_alias(raw: &str) -> Option<String> {
    let trimmed = raw.trim().to_lowercase();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

impl EntryBindings {
    /// 获取指定条目的绑定信息。
    pub fn get(&self, entry_id: &str) -> Option<&EntryBinding> {
        self.entries.get(entry_id)
    }

    /// 返回全部绑定记录的只读引用。
    pub fn iter(&self) -> impl Iterator<Item = (&String, &EntryBinding)> {
        self.entries.iter()
    }

    /// 获取指定条目的别名。
    pub fn alias_of(&self, entry_id: &str) -> Option<&str> {
        self.entries
            .get(entry_id)
            .and_then(|binding| binding.alias.as_deref())
    }

    /// 获取指定条目的全局快捷键。
    pub fn hotkey_of(&self, entry_id: &str) -> Option<&str> {
        self.entries
            .get(entry_id)
            .and_then(|binding| binding.hotkey.as_deref())
    }

    /// 设置或清除指定条目的别名。
    pub fn set_alias(&mut self, entry_id: &str, alias: Option<String>) {
        let normalized = alias.and_then(|value| normalize_alias(&value));
        let slot = self.entries.entry(entry_id.to_owned()).or_default();
        slot.alias = normalized;
        if slot.is_empty() {
            self.entries.remove(entry_id);
        }
    }

    /// 设置或清除指定条目的全局快捷键。
    pub fn set_hotkey(&mut self, entry_id: &str, hotkey: Option<String>) {
        let normalized = hotkey
            .map(|value| value.trim().to_lowercase())
            .filter(|value| !value.is_empty());
        let slot = self.entries.entry(entry_id.to_owned()).or_default();
        slot.hotkey = normalized;
        if slot.is_empty() {
            self.entries.remove(entry_id);
        }
    }

    /// 按全局快捷键反查已绑定的 `EntryId`。
    pub fn find_entry_by_hotkey(&self, hotkey: &str) -> Option<&str> {
        let target = hotkey.trim();
        self.entries.iter().find_map(|(entry_id, binding)| {
            binding
                .hotkey
                .as_deref()
                .filter(|registered| registered.eq_ignore_ascii_case(target))
                .map(|_| entry_id.as_str())
        })
    }

    /// 返回所有已绑定全局快捷键的 `(entry_id, hotkey)` 列表。
    pub fn hotkey_entries(&self) -> Vec<(String, String)> {
        self.entries
            .iter()
            .filter_map(|(entry_id, binding)| {
                binding
                    .hotkey
                    .as_ref()
                    .map(|hotkey| (entry_id.clone(), hotkey.clone()))
            })
            .collect()
    }
}

/// 从本地存储读取全部条目绑定表。
pub fn load_bindings() -> EntryBindings {
    let Some(raw) = Storage::get_item(STORAGE_KEY_ENTRY_BINDINGS) else {
        return EntryBindings::default();
    };
    deserialize_bindings(&raw)
}

/// 将条目绑定表持久化到本地存储。
pub fn save_bindings(bindings: &EntryBindings) {
    let serialized = serialize_bindings(bindings);
    let _ = Storage::set_item(STORAGE_KEY_ENTRY_BINDINGS, serialized);
}

fn serialize_bindings(bindings: &EntryBindings) -> String {
    let mut rows: Vec<(&String, &EntryBinding)> = bindings.entries.iter().collect();
    rows.sort_by(|(a, _), (b, _)| a.cmp(b));

    let mut out = String::new();
    for (entry_id, binding) in rows {
        if binding.is_empty() {
            continue;
        }
        out.push_str(&escape_field(entry_id));
        out.push('\t');
        out.push_str(&escape_field(binding.alias.as_deref().unwrap_or("")));
        out.push('\t');
        out.push_str(&escape_field(binding.hotkey.as_deref().unwrap_or("")));
        out.push('\n');
    }
    out
}

fn deserialize_bindings(raw: &str) -> EntryBindings {
    let mut map = EntryBindings::default();
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.splitn(3, '\t');
        let Some(id_raw) = parts.next() else {
            continue;
        };
        let Some(alias_raw) = parts.next() else {
            continue;
        };
        let Some(hotkey_raw) = parts.next() else {
            continue;
        };
        let entry_id = unescape_field(id_raw);
        if entry_id.is_empty() {
            continue;
        }
        let alias = normalize_alias(&unescape_field(alias_raw));
        let hotkey = {
            let value = unescape_field(hotkey_raw).trim().to_lowercase();
            if value.is_empty() { None } else { Some(value) }
        };
        if alias.is_some() || hotkey.is_some() {
            map.entries.insert(entry_id, EntryBinding { alias, hotkey });
        }
    }
    map
}

fn escape_field(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_field(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_id_helpers_do_not_double_prefix() {
        assert_eq!(app_entry_id("C:\\App.exe"), "app:C:\\App.exe");
        assert_eq!(app_entry_id("app:C:\\App.exe"), "app:C:\\App.exe");
        assert_eq!(quick_entry_id("123"), "quick:123");
        assert_eq!(extension_entry_id("translate"), "ext:translate");
        assert_eq!(command_entry_id("open_settings"), "cmd:open_settings");
    }

    #[test]
    fn bindings_roundtrip_and_cleanup() {
        let mut bindings = EntryBindings::default();
        bindings.set_alias("ext:translate", Some("  TR ".to_owned()));
        bindings.set_hotkey("ext:translate", Some("Ctrl+Shift+T".to_owned()));
        bindings.set_alias("app:notepad", Some("np".to_owned()));

        let raw = serialize_bindings(&bindings);
        let decoded = deserialize_bindings(&raw);

        assert_eq!(decoded.alias_of("ext:translate"), Some("tr"));
        assert_eq!(decoded.hotkey_of("ext:translate"), Some("ctrl+shift+t"));
        assert_eq!(
            decoded.find_entry_by_hotkey("CTRL+SHIFT+T"),
            Some("ext:translate")
        );
        assert_eq!(decoded.alias_of("app:notepad"), Some("np"));

        // 清空全部字段后应自动移除该条记录。
        let mut cleaned = decoded;
        cleaned.set_alias("app:notepad", None);
        assert!(cleaned.get("app:notepad").is_none());
    }
}
