//! Cross-platform application discovery, filtering, and launching.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use nsh_core::element::ImageSrc;
use nsh_core::prelude::SharedString;

/// A launchable application indexed by the launcher.
#[derive(Debug, Clone, PartialEq)]
pub struct AppEntry {
    pub id: SharedString,
    pub name: SharedString,
    pub subtitle: SharedString,
    pub launch_target: String,
    pub keywords: Vec<String>,
    pub icon: Option<ImageSrc>,
}

/// Scans installed applications for the current platform.
pub fn scan_installed_apps() -> Vec<AppEntry> {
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

/// Filters and ranks `apps` against `query`.
///
/// Ranking tiers:
/// 1. Name starts with query (100)
/// 2. Word initials or word boundary prefix match (80)
/// 3. Name contains query as substring (60)
/// 4. Keyword contains query as substring (40)
/// 5. Ordered subsequence fuzzy match on name (20)
pub fn filter_apps(apps: &[AppEntry], query: &str) -> Vec<AppEntry> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return apps.to_vec();
    }

    let q = trimmed.to_lowercase();
    let mut scored: Vec<(u8, String, usize)> = Vec::new();

    for (idx, app) in apps.iter().enumerate() {
        if let Some(score) = match_score(app, &q) {
            scored.push((score, app.name.to_lowercase(), idx));
        }
    }

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored
        .into_iter()
        .map(|(_, _, idx)| apps[idx].clone())
        .collect()
}

fn match_score(app: &AppEntry, query_lower: &str) -> Option<u8> {
    let name_lower = app.name.to_lowercase();

    if name_lower.starts_with(query_lower) {
        return Some(100);
    }

    if matches_word_initials(&name_lower, query_lower) {
        return Some(80);
    }

    if name_lower.contains(query_lower) {
        return Some(60);
    }

    if app.keywords.iter().any(|kw| kw.contains(query_lower)) {
        return Some(40);
    }

    if is_subsequence(query_lower, &name_lower) {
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
}
