//! Cross-platform application discovery, filtering, and launching.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use ib_matcher::matcher::{IbMatcher, PinyinMatchConfig};
use ib_matcher::pinyin::PinyinNotation;
use nsh_core::element::ImageSrc;
use nsh_core::prelude::SharedString;

/// 启动器条目类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EntryKind {
    #[default]
    App,
    Folder,
    File,
    Link,
    Extension,
    Command,
}

impl EntryKind {
    /// 界面展示的中文类型标签。
    pub const fn label(self) -> &'static str {
        match self {
            EntryKind::App => "应用",
            EntryKind::Folder => "文件夹",
            EntryKind::File => "文件",
            EntryKind::Link => "链接",
            EntryKind::Extension => "扩展",
            EntryKind::Command => "指令",
        }
    }
}

/// A launchable application or quick entry indexed by the launcher.
#[derive(Debug, Clone, PartialEq)]
pub struct AppEntry {
    pub id: SharedString,
    pub name: SharedString,
    pub subtitle: SharedString,
    pub launch_target: String,
    pub keywords: Vec<String>,
    pub icon: Option<ImageSrc>,
    pub kind: EntryKind,
}

/// Scans installed applications for the current platform.
pub fn scan_installed_apps() -> Vec<AppEntry> {
    // 在后台扫描线程预先初始化静态拼音词典，避免启动器首次按键输入时产生冷启动延迟。
    warmup_pinyin_matcher();

    let mut scanned = {
        #[cfg(target_os = "macos")]
        {
            macos::scan_apps()
        }
        #[cfg(target_os = "windows")]
        {
            windows::scan_apps()
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            Vec::new()
        }
    };
    for app in &mut scanned {
        app.id = SharedString::from(crate::bindings::app_entry_id(&app.id));
    }
    scanned
}

fn build_pinyin_matcher(query: &str) -> IbMatcher<'_> {
    IbMatcher::builder(query)
        .pinyin(PinyinMatchConfig::notations(
            PinyinNotation::Ascii | PinyinNotation::AsciiFirstLetter,
        ))
        .is_pattern_partial(true)
        .build()
}

fn warmup_pinyin_matcher() {
    let _ = build_pinyin_matcher("a");
}

/// Loads application icons in batch for the given `launch_target` values.
pub fn load_app_icons(targets: Vec<String>) -> Vec<(String, ImageSrc)> {
    #[cfg(target_os = "macos")]
    {
        macos::load_icons(targets)
    }
    #[cfg(target_os = "windows")]
    {
        windows::load_icons(targets)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = targets;
        Vec::new()
    }
}

/// Launches the given application target on the current platform.
pub fn launch_app(target: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        macos::open_app(target)
    }
    #[cfg(target_os = "windows")]
    {
        windows::open_app(target)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = target;
        Err("当前平台暂未实现应用启动".to_owned())
    }
}

pub fn filter_apps(apps: &[AppEntry], query: &str) -> Vec<AppEntry> {
    filter_apps_with_bindings(apps, query, &crate::bindings::EntryBindings::default())
}

/// 根据 `query` 与用户自定义别名（`bindings`）过滤并排序 `apps`。
///
/// 排序优先级：
/// 0. 别名精确匹配（255）/ 别名前缀匹配（150）
/// 1. 名称前缀直接匹配（100）
/// 2. 名称起始处拼音匹配：全拼、首字母或混拼（90）
/// 3. 英文单词首字母前缀匹配（80）
/// 4. 名称包含子串匹配（60）
/// 5. 名称内部拼音匹配（55）
/// 6. 关键词包含或拼音匹配（40）
/// 7. 名称有序子序列模糊匹配（20）
pub fn filter_apps_with_bindings(
    apps: &[AppEntry],
    query: &str,
    bindings: &crate::bindings::EntryBindings,
) -> Vec<AppEntry> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return apps.to_vec();
    }

    let q = trimmed.to_lowercase();
    let matcher = build_pinyin_matcher(&q);
    let mut scored: Vec<(u8, String, usize)> = Vec::new();

    for (idx, app) in apps.iter().enumerate() {
        let name_lower = app.name.to_lowercase();
        let alias = bindings.alias_of(app.id.as_ref());
        if let Some(score) = match_score(app, &name_lower, alias, &q, &matcher) {
            scored.push((score, name_lower, idx));
        }
    }

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored
        .into_iter()
        .map(|(_, _, idx)| apps[idx].clone())
        .collect()
}

fn match_score(
    app: &AppEntry,
    name_lower: &str,
    alias: Option<&str>,
    query_lower: &str,
    matcher: &IbMatcher<'_>,
) -> Option<u8> {
    if let Some(alias_text) = alias {
        if alias_text == query_lower {
            return Some(255);
        }
        if alias_text.starts_with(query_lower) {
            return Some(150);
        }
    }

    if name_lower.starts_with(query_lower) {
        return Some(100);
    }

    let pinyin_match = matcher.find(app.name.as_ref());
    if let Some(ref m) = pinyin_match
        && m.start() == 0
    {
        return Some(90);
    }

    if matches_word_initials(name_lower, query_lower) {
        return Some(80);
    }

    if name_lower.contains(query_lower) {
        return Some(60);
    }

    if pinyin_match.is_some() {
        return Some(55);
    }

    if app
        .keywords
        .iter()
        .any(|kw| kw.contains(query_lower) || matcher.is_match(kw.as_str()))
    {
        return Some(40);
    }

    if is_subsequence(query_lower, name_lower) {
        return Some(20);
    }

    None
}

/// Matches query against the initials of words in `name_lower` (e.g. `"vsc"` -> `"visual studio code"`).
fn matches_word_initials(name_lower: &str, query_lower: &str) -> bool {
    let initials: String = name_lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.chars().next())
        .collect();

    !initials.is_empty() && initials.starts_with(query_lower)
}

/// Returns true if all chars of `needle` appear in `haystack` in order.
fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut haystack_chars = haystack.chars();
    for nc in needle.chars() {
        if !haystack_chars.any(|hc| hc == nc) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_app(name: &str, keywords: &[&str]) -> AppEntry {
        AppEntry {
            id: SharedString::from(name.to_owned()),
            name: SharedString::from(name.to_owned()),
            subtitle: SharedString::from("应用"),
            launch_target: format!("shell:AppsFolder\\{name}"),
            keywords: keywords.iter().map(|k| (*k).to_owned()).collect(),
            icon: None,
            kind: EntryKind::App,
        }
    }

    #[test]
    fn empty_query_returns_all_apps() {
        let apps = vec![sample_app("Alpha", &[]), sample_app("Beta", &[])];
        let result = filter_apps(&apps, "   ");
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn ranks_prefix_before_initials_before_substring_before_subsequence() {
        let apps = vec![
            sample_app("My NotePad Plus", &[]),
            sample_app("Nerd Terminal Pad", &[]),
            sample_app("Notepad", &[]),
            sample_app("Visual Studio Code", &[]),
            sample_app("Very Simple Calculator", &[]),
        ];

        let note_results = filter_apps(&apps, "note");
        assert_eq!(note_results[0].name.as_ref(), "Notepad");
        assert_eq!(note_results[1].name.as_ref(), "My NotePad Plus");

        let vsc_results = filter_apps(&apps, "vsc");
        assert_eq!(vsc_results.len(), 2);
        assert_eq!(vsc_results[0].name.as_ref(), "Very Simple Calculator");
        assert_eq!(vsc_results[1].name.as_ref(), "Visual Studio Code");
    }

    #[test]
    fn matches_keywords_case_insensitively() {
        let apps = vec![sample_app("Edge", &["microsoft", "browser"])];
        let result = filter_apps(&apps, "BROW");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].name.as_ref(), "Edge");
    }

    #[test]
    fn matches_chinese_pinyin_initials_full_and_mixed() {
        let apps = vec![
            sample_app("企业微信", &[]),
            sample_app("微信", &[]),
            sample_app("腾讯会议", &[]),
            sample_app("网易云音乐", &[]),
        ];

        // 首字母匹配：名称起始处命中的（"微信"）排在中间命中的（"企业微信"）之前。
        let wx_results = filter_apps(&apps, "wx");
        assert_eq!(wx_results.len(), 2);
        assert_eq!(wx_results[0].name.as_ref(), "微信");
        assert_eq!(wx_results[1].name.as_ref(), "企业微信");

        // 全拼及不完整音节前缀匹配。
        assert_eq!(filter_apps(&apps, "weixin")[0].name.as_ref(), "微信");
        assert_eq!(filter_apps(&apps, "tengx")[0].name.as_ref(), "腾讯会议");

        // 全拼 + 首字母混拼（"wxin" -> "微信"，"tengxhy" -> "腾讯会议"）。
        assert_eq!(filter_apps(&apps, "wxin")[0].name.as_ref(), "微信");
        assert_eq!(filter_apps(&apps, "tengxhy")[0].name.as_ref(), "腾讯会议");

        // 多字首字母连续匹配（"wyyyy" -> "网易云音乐"）。
        assert_eq!(filter_apps(&apps, "wyyyy")[0].name.as_ref(), "网易云音乐");
    }

    #[test]
    fn matches_polyphone_pinyin_characters() {
        let apps = vec![sample_app("重庆政务", &[]), sample_app("音乐播放器", &[])];

        assert_eq!(filter_apps(&apps, "cq")[0].name.as_ref(), "重庆政务");
        assert_eq!(filter_apps(&apps, "zq")[0].name.as_ref(), "重庆政务");
        assert_eq!(filter_apps(&apps, "yybfq")[0].name.as_ref(), "音乐播放器");
    }
}
