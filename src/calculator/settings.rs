//! Calculator 扩展设置与持久化。

use std::sync::atomic::{AtomicBool, Ordering};

use nsh_core::prelude::*;
use nsh_core::storage::Storage;

use crate::ui::{section_title, setting_row, setting_switch, settings_card};

const STORAGE_KEY_ENABLED: &str = "ext_calculator_enabled";
const STORAGE_KEY_THOUSANDS: &str = "ext_calculator_thousands";

/// 供 Launcher 实时求值零开销读取的原子偏好。
static LIVE_ENABLED: AtomicBool = AtomicBool::new(true);
static LIVE_THOUSANDS: AtomicBool = AtomicBool::new(false);

/// 传给求值器的实时偏好快照。
#[derive(Debug, Clone, Copy)]
pub struct CalcOptions {
    pub enabled: bool,
    pub thousands: bool,
}

impl Default for CalcOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            thousands: false,
        }
    }
}

/// 读取当前内存中的实时计算器偏好（纳秒级无锁）。
pub fn live_options() -> CalcOptions {
    CalcOptions {
        enabled: LIVE_ENABLED.load(Ordering::Relaxed),
        thousands: LIVE_THOUSANDS.load(Ordering::Relaxed),
    }
}

/// Calculator 设置页响应式状态。
#[derive(Clone, Copy)]
pub struct CalculatorSettings {
    pub enabled: Signal<bool>,
    pub thousands: Signal<bool>,
}

impl CalculatorSettings {
    /// 从本地存储加载偏好并同步到内存原子状态。
    pub fn load() -> Self {
        let enabled = Storage::get_item(STORAGE_KEY_ENABLED).as_deref() != Some("0");
        let thousands = Storage::get_item(STORAGE_KEY_THOUSANDS).as_deref() == Some("1");

        LIVE_ENABLED.store(enabled, Ordering::Relaxed);
        LIVE_THOUSANDS.store(thousands, Ordering::Relaxed);

        Self {
            enabled: signal(enabled),
            thousands: signal(thousands),
        }
    }

    fn set_enabled(self, next: bool) {
        self.enabled.set(next);
        LIVE_ENABLED.store(next, Ordering::Relaxed);
        let _ = Storage::set_item(STORAGE_KEY_ENABLED, if next { "1" } else { "0" });
    }

    fn set_thousands(self, next: bool) {
        self.thousands.set(next);
        LIVE_THOUSANDS.store(next, Ordering::Relaxed);
        let _ = Storage::set_item(STORAGE_KEY_THOUSANDS, if next { "1" } else { "0" });
    }
}

/// 渲染 Calculator 扩展的设置页面。
pub fn render_calculator_settings(settings: CalculatorSettings) -> AnyElement {
    view()
        .w_full()
        .flex_col()
        .gap_2()
        .child(section_title("偏好设置"))
        .child(settings_card([
            setting_row(
                "免前缀实时计算",
                Some("直接在搜索框输入算术表达式或单位换算即可出结果"),
                setting_switch(
                    move || settings.enabled.get(),
                    || false,
                    "免前缀实时计算",
                    move |next| settings.set_enabled(next),
                ),
                true,
            )
            .into_element(),
            setting_row(
                "千分位分隔符",
                Some("在卡片展示时为大数添加逗号分隔（如 1,000,000）"),
                setting_switch(
                    move || settings.thousands.get(),
                    || false,
                    "千分位分隔符",
                    move |next| settings.set_thousands(next),
                ),
                false,
            )
            .into_element(),
        ]))
        .into_element()
}
