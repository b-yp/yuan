//! macOS application discovery, incremental metadata/icon caching,
//! zero-encode `ImageSrc::rgba` extraction, and native launching.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

use nsh_core::element::ImageSrc;
use nsh_core::geometry::{Size as NshSize, px};
use nsh_core::prelude::SharedString;
use objc2::rc::Retained;
use objc2_app_kit::NSWorkspace;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo, CGImageByteOrderInfo,
};
use objc2_foundation::{
    NSDictionary, NSLocale, NSNumber, NSPoint, NSRect, NSSize, NSString, ns_string,
};
use serde::{Deserialize, Serialize};

use super::AppEntry;

const ICON_PIXEL_SIZE: usize = 64;
const ICON_DISPLAY_SIZE: f32 = 28.0;
const META_CACHE_FILE: &str = "apps_meta_v1.bin";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedAppMeta {
    bundle_mtime_ns: u128,
    plist_mtime_ns: u128,
    lang: String,
    bundle_id: Option<String>,
    version: String,
    display_name: String,
    keywords: Vec<String>,
    is_background: bool,
}

#[derive(Debug, Clone)]
struct ResolvedApp {
    path: String,
    meta: CachedAppMeta,
}

/// Scans installed macOS applications using bounded directory scopes and an `mtime` disk cache.
pub fn scan_apps() -> Vec<AppEntry> {
    let app_paths = collect_app_bundles();
    if app_paths.is_empty() {
        return Vec::new();
    }

    let preferred_langs = preferred_language_candidates();
    let primary_lang = preferred_langs
        .first()
        .cloned()
        .unwrap_or_else(|| "en".to_owned());

    let mut prev_cache = load_meta_cache();
    let total = app_paths.len();
    let workers = std::thread::available_parallelism()
        .map(|n| n.get().min(8))
        .unwrap_or(4)
        .min(total);
    let chunk_size = total.div_ceil(workers);

    let results: Vec<(String, CachedAppMeta, bool)> = std::thread::scope(|s| {
        let mut handles = Vec::with_capacity(workers);
        for chunk in app_paths.chunks(chunk_size) {
            let cache_ref = &prev_cache;
            let langs_ref = &preferred_langs;
            let lang_ref = &primary_lang;
            handles.push(s.spawn(move || {
                let mut local = Vec::with_capacity(chunk.len());
                for path in chunk {
                    let path_str = path.to_string_lossy().into_owned();
                    let bundle_mtime_ns = path_mtime_ns(path);
                    let plist_mtime_ns = path_mtime_ns(&path.join("Contents/Info.plist"));

                    if let Some(cached) = cache_ref.get(&path_str)
                        && cached.bundle_mtime_ns == bundle_mtime_ns
                        && cached.plist_mtime_ns == plist_mtime_ns
                        && cached.lang == *lang_ref
                    {
                        local.push((path_str, cached.clone(), false));
                        continue;
                    }

                    if let Some(meta) = parse_app_metadata(
                        path,
                        bundle_mtime_ns,
                        plist_mtime_ns,
                        lang_ref,
                        langs_ref,
                    ) {
                        local.push((path_str, meta, true));
                    }
                }
                local
            }));
        }

        let mut merged = Vec::with_capacity(total);
        for handle in handles {
            if let Ok(part) = handle.join() {
                merged.extend(part);
            }
        }
        merged
    });

    let mut cache_dirty = results.len() != prev_cache.len();
    let mut new_cache = HashMap::with_capacity(results.len());
    let mut resolved = Vec::with_capacity(results.len());

    for (path, meta, was_miss) in results {
        if was_miss {
            cache_dirty = true;
        }
        new_cache.insert(path.clone(), meta.clone());
        if !meta.is_background {
            resolved.push(ResolvedApp { path, meta });
        }
    }

    if cache_dirty {
        prev_cache = new_cache;
        save_meta_cache(&prev_cache);
    }

    let deduped = deduplicate_by_bundle_id(resolved);
    let mut apps: Vec<AppEntry> = deduped
        .into_iter()
        .map(|app| AppEntry {
            id: SharedString::from(app.path.clone()),
            name: SharedString::from(app.meta.display_name),
            subtitle: SharedString::from("应用"),
            launch_target: app.path,
            keywords: app.meta.keywords,
            icon: None,
            kind: super::EntryKind::App,
        })
        .collect();

    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

/// Extracts or loads cached RGBA icons directly into `ImageSrc::rgba` without PNG/Base64 overhead.
pub fn load_icons(targets: Vec<String>) -> Vec<(String, ImageSrc)> {
    let icon_cache_dir = cache_root_dir().map(|d| d.join("icons"));
    if let Some(dir) = &icon_cache_dir {
        let _ = fs::create_dir_all(dir);
    }

    let mut out = Vec::with_capacity(targets.len());
    for target in targets {
        let path = Path::new(&target);
        let stamp = compute_icon_stamp(path);
        let cache_file = icon_cache_dir
            .as_ref()
            .map(|dir| dir.join(format!("{:016x}_{:016x}.rgba", hash_str(&target), stamp)));

        if let Some(file) = &cache_file
            && let Some((w, h, pixels)) = read_cached_rgba(file)
        {
            out.push((
                target,
                ImageSrc::rgba(w, h, pixels)
                    .size(NshSize::new(px(ICON_DISPLAY_SIZE), px(ICON_DISPLAY_SIZE))),
            ));
            continue;
        }

        if let Some((w, h, pixels)) = extract_icon_rgba(&target) {
            if let Some(file) = &cache_file {
                write_cached_rgba(file, w, h, &pixels);
            }
            out.push((
                target,
                ImageSrc::rgba(w, h, pixels)
                    .size(NshSize::new(px(ICON_DISPLAY_SIZE), px(ICON_DISPLAY_SIZE))),
            ));
        }
    }
    out
}

/// Launches a macOS `.app` bundle via `/usr/bin/open` without spawning a shell.
pub fn open_app(target: &str) -> Result<(), String> {
    Command::new("open")
        .arg(target)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("启动应用失败: {e}"))
}

fn collect_app_bundles() -> Vec<PathBuf> {
    let mut scopes: Vec<PathBuf> = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/Applications/Utilities"),
        PathBuf::from("/System/Applications"),
        PathBuf::from("/System/Applications/Utilities"),
        PathBuf::from("/System/Volumes/Preboot/Cryptexes/App/System/Applications"),
        PathBuf::from("/System/Library/CoreServices/Applications"),
        PathBuf::from("/System/Library/CoreServices/Finder.app"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        scopes.push(PathBuf::from(home).join("Applications"));
    }

    let mut seen_bundles = HashSet::new();
    let mut visited_dirs = HashSet::new();
    let mut bundles = Vec::new();

    for scope in scopes {
        if scope.extension().is_some_and(|ext| ext == "app") {
            if scope.is_dir() {
                push_unique_bundle(&scope, &mut seen_bundles, &mut bundles);
            }
            continue;
        }
        walk_scope_dir(&scope, 1, &mut visited_dirs, &mut seen_bundles, &mut bundles);
    }

    bundles
}

fn walk_scope_dir(
    dir: &Path,
    depth: usize,
    visited_dirs: &mut HashSet<PathBuf>,
    seen_bundles: &mut HashSet<PathBuf>,
    bundles: &mut Vec<PathBuf>,
) {
    let Ok(canonical) = fs::canonicalize(dir) else {
        return;
    };
    if !canonical.is_dir() || !visited_dirs.insert(canonical.clone()) {
        return;
    }

    let Ok(entries) = fs::read_dir(&canonical) else {
        return;
    };

    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.') {
            continue;
        }

        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        if path.extension().is_some_and(|ext| ext == "app") {
            push_unique_bundle(&path, seen_bundles, bundles);
        } else if depth > 0 {
            walk_scope_dir(&path, depth - 1, visited_dirs, seen_bundles, bundles);
        }
    }
}

fn push_unique_bundle(
    path: &Path,
    seen_bundles: &mut HashSet<PathBuf>,
    bundles: &mut Vec<PathBuf>,
) {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if seen_bundles.insert(canonical) {
        bundles.push(path.to_path_buf());
    }
}

fn parse_app_metadata(
    app_path: &Path,
    bundle_mtime_ns: u128,
    plist_mtime_ns: u128,
    primary_lang: &str,
    preferred_langs: &[String],
) -> Option<CachedAppMeta> {
    let info_path = app_path.join("Contents/Info.plist");
    let dict = read_plist_dict(&info_path)?;

    let is_background = dict_bool(&dict, ns_string!("LSBackgroundOnly"))
        || dict_bool(&dict, ns_string!("LSUIElement"));

    let bundle_id = dict_string(&dict, ns_string!("CFBundleIdentifier"));
    let version = dict_string(&dict, ns_string!("CFBundleShortVersionString")).unwrap_or_default();

    let plist_display_macos = dict_string(&dict, ns_string!("CFBundleDisplayName-macos"));
    let plist_display = dict_string(&dict, ns_string!("CFBundleDisplayName"));
    let plist_name_macos = dict_string(&dict, ns_string!("CFBundleName-macos"));
    let plist_name = dict_string(&dict, ns_string!("CFBundleName"));
    let file_stem = app_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty());

    let localized_name = if is_background {
        None
    } else {
        read_localized_app_name(app_path, preferred_langs)
    };

    let display_name = localized_name
        .clone()
        .or_else(|| plist_display_macos.clone())
        .or_else(|| plist_display.clone())
        .or_else(|| plist_name_macos.clone())
        .or_else(|| plist_name.clone())
        .or_else(|| file_stem.clone())?;

    let mut keywords = Vec::new();
    for candidate in [
        localized_name,
        file_stem,
        plist_display_macos,
        plist_display,
        plist_name_macos,
        plist_name,
    ]
    .into_iter()
    .flatten()
    {
        push_keyword(&mut keywords, &candidate);
    }

    if let Some(id) = &bundle_id
        && let Some(last) = id.rsplit('.').next()
    {
        push_keyword(&mut keywords, last);
    }

    Some(CachedAppMeta {
        bundle_mtime_ns,
        plist_mtime_ns,
        lang: primary_lang.to_owned(),
        bundle_id,
        version,
        display_name,
        keywords,
        is_background,
    })
}

fn read_localized_app_name(app_path: &Path, preferred_langs: &[String]) -> Option<String> {
    let resources = app_path.join("Contents/Resources");

    // 1. Modern macOS apps often store localizations in InfoPlist.loctable (binary plist).
    let loctable_path = resources.join("InfoPlist.loctable");
    if loctable_path.exists()
        && let Some(loctable) = read_plist_dict(&loctable_path)
    {
        for lang in preferred_langs {
            let key = NSString::from_str(lang);
            if let Some(entry) = loctable.objectForKey(&key)
                && let Ok(lang_dict) = entry.downcast::<NSDictionary>()
                && let Some(name) = dict_string(&lang_dict, ns_string!("CFBundleDisplayName"))
                    .or_else(|| dict_string(&lang_dict, ns_string!("CFBundleName")))
            {
                return Some(name);
            }
        }
    }

    // 2. Classic .lproj/InfoPlist.strings (Foundation parses both binary and text .strings).
    for lang in preferred_langs {
        let strings_path = resources.join(format!("{lang}.lproj")).join("InfoPlist.strings");
        if strings_path.exists()
            && let Some(strings_dict) = read_plist_dict(&strings_path)
            && let Some(name) = dict_string(&strings_dict, ns_string!("CFBundleDisplayName"))
                .or_else(|| dict_string(&strings_dict, ns_string!("CFBundleName")))
        {
            return Some(name);
        }
    }

    None
}

#[allow(deprecated)]
fn read_plist_dict(path: &Path) -> Option<Retained<NSDictionary>> {
    let ns_path = NSString::from_str(&path.to_string_lossy());
    unsafe { NSDictionary::dictionaryWithContentsOfFile(&ns_path) }
}

fn dict_string(dict: &NSDictionary, key: &NSString) -> Option<String> {
    let val = dict.objectForKey(key)?;
    let ns_str = val.downcast::<NSString>().ok()?;
    let s = ns_str.to_string();
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn dict_bool(dict: &NSDictionary, key: &NSString) -> bool {
    let Some(val) = dict.objectForKey(key) else {
        return false;
    };
    if let Some(num) = val.downcast_ref::<NSNumber>() {
        return num.boolValue();
    }
    if let Some(s) = val.downcast_ref::<NSString>() {
        let text = s.to_string();
        return text == "1" || text.eq_ignore_ascii_case("YES") || text.eq_ignore_ascii_case("true");
    }
    false
}

fn preferred_language_candidates() -> Vec<String> {
    let mut out = Vec::new();
    let langs = NSLocale::preferredLanguages();
    for lang in langs.iter() {
        let raw = lang.to_string();
        push_unique_str(&mut out, &raw);

        // Expand e.g. "zh-Hans-CN" -> "zh-Hans", "zh_CN", "zh_Hans", "zh"
        if raw.starts_with("zh-Hans") || raw.starts_with("zh_CN") {
            for alias in ["zh-Hans", "zh_CN", "zh_Hans", "zh", "Chinese"] {
                push_unique_str(&mut out, alias);
            }
        } else if raw.starts_with("zh-Hant") || raw.starts_with("zh_TW") || raw.starts_with("zh_HK")
        {
            for alias in ["zh-Hant", "zh_TW", "zh_HK", "zh_Hant"] {
                push_unique_str(&mut out, alias);
            }
        } else if let Some((base, _)) = raw.split_once('-') {
            push_unique_str(&mut out, base);
        }
    }
    push_unique_str(&mut out, "en");
    out
}

fn push_unique_str(vec: &mut Vec<String>, s: &str) {
    if !vec.iter().any(|existing| existing == s) {
        vec.push(s.to_owned());
    }
}

fn push_keyword(keywords: &mut Vec<String>, value: &str) {
    let lower = value.trim().to_lowercase();
    if !lower.is_empty() && !keywords.iter().any(|k| k == &lower) {
        keywords.push(lower);
    }
}

fn deduplicate_by_bundle_id(apps: Vec<ResolvedApp>) -> Vec<ResolvedApp> {
    let mut by_id: HashMap<String, ResolvedApp> = HashMap::new();
    let mut without_id = Vec::new();

    for app in apps {
        let Some(bundle_id) = app.meta.bundle_id.clone() else {
            without_id.push(app);
            continue;
        };

        match by_id.get(&bundle_id) {
            Some(existing)
                if compare_versions(&app.meta.version, &existing.meta.version).is_le() => {}
            _ => {
                by_id.insert(bundle_id, app);
            }
        }
    }

    let mut out: Vec<ResolvedApp> = by_id.into_values().collect();
    out.extend(without_id);
    out
}

fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> Vec<u64> {
        s.split('.')
            .map(|part| {
                part.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse::<u64>()
                    .unwrap_or(0)
            })
            .collect()
    };

    let va = parse(a);
    let vb = parse(b);
    let max_len = va.len().max(vb.len());
    for i in 0..max_len {
        let pa = va.get(i).copied().unwrap_or(0);
        let pb = vb.get(i).copied().unwrap_or(0);
        match pa.cmp(&pb) {
            std::cmp::Ordering::Equal => continue,
            non_eq => return non_eq,
        }
    }
    std::cmp::Ordering::Equal
}

fn extract_icon_rgba(app_path: &str) -> Option<(u32, u32, Vec<u8>)> {
    let size = ICON_PIXEL_SIZE;
    let ns_path = NSString::from_str(app_path);
    let workspace = NSWorkspace::sharedWorkspace();
    let icon = workspace.iconForFile(&ns_path);

    let mut proposed_rect = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(size as f64, size as f64),
    );
    let cg_image =
        unsafe { icon.CGImageForProposedRect_context_hints(&mut proposed_rect, None, None)? };

    let color_space = CGColorSpace::new_device_rgb()?;
    let mut pixels = vec![0u8; size * size * 4];
    let bitmap_info =
        CGImageAlphaInfo::PremultipliedLast.0 | CGImageByteOrderInfo::Order32Big.0;

    let ctx = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            size,
            size,
            8,
            size * 4,
            Some(&color_space),
            bitmap_info,
        )?
    };

    let draw_rect = CGRect::new(
        CGPoint::new(0.0, 0.0),
        CGSize::new(size as f64, size as f64),
    );
    CGContext::draw_image(Some(&ctx), draw_rect, Some(&cg_image));

    // Convert premultiplied RGBA from CGBitmapContext to straight RGBA for ImageSrc::rgba.
    for px in pixels.chunks_exact_mut(4) {
        let a = px[3];
        if a > 0 && a < 255 {
            let alpha = a as u16;
            px[0] = ((px[0] as u16 * 255) / alpha).min(255) as u8;
            px[1] = ((px[1] as u16 * 255) / alpha).min(255) as u8;
            px[2] = ((px[2] as u16 * 255) / alpha).min(255) as u8;
        }
    }

    Some((size as u32, size as u32, pixels))
}

fn compute_icon_stamp(app_path: &Path) -> u64 {
    let mut hasher = DefaultHasher::new();
    hash_file_stamp(app_path, &mut hasher);
    hash_file_stamp(&app_path.join("Icon\r"), &mut hasher);
    hasher.finish()
}

fn hash_file_stamp(path: &Path, hasher: &mut DefaultHasher) {
    if let Ok(meta) = fs::metadata(path) {
        if let Ok(modified) = meta.modified()
            && let Ok(dur) = modified.duration_since(UNIX_EPOCH)
        {
            dur.as_nanos().hash(hasher);
        }
        meta.len().hash(hasher);
    }
}

fn hash_str(s: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    s.hash(&mut hasher);
    hasher.finish()
}

fn path_mtime_ns(path: &Path) -> u128 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

fn cache_root_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Caches/yuan"))
}

fn load_meta_cache() -> HashMap<String, CachedAppMeta> {
    let Some(path) = cache_root_dir().map(|d| d.join(META_CACHE_FILE)) else {
        return HashMap::new();
    };
    let Ok(bytes) = fs::read(path) else {
        return HashMap::new();
    };
    bincode::deserialize(&bytes).unwrap_or_default()
}

fn save_meta_cache(cache: &HashMap<String, CachedAppMeta>) {
    let Some(dir) = cache_root_dir() else {
        return;
    };
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let Ok(bytes) = bincode::serialize(cache) else {
        return;
    };
    let tmp = dir.join(format!("{META_CACHE_FILE}.tmp"));
    let dst = dir.join(META_CACHE_FILE);
    if fs::write(&tmp, bytes).is_ok() {
        let _ = fs::rename(tmp, dst);
    }
}

fn read_cached_rgba(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    let mut file = File::open(path).ok()?;
    let mut header = [0u8; 8];
    file.read_exact(&mut header).ok()?;
    let w = u32::from_le_bytes(header[0..4].try_into().ok()?);
    let h = u32::from_le_bytes(header[4..8].try_into().ok()?);
    let expected = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    let mut pixels = vec![0u8; expected];
    file.read_exact(&mut pixels).ok()?;
    Some((w, h, pixels))
}

fn write_cached_rgba(path: &Path, w: u32, h: u32, pixels: &[u8]) {
    if let Ok(mut file) = File::create(path) {
        let _ = file.write_all(&w.to_le_bytes());
        let _ = file.write_all(&h.to_le_bytes());
        let _ = file.write_all(pixels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semantic_versions_numerically() {
        assert_eq!(compare_versions("26.6", "9.4"), std::cmp::Ordering::Greater);
        assert_eq!(compare_versions("1.2.10", "1.2.9"), std::cmp::Ordering::Greater);
        assert_eq!(compare_versions("1.0", "1.0.0"), std::cmp::Ordering::Equal);
    }

    #[test]
    fn scans_macos_apps_and_loads_sample_icon() {
        let apps = scan_apps();
        assert!(!apps.is_empty(), "expected macOS applications to be discovered");

        let sample_targets: Vec<String> = apps.iter().take(5).map(|a| a.launch_target.clone()).collect();
        let icons = load_icons(sample_targets);
        assert!(!icons.is_empty(), "expected sample macOS icons to load as RGBA");
    }
}
