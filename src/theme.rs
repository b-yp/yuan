//! 外观主题（跟随系统 / 浅色 / 深色）的持久化与应用逻辑。

use nsh_core::element::set_color_scheme;
use nsh_core::platform::Appearance;
use nsh_core::prelude::*;
use nsh_core::storage::Storage;

const STORAGE_KEY_APPEARANCE: &str = "appearance";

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
}
