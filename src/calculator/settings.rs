//! Calculator 扩展设置与持久化。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, OnceLock, RwLock};

use nsh_base::{SelectEntry, SelectItem, select, theme};
use nsh_core::prelude::*;
use nsh_core::storage::Storage;

use super::currency;
use crate::ui::{
    chevron_down_icon, section_title, setting_row, setting_switch, settings_card,
};

const STORAGE_KEY_ENABLED: &str = "ext_calculator_enabled";
const STORAGE_KEY_THOUSANDS: &str = "ext_calculator_thousands";
const STORAGE_KEY_DEFAULT_CURRENCY: &str = "ext_calculator_default_currency";

/// 供 Launcher 实时求值零开销读取的原子偏好。
static LIVE_ENABLED: AtomicBool = AtomicBool::new(true);
static LIVE_THOUSANDS: AtomicBool = AtomicBool::new(false);
/// `None` 表示跟随系统 Locale；`Some(code)` 为 3 位大写 ISO 4217 货币代码。
static LIVE_DEFAULT_CURRENCY: LazyLock<RwLock<Option<String>>> =
    LazyLock::new(|| RwLock::new(None));

/// 默认本地货币选项（用于单个外币金额快捷换算，如 `100 usd`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefaultCurrency {
    System,
    Custom(String),
}

impl Default for DefaultCurrency {
    fn default() -> Self {
        Self::System
    }
}

impl DefaultCurrency {
    fn storage_value(&self) -> String {
        match self {
            Self::System => "system".to_owned(),
            Self::Custom(code) => code.clone(),
        }
    }

    fn from_storage(raw: Option<&str>) -> Self {
        let Some(trimmed) = raw.map(str::trim) else {
            return Self::System;
        };
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("system") {
            return Self::System;
        }
        let upper = trimmed.to_ascii_uppercase();
        if upper.len() == 3 && upper.bytes().all(|b| b.is_ascii_uppercase()) {
            Self::Custom(upper)
        } else {
            Self::System
        }
    }

    /// 解析为实际使用的 ISO 4217 货币代码。
    pub fn resolve(&self) -> &str {
        match self {
            Self::System => system_currency(),
            Self::Custom(code) => code.as_str(),
        }
    }

    /// 展示文本（同时包含符号与简称；无专属符号时显示简称）。
    fn label(&self) -> String {
        match self {
            Self::System => {
                let code = system_currency();
                format!("系统（{}）", format_currency_option(code))
            }
            Self::Custom(code) => format_currency_option(code),
        }
    }
}

fn format_currency_option(code: &str) -> String {
    let sym = currency_symbol(code);
    if sym.is_empty() {
        code.to_owned()
    } else {
        format!("{sym} {code}")
    }
}

fn currency_symbol(code: &str) -> &'static str {
    match code {
        "CNY" | "JPY" => "¥",
        "USD" => "$",
        "EUR" => "€",
        "GBP" => "£",
        "KRW" => "₩",
        "HKD" => "HK$",
        "TWD" => "NT$",
        "SGD" => "S$",
        "AUD" => "A$",
        "CAD" => "C$",
        "NZD" => "NZ$",
        "CHF" => "Fr",
        "INR" => "₹",
        "RUB" => "₽",
        "BRL" => "R$",
        "MXN" => "Mex$",
        "THB" => "฿",
        "MYR" => "RM",
        "IDR" => "Rp",
        "PHP" => "₱",
        "VND" => "₫",
        "TRY" => "₺",
        "PLN" => "zł",
        "SEK" | "NOK" | "DKK" => "kr",
        "ILS" => "₪",
        "ZAR" => "R",
        "AED" => "د.إ",
        "SAR" => "﷼",
        _ => "",
    }
}

/// 根据系统 Locale 自动推断默认货币（进程内只探测一次）。
pub fn system_currency() -> &'static str {
    static DETECTED: OnceLock<&'static str> = OnceLock::new();
    DETECTED.get_or_init(|| {
        let locale = detect_system_locale().unwrap_or_default();
        locale_to_currency(&locale)
    })
}

fn detect_system_locale() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Globalization::GetUserDefaultLocaleName;
        let mut buf = [0u16; 85];
        let len = unsafe { GetUserDefaultLocaleName(&mut buf) };
        if len > 1 {
            return Some(String::from_utf16_lossy(&buf[..(len - 1) as usize]));
        }
    }

    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}

fn locale_to_currency(locale: &str) -> &'static str {
    let norm = locale
        .split('.')
        .next()
        .unwrap_or(locale)
        .replace('_', "-")
        .to_ascii_lowercase();

    if norm.starts_with("zh-hk") || norm.starts_with("zh-mo") {
        "HKD"
    } else if norm.starts_with("zh-tw") {
        "TWD"
    } else if norm.starts_with("zh") {
        "CNY"
    } else if norm.starts_with("ja") {
        "JPY"
    } else if norm.starts_with("ko") {
        "KRW"
    } else if norm.starts_with("en-gb") {
        "GBP"
    } else if norm.starts_with("en-au") {
        "AUD"
    } else if norm.starts_with("en-ca") {
        "CAD"
    } else if norm.starts_with("de")
        || norm.starts_with("fr")
        || norm.starts_with("es")
        || norm.starts_with("it")
        || norm.starts_with("nl")
        || norm.starts_with("fi")
        || norm.starts_with("pt-pt")
    {
        "EUR"
    } else {
        "USD"
    }
}

/// 传给求值器的实时偏好快照。
#[derive(Debug, Clone)]
pub struct CalcOptions {
    pub enabled: bool,
    pub thousands: bool,
    pub default_currency: DefaultCurrency,
}

impl Default for CalcOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            thousands: false,
            default_currency: DefaultCurrency::System,
        }
    }
}

/// 读取当前内存中的实时计算器偏好（非阻塞读）。
pub fn live_options() -> CalcOptions {
    let default_currency = LIVE_DEFAULT_CURRENCY
        .try_read()
        .ok()
        .and_then(|g| g.clone())
        .map_or(DefaultCurrency::System, DefaultCurrency::Custom);

    CalcOptions {
        enabled: LIVE_ENABLED.load(Ordering::Relaxed),
        thousands: LIVE_THOUSANDS.load(Ordering::Relaxed),
        default_currency,
    }
}

/// Calculator 设置页响应式状态。
#[derive(Clone, Copy)]
pub struct CalculatorSettings {
    pub enabled: Signal<bool>,
    pub thousands: Signal<bool>,
    pub default_currency: Signal<DefaultCurrency>,
}

impl CalculatorSettings {
    /// 从本地存储加载偏好并同步到内存状态。
    pub fn load() -> Self {
        let enabled = Storage::get_item(STORAGE_KEY_ENABLED).as_deref() != Some("0");
        let thousands = Storage::get_item(STORAGE_KEY_THOUSANDS).as_deref() == Some("1");
        let default_currency = DefaultCurrency::from_storage(
            Storage::get_item(STORAGE_KEY_DEFAULT_CURRENCY).as_deref(),
        );

        LIVE_ENABLED.store(enabled, Ordering::Relaxed);
        LIVE_THOUSANDS.store(thousands, Ordering::Relaxed);
        if let Ok(mut guard) = LIVE_DEFAULT_CURRENCY.write() {
            *guard = match &default_currency {
                DefaultCurrency::System => None,
                DefaultCurrency::Custom(code) => Some(code.clone()),
            };
        }

        Self {
            enabled: signal(enabled),
            thousands: signal(thousands),
            default_currency: signal(default_currency),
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

    fn set_default_currency(self, next: DefaultCurrency) {
        let stored = next.storage_value();
        if let Ok(mut guard) = LIVE_DEFAULT_CURRENCY.write() {
            *guard = match &next {
                DefaultCurrency::System => None,
                DefaultCurrency::Custom(code) => Some(code.clone()),
            };
        }
        self.default_currency.set(next);
        let _ = Storage::set_item(STORAGE_KEY_DEFAULT_CURRENCY, stored);
    }
}

/// 渲染 Calculator 扩展的设置页面。
pub fn render_calculator_settings(settings: CalculatorSettings) -> AnyElement {
    let mut items = Vec::with_capacity(170);
    items.push(SelectItem::new("system", DefaultCurrency::System.label()));
    for code in currency::available_currencies() {
        let label = format_currency_option(&code);
        items.push(SelectItem::new(code, label));
    }

    let currency_select = select()
        .items(items)
        .searchable(true)
        .search_placeholder("搜索货币简称或符号...")
        .value(move || {
            Some(SharedString::from(
                settings.default_currency.with(DefaultCurrency::storage_value),
            ))
        })
        .on_change(move |next: &Option<SharedString>| {
            if let Some(code) = next {
                settings.set_default_currency(DefaultCurrency::from_storage(Some(code.as_ref())));
            }
        })
        .accessibility_label("默认货币")
        .offset(px(4.0))
        .popup_style(|s| {
            s.p_1()
                .rounded_lg()
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().popover)
                .shadow_md()
        })
        .search_style(|s| {
            s.h(px(30.0))
                .px_2()
                .mb_1()
                .rounded_md()
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().background)
                .text_xs()
                .text_color(move || theme().foreground)
        })
        .list_style(|s| s.max_h(px(220.0)))
        .item_class("rounded-md focus:bg-accent selected:font-medium disabled:opacity-50")
        .render_item(|item: &SelectEntry| {
            view().px_2().py_1p5().child(
                text(item.title.clone())
                    .text_xs()
                    .text_color(move || theme().popover_foreground),
            )
        })
        .trigger(
            view()
                .h(px(32.0))
                .w(px(156.0))
                .px_3()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .rounded_md()
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().background)
                .child(
                    text(move || {
                        SharedString::from(settings.default_currency.with(DefaultCurrency::label))
                    })
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || theme().foreground)
                    .number_of_lines(1),
                )
                .child(chevron_down_icon(14.0)),
        );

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
                true,
            )
            .into_element(),
            setting_row(
                "默认货币",
                Some("仅输入单个外币金额（如 100 usd）时默认换算的目标货币"),
                currency_select,
                false,
            )
            .into_element(),
        ]))
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::locale_to_currency;

    #[test]
    fn maps_locale_to_expected_currency() {
        assert_eq!(locale_to_currency("zh-CN"), "CNY");
        assert_eq!(locale_to_currency("zh_CN.UTF-8"), "CNY");
        assert_eq!(locale_to_currency("zh-HK"), "HKD");
        assert_eq!(locale_to_currency("zh-TW"), "TWD");
        assert_eq!(locale_to_currency("ja-JP"), "JPY");
        assert_eq!(locale_to_currency("en-GB"), "GBP");
        assert_eq!(locale_to_currency("de-DE"), "EUR");
        assert_eq!(locale_to_currency("en-US"), "USD");
    }

    #[test]
    fn renders_currency_select_trigger() {
        use nsh_core::prelude::*;
        use nsh_engine::{EngineConfig, Points, Root, Size};
        use nsh_testing::Headless;

        #[component]
        fn Harness() -> impl IntoElement {
            let s = super::CalculatorSettings::load();
            view()
                .w(px(460.0))
                .child(super::render_calculator_settings(s))
        }

        let mut app = Headless::start(EngineConfig {
            viewport: Size::new(Points(600.0), Points(400.0)),
            ..EngineConfig::new(Root::of::<Harness>())
        })
        .unwrap();
        let expected = super::DefaultCurrency::System.label();
        app.wait_for(&expected)
            .expect("select trigger text not rendered");
    }
}
