//! 快捷入口（文件夹、文件、常用链接）的数据模型、解析与持久化。

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use nsh_core::prelude::*;
use nsh_core::storage::Storage;

use crate::apps::{AppEntry, EntryKind};

const STORAGE_KEY_QUICK_ENTRIES: &str = "quick_entries";

/// 快捷入口类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuickEntryKind {
    Folder,
    File,
    Link,
}

impl QuickEntryKind {
    /// 序列化使用的类型标记。
    const fn as_tag(self) -> &'static str {
        match self {
            QuickEntryKind::Folder => "folder",
            QuickEntryKind::File => "file",
            QuickEntryKind::Link => "link",
        }
    }

    /// 从序列化标记恢复类型。
    fn from_tag(tag: &str) -> Option<Self> {
        match tag {
            "folder" => Some(QuickEntryKind::Folder),
            "file" => Some(QuickEntryKind::File),
            "link" => Some(QuickEntryKind::Link),
            _ => None,
        }
    }

    /// 界面展示的中文类型名称。
    pub const fn label(self) -> &'static str {
        match self {
            QuickEntryKind::Folder => "文件夹",
            QuickEntryKind::File => "文件",
            QuickEntryKind::Link => "链接",
        }
    }

    /// 转换为启动器统一的条目类型。
    pub const fn into_entry_kind(self) -> EntryKind {
        match self {
            QuickEntryKind::Folder => EntryKind::Folder,
            QuickEntryKind::File => EntryKind::File,
            QuickEntryKind::Link => EntryKind::Link,
        }
    }
}

/// 一条用户配置的快捷入口。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickEntry {
    pub id: String,
    pub kind: QuickEntryKind,
    pub name: String,
    pub target: String,
}

/// 批量添加操作的结果统计。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AddResult {
    pub added: usize,
    pub skipped: usize,
    pub invalid: usize,
}

/// 从本地存储读取全部快捷入口。
pub fn load_quick_entries() -> Vec<QuickEntry> {
    let Some(raw) = Storage::get_item(STORAGE_KEY_QUICK_ENTRIES) else {
        return Vec::new();
    };
    deserialize_entries(&raw)
}

/// 将快捷入口列表持久化到本地存储。
pub fn save_quick_entries(entries: &[QuickEntry]) {
    let serialized = serialize_entries(entries);
    let _ = Storage::set_item(STORAGE_KEY_QUICK_ENTRIES, serialized);
}

/// 将用户配置的快捷入口转换为启动器可检索的 `AppEntry`。
pub fn to_app_entries(entries: &[QuickEntry]) -> Vec<AppEntry> {
    entries
        .iter()
        .map(|entry| {
            let mut keywords = vec![
                entry.kind.label().to_owned(),
                entry.target.to_lowercase(),
            ];
            if entry.kind == QuickEntryKind::Link {
                keywords.push("url".to_owned());
                keywords.push("web".to_owned());
                keywords.push("link".to_owned());
            }
            AppEntry {
                id: SharedString::from(crate::bindings::quick_entry_id(&entry.id)),
                name: SharedString::from(entry.name.clone()),
                subtitle: SharedString::from(entry.kind.label()),
                launch_target: entry.target.clone(),
                keywords,
                icon: None,
                kind: entry.kind.into_entry_kind(),
            }
        })
        .collect()
}

/// 根据快捷入口类型调用系统默认程序打开目标。
pub fn open_quick_entry(kind: EntryKind, target: &str) {
    if matches!(kind, EntryKind::Folder | EntryKind::File | EntryKind::Link)
        && let Err(err) = crate::apps::launch_app(target)
    {
        eprintln!("打开快捷入口失败 ({target}): {err}");
    }
}

/// 将拖放事件提供的 `file://` URI 列表解析并添加到快捷入口。
pub fn add_dropped_uris(entries: Signal<Vec<QuickEntry>>, uris: &[String]) -> AddResult {
    let mut paths = Vec::with_capacity(uris.len());
    let mut invalid = 0usize;
    for uri in uris {
        if let Some(path) = file_uri_to_path(uri) {
            paths.push(path);
        } else {
            invalid += 1;
        }
    }
    let mut result = add_paths(entries, paths);
    result.invalid += invalid;
    result
}

/// 将本地路径列表（文件或文件夹）添加到快捷入口。
pub fn add_paths(entries: Signal<Vec<QuickEntry>>, paths: Vec<PathBuf>) -> AddResult {
    let candidates: Vec<(QuickEntryKind, String, String)> = paths
        .into_iter()
        .filter_map(|path| classify_local_path(&path))
        .collect();
    let total_input = candidates.len();
    let result = insert_candidates(entries, candidates);
    if total_input == 0 {
        return result;
    }
    result
}

/// 解析粘贴或手动输入的文本（支持链接与本地路径，支持多行），并添加到快捷入口。
pub fn add_from_text(entries: Signal<Vec<QuickEntry>>, text: &str) -> AddResult {
    let mut candidates = Vec::new();
    let mut invalid = 0usize;

    for raw_line in text.lines() {
        let trimmed = strip_surrounding_quotes(raw_line.trim());
        if trimmed.is_empty() {
            continue;
        }

        if is_http_url(trimmed) {
            let target = trimmed.to_owned();
            let name = default_name_for_url(&target);
            candidates.push((QuickEntryKind::Link, name, target));
        } else if trimmed.starts_with("file://") {
            if let Some(path) = file_uri_to_path(trimmed) {
                if let Some(item) = classify_local_path(&path) {
                    candidates.push(item);
                } else {
                    invalid += 1;
                }
            } else {
                invalid += 1;
            }
        } else {
            let path = Path::new(trimmed);
            if let Some(item) = classify_local_path(path) {
                candidates.push(item);
            } else {
                invalid += 1;
            }
        }
    }

    let mut result = insert_candidates(entries, candidates);
    result.invalid += invalid;
    result
}

/// 修改指定快捷入口的显示名称（用于搜索匹配）。
pub fn rename_entry(entries: Signal<Vec<QuickEntry>>, id: &str, new_name: &str) {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return;
    }
    let mut updated = false;
    entries.update(|list| {
        if let Some(item) = list.iter_mut().find(|item| item.id == id)
            && item.name != trimmed
        {
            item.name = trimmed.to_owned();
            updated = true;
        }
    });
    if updated {
        entries.with_untracked(|list| save_quick_entries(list));
    }
}

/// 删除指定快捷入口。
pub fn remove_entry(entries: Signal<Vec<QuickEntry>>, id: &str) {
    let mut removed = false;
    entries.update(|list| {
        let before = list.len();
        list.retain(|item| item.id != id);
        removed = list.len() != before;
    });
    if removed {
        entries.with_untracked(|list| save_quick_entries(list));
    }
}

fn insert_candidates(
    entries: Signal<Vec<QuickEntry>>,
    candidates: Vec<(QuickEntryKind, String, String)>,
) -> AddResult {
    if candidates.is_empty() {
        return AddResult::default();
    }

    let mut result = AddResult::default();
    entries.update(|list| {
        let mut existing: HashSet<String> = list
            .iter()
            .map(|item| dedupe_key(item.kind, &item.target))
            .collect();

        let mut new_items = Vec::new();
        for (kind, name, target) in candidates {
            let key = dedupe_key(kind, &target);
            if !existing.insert(key.clone()) {
                result.skipped += 1;
                continue;
            }

            new_items.push(QuickEntry {
                id: format!("quick:{}:{}", kind.as_tag(), key),
                kind,
                name,
                target,
            });
            result.added += 1;
        }
        if !new_items.is_empty() {
            list.splice(0..0, new_items);
        }
    });

    if result.added > 0 {
        entries.with_untracked(|list| save_quick_entries(list));
    }
    result
}

fn classify_local_path(path: &Path) -> Option<(QuickEntryKind, String, String)> {
    let metadata = std::fs::metadata(path).ok()?;
    let kind = if metadata.is_dir() {
        QuickEntryKind::Folder
    } else {
        QuickEntryKind::File
    };
    let target = path.to_string_lossy().into_owned();
    let name = default_name_for_path(path);
    Some((kind, name, target))
}

fn strip_surrounding_quotes(value: &str) -> &str {
    if value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')))
    {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

fn is_http_url(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://"))
        && !value.chars().any(char::is_whitespace)
}

fn default_name_for_path(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

fn default_name_for_url(url: &str) -> String {
    let without_scheme = url
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(url);
    let trimmed = without_scheme.trim_end_matches('/');
    if trimmed.is_empty() {
        url.to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn dedupe_key(kind: QuickEntryKind, target: &str) -> String {
    let trimmed = target.trim();
    match kind {
        QuickEntryKind::Link => trimmed.to_owned(),
        QuickEntryKind::Folder | QuickEntryKind::File => {
            #[cfg(target_os = "windows")]
            {
                trimmed.replace('/', "\\").to_lowercase()
            }
            #[cfg(not(target_os = "windows"))]
            {
                trimmed.to_owned()
            }
        }
    }
}

/// 将 `file://` URI 解码为本地文件路径。
pub fn file_uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let (host, raw_path) = if rest.starts_with('/') {
        ("", rest)
    } else if let Some((h, p)) = rest.split_once('/') {
        (h, p)
    } else {
        return None;
    };

    let decoded_path = percent_decode(raw_path)?;
    #[cfg(target_os = "windows")]
    {
        if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
            let win_path = decoded_path.replace('/', "\\");
            return Some(PathBuf::from(format!("\\\\{host}\\{win_path}")));
        }
        let stripped = decoded_path.strip_prefix('/').unwrap_or(&decoded_path);
        if stripped.is_empty() {
            return None;
        }
        Some(PathBuf::from(stripped.replace('/', "\\")))
    }
    #[cfg(not(target_os = "windows"))]
    {
        if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
            return None;
        }
        if decoded_path.starts_with('/') {
            Some(PathBuf::from(decoded_path))
        } else {
            Some(PathBuf::from(format!("/{decoded_path}")))
        }
    }
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut idx = 0;
    while idx < bytes.len() {
        if bytes[idx] == b'%' {
            if idx + 2 >= bytes.len() {
                return None;
            }
            let hi = from_hex(bytes[idx + 1])?;
            let lo = from_hex(bytes[idx + 2])?;
            out.push((hi << 4) | lo);
            idx += 3;
        } else {
            out.push(bytes[idx]);
            idx += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn from_hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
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

fn serialize_entries(entries: &[QuickEntry]) -> String {
    entries
        .iter()
        .map(|entry| {
            format!(
                "{}\t{}\t{}",
                entry.kind.as_tag(),
                escape_field(&entry.name),
                escape_field(&entry.target)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn deserialize_entries(raw: &str) -> Vec<QuickEntry> {
    let mut entries = Vec::new();
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.splitn(3, '\t');
        let (Some(tag), Some(raw_name), Some(raw_target)) =
            (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Some(kind) = QuickEntryKind::from_tag(tag) else {
            continue;
        };
        let name = unescape_field(raw_name);
        let target = unescape_field(raw_target);
        if name.trim().is_empty() || target.trim().is_empty() {
            continue;
        }
        let key = dedupe_key(kind, &target);
        entries.push(QuickEntry {
            id: format!("quick:{}:{}", kind.as_tag(), key),
            kind,
            name,
            target,
        });
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_serialization_preserves_special_chars() {
        let items = vec![
            QuickEntry {
                id: "quick:folder:c:\\work".to_owned(),
                kind: QuickEntryKind::Folder,
                name: "工作\t目录".to_owned(),
                target: "C:\\work\\project".to_owned(),
            },
            QuickEntry {
                id: "quick:link:https://example.com".to_owned(),
                kind: QuickEntryKind::Link,
                name: "示例站点".to_owned(),
                target: "https://example.com/docs".to_owned(),
            },
        ];

        let encoded = serialize_entries(&items);
        let decoded = deserialize_entries(&encoded);
        assert_eq!(decoded.len(), 2);
        assert_eq!(decoded[0].kind, QuickEntryKind::Folder);
        assert_eq!(decoded[0].name, "工作\t目录");
        assert_eq!(decoded[0].target, "C:\\work\\project");
        assert_eq!(decoded[1].kind, QuickEntryKind::Link);
        assert_eq!(decoded[1].target, "https://example.com/docs");
    }

    #[test]
    fn decodes_file_uri_with_spaces_and_unicode() {
        let uri = "file:///C:/Users/Test/%E6%96%87%E6%A1%A3/my%20file.txt";
        let path = file_uri_to_path(uri).expect("should parse file uri");
        #[cfg(target_os = "windows")]
        assert_eq!(path, PathBuf::from("C:\\Users\\Test\\文档\\my file.txt"));
        #[cfg(not(target_os = "windows"))]
        assert_eq!(path, PathBuf::from("/C:/Users/Test/文档/my file.txt"));
    }

    #[test]
    fn validates_http_urls_and_default_names() {
        assert!(is_http_url("https://github.com/longbridge/nsh"));
        assert!(!is_http_url("ftp://example.com"));
        assert!(!is_http_url("https://example.com with space"));
        assert_eq!(
            default_name_for_url("https://github.com/longbridge/nsh/"),
            "github.com/longbridge/nsh"
        );
    }
}
