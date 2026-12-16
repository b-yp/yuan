//! 外观主题（跟随系统 / 浅色 / 深色）的持久化与应用逻辑。

use nsh_core::element::set_color_scheme;
use nsh_core::platform::Appearance;
use nsh_core::prelude::*;
use nsh_core::storage::Storage;

const STORAGE_KEY_APPEARANCE: &str = "appearance";
const STORAGE_KEY_WINDOW_OPACITY: &str = "window_opacity";

/// 主窗口默认透明度。
pub const DEFAULT_WINDOW_OPACITY: f32 = 0.85;
/// 主窗口允许设置的最低透明度（30%）。
pub const MIN_WINDOW_OPACITY: f32 = 0.30;
/// 主窗口允许设置的最高透明度（100%）。
pub const MAX_WINDOW_OPACITY: f32 = 1.00;

/// 从本地存储读取外观主题配置，默认跟随系统。
pub fn load_appearance() -> Appearance {
    match Storage::get_item(STORAGE_KEY_APPEARANCE).as_deref() {
        Some("light") => Appearance::Light,
        Some("dark") => Appearance::Dark,
        _ => Appearance::System,
    }
}

/// 将指定外观主题应用到当前应用。
pub fn apply_appearance(appearance: Appearance) {
    set_color_scheme(appearance);
}

/// 更新外观主题状态、立即生效并持久化到本地存储。
pub fn update_appearance(appearance: Signal<Appearance>, next: Appearance) {
    appearance.set(next);
    apply_appearance(next);
    let raw = match next {
        Appearance::System => "system",
        Appearance::Light => "light",
        Appearance::Dark => "dark",
    };
    let _ = Storage::set_item(STORAGE_KEY_APPEARANCE, raw);
}

/// 将透明度限制在 `[MIN_WINDOW_OPACITY, MAX_WINDOW_OPACITY]` 安全区间内。
pub fn clamp_window_opacity(opacity: f32) -> f32 {
    if opacity.is_finite() {
        opacity.clamp(MIN_WINDOW_OPACITY, MAX_WINDOW_OPACITY)
    } else {
        DEFAULT_WINDOW_OPACITY
    }
}

/// 从本地存储读取主窗口透明度，默认 `0.85`。
pub fn load_window_opacity() -> f32 {
    Storage::get_item(STORAGE_KEY_WINDOW_OPACITY)
        .and_then(|raw| raw.parse::<f32>().ok())
        .map(clamp_window_opacity)
        .unwrap_or(DEFAULT_WINDOW_OPACITY)
}

/// 将主窗口透明度写入本地存储。
pub fn save_window_opacity(opacity: f32) {
    let clamped = clamp_window_opacity(opacity);
    let _ = Storage::set_item(STORAGE_KEY_WINDOW_OPACITY, format!("{clamped:.2}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_saved_appearance_values() {
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();

        Storage::remove_item(STORAGE_KEY_APPEARANCE);
        assert_eq!(load_appearance(), Appearance::System);

        Storage::set_item(STORAGE_KEY_APPEARANCE, "light").unwrap();
        assert_eq!(load_appearance(), Appearance::Light);

        Storage::set_item(STORAGE_KEY_APPEARANCE, "dark").unwrap();
        assert_eq!(load_appearance(), Appearance::Dark);

        Storage::set_item(STORAGE_KEY_APPEARANCE, "unknown").unwrap();
        assert_eq!(load_appearance(), Appearance::System);
    }

    #[test]
    fn clamps_and_persists_window_opacity() {
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();

        Storage::remove_item(STORAGE_KEY_WINDOW_OPACITY);
        assert!((load_window_opacity() - DEFAULT_WINDOW_OPACITY).abs() < f32::EPSILON);

        save_window_opacity(0.10);
        assert!((load_window_opacity() - MIN_WINDOW_OPACITY).abs() < f32::EPSILON);

        save_window_opacity(1.50);
        assert!((load_window_opacity() - MAX_WINDOW_OPACITY).abs() < f32::EPSILON);

        save_window_opacity(0.72);
        assert!((load_window_opacity() - 0.72).abs() < 0.001);
    }
}
