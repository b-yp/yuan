//! 货币汇率模块：使用 `open.er-api.com` 免费接口（160+ 货币，无需 Key）。
//!
//! 性能与可用性设计：
//! - 内存缓存（`RwLock<Option<RateTable>>`）+ `Storage` 持久化，重启秒开、离线可用；
//! - 后台线程异步预热与过期刷新（6 小时 TTL），`AtomicBool` 防重复请求；
//! - 按键求值路径零网络 IO，且使用 `try_read()` 非阻塞读取，绝不阻塞 UI 线程；
//! - 零新增 Cargo 依赖（复用已有 `ureq = "3"`，手写极轻 JSON `rates` 提取器）。

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fend_core::{ExchangeRateFnV2, ExchangeRateFnV2Options};
use nsh_core::prelude::{Signal, cleanup, signal};
use nsh_core::storage::Storage;

const API_URL: &str = "https://open.er-api.com/v6/latest/USD";
const STORAGE_KEY_RATES: &str = "ext_calculator_rates_v1";
/// 缓存有效期：6 小时。
const CACHE_TTL_SECS: u64 = 6 * 3600;
/// 请求超时：5 秒。
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

struct RateTable {
    /// 相对 USD 的汇率表（大写 ISO 4217 代码 -> 汇率）。
    rates: HashMap<String, f64>,
    /// 上次拉取成功时的 Unix 秒时间戳。
    fetched_at: u64,
    /// 用于 UI 展示的简短更新日期（如 `2026-12-31` 或 API 返回的字符串）。
    updated_label: String,
}

static RATE_CACHE: LazyLock<RwLock<Option<RateTable>>> = LazyLock::new(|| RwLock::new(None));
static FETCHING: AtomicBool = AtomicBool::new(false);
static LOADED_FROM_STORAGE: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// 主线程响应式版本号：后台拉取汇率完成后自增，自动触发 Launcher 重新求值。
    static RATES_VERSION: Cell<Option<Signal<u64>>> = const { Cell::new(None) };
}

fn ensure_rates_signal() -> Signal<u64> {
    RATES_VERSION.with(|cell| {
        if let Some(sig) = cell.get() {
            return sig;
        }
        let sig = signal(0u64);
        cell.set(Some(sig));
        cleanup(move || {
            RATES_VERSION.with(|c| {
                if c.get() == Some(sig) {
                    c.set(None);
                }
            });
        });
        sig
    })
}

/// 在应用级 Owner 上初始化汇率更新版本号信号。
pub fn init_rates_signal() {
    let _ = ensure_rates_signal();
}

/// 在主线程注册用于订阅汇率更新的响应式信号。
pub fn track_rates_version() -> u64 {
    ensure_rates_signal().get()
}

fn notify_rates_updated() {
    RATES_VERSION.with(|cell| {
        if let Some(sig) = cell.get() {
            sig.update(|v| *v = v.wrapping_add(1));
        }
    });
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// 供 `fend-core` 使用的零 IO、非阻塞汇率处理器。
pub struct CachedExchangeRates;

impl ExchangeRateFnV2 for CachedExchangeRates {
    fn relative_to_base_currency(
        &self,
        currency: &str,
        _options: &ExchangeRateFnV2Options,
    ) -> Result<f64, Box<dyn std::error::Error + Send + Sync + 'static>> {
        let code = currency.trim().to_ascii_uppercase();
        if code == "USD" {
            return Ok(1.0);
        }
        let guard = RATE_CACHE
            .try_read()
            .map_err(|_| "汇率缓存繁忙".to_owned())?;
        let table = guard
            .as_ref()
            .ok_or_else(|| "汇率数据尚未就绪".to_owned())?;
        let rate = table
            .rates
            .get(&code)
            .copied()
            .ok_or_else(|| format!("暂不支持该货币：{code}"))?;
        if rate <= 0.0 || !rate.is_finite() {
            return Err(format!("无效汇率：{code}").into());
        }
        // fend-core 要求返回「1 base (USD) = 多少该货币」，与 open.er-api.com 一致
        Ok(rate)
    }
}

/// 应用启动或扩展初始化时调用：先从本地加载缓存，若缺失或过期则在后台线程异步拉取。
pub fn warmup_in_background() {
    ensure_loaded_from_storage();

    let needs_refresh = RATE_CACHE
        .try_read()
        .ok()
        .map_or(true, |guard| match guard.as_ref() {
            Some(table) => now_secs().saturating_sub(table.fetched_at) >= CACHE_TTL_SECS,
            None => true,
        });

    if !needs_refresh {
        return;
    }

    if FETCHING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::Relaxed)
        .is_err()
    {
        return;
    }

    use nsh_core::prelude::*;

    spawn(async move {
        if let Ok(result) = blocking(fetch_rates_from_api).await {
            match result {
                Ok(table) => {
                    save_to_storage(&table);
                    if let Ok(mut guard) = RATE_CACHE.write() {
                        *guard = Some(table);
                    }
                    notify_rates_updated();
                }
                Err(err) => {
                    eprintln!("calculator currency fetch failed: {err}");
                }
            }
        }
        FETCHING.store(false, Ordering::SeqCst);
    });
}

/// 判断给定大写货币代码是否受当前缓存或常用列表支持。
pub fn is_known_currency(code: &str) -> bool {
    let upper = code.to_ascii_uppercase();
    if upper == "RMB" || POPULAR_CURRENCIES.contains(&upper.as_str()) {
        return true;
    }
    if let Ok(guard) = RATE_CACHE.try_read() {
        if let Some(table) = guard.as_ref() {
            return table.rates.contains_key(&upper);
        }
    }
    false
}

/// 常用主流货币（下拉列表置顶展示）。
pub const POPULAR_CURRENCIES: &[&str] = &[
    "CNY", "USD", "EUR", "GBP", "JPY", "HKD", "TWD", "KRW", "SGD", "AUD", "CAD", "CHF", "NZD",
    "INR", "RUB", "BRL", "MXN", "THB", "MYR", "IDR", "PHP", "VND", "TRY", "AED", "SAR",
];

/// 返回全部可用货币代码列表：常用主流货币置顶，其余按字母序追加。
pub fn available_currencies() -> Vec<String> {
    let mut out: Vec<String> = POPULAR_CURRENCIES
        .iter()
        .map(|s| (*s).to_owned())
        .collect();

    if let Ok(guard) = RATE_CACHE.try_read() {
        if let Some(table) = guard.as_ref() {
            let mut rest: Vec<String> = table
                .rates
                .keys()
                .filter(|code| !POPULAR_CURRENCIES.contains(&code.as_str()))
                .cloned()
                .collect();
            rest.sort_unstable();
            out.extend(rest);
        }
    }
    out
}

fn ensure_loaded_from_storage() {
    if LOADED_FROM_STORAGE.swap(true, Ordering::SeqCst) {
        return;
    }
    if let Some(raw) = Storage::get_item(STORAGE_KEY_RATES) {
        if let Some(table) = parse_storage_format(&raw) {
            if let Ok(mut guard) = RATE_CACHE.write() {
                if guard.is_none() {
                    *guard = Some(table);
                }
            }
        }
    }
}

fn save_to_storage(table: &RateTable) {
    let mut out = String::with_capacity(table.rates.len() * 14 + 64);
    out.push_str(&table.fetched_at.to_string());
    out.push('\n');
    out.push_str(&table.updated_label);
    out.push('\n');
    for (code, rate) in &table.rates {
        out.push_str(code);
        out.push('=');
        out.push_str(&rate.to_string());
        out.push('\n');
    }
    let _ = Storage::set_item(STORAGE_KEY_RATES, out);
}

fn parse_storage_format(raw: &str) -> Option<RateTable> {
    let mut lines = raw.lines();
    let fetched_at = lines.next()?.trim().parse::<u64>().ok()?;
    let updated_label = lines.next()?.trim().to_owned();
    let mut rates = HashMap::new();
    for line in lines {
        let Some((code, val_str)) = line.split_once('=') else {
            continue;
        };
        let code = code.trim().to_ascii_uppercase();
        if code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase()) {
            if let Ok(val) = val_str.trim().parse::<f64>() {
                if val > 0.0 && val.is_finite() {
                    rates.insert(code, val);
                }
            }
        }
    }
    if rates.is_empty() {
        return None;
    }
    Some(RateTable {
        rates,
        fetched_at,
        updated_label,
    })
}

fn fetch_rates_from_api() -> Result<RateTable, String> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(REQUEST_TIMEOUT))
        .build()
        .new_agent();

    let mut resp = agent
        .get(API_URL)
        .call()
        .map_err(|e| format!("请求汇率接口失败: {e}"))?;

    let body = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("读取汇率响应失败: {e}"))?;

    parse_er_api_json(&body)
}

/// 零依赖解析 `open.er-api.com/v6/latest/USD` 响应中的 `rates` 对象。
fn parse_er_api_json(json: &str) -> Result<RateTable, String> {
    if !json.contains("\"success\"") {
        return Err("汇率接口返回非成功状态".to_owned());
    }

    let updated_label = extract_json_string(json, "time_last_update_utc")
        .unwrap_or_else(|| "刚刚".to_owned());

    let rates_key_pos = json
        .find("\"rates\"")
        .ok_or_else(|| "汇率响应缺少 rates 字段".to_owned())?;
    let brace_start = json[rates_key_pos..]
        .find('{')
        .map(|i| rates_key_pos + i + 1)
        .ok_or_else(|| "汇率 rates 格式无效".to_owned())?;
    let brace_end = json[brace_start..]
        .find('}')
        .map(|i| brace_start + i)
        .ok_or_else(|| "汇率 rates 未闭合".to_owned())?;

    let mut rates = HashMap::new();
    for entry in json[brace_start..brace_end].split(',') {
        let Some((k, v)) = entry.split_once(':') else {
            continue;
        };
        let code = k.trim().trim_matches('"').to_ascii_uppercase();
        if code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase()) {
            if let Ok(val) = v.trim().parse::<f64>() {
                if val > 0.0 && val.is_finite() {
                    rates.insert(code, val);
                }
            }
        }
    }

    if rates.len() < 10 {
        return Err("汇率数据条目异常过少".to_owned());
    }

    Ok(RateTable {
        rates,
        fetched_at: now_secs(),
        updated_label,
    })
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let pos = json.find(&needle)?;
    let rest = &json[pos + needle.len()..];
    let colon = rest.find(':')?;
    let after_colon = rest[colon + 1..].trim_start();
    let content = after_colon.strip_prefix('"')?;
    let end = content.find('"')?;
    Some(content[..end].to_owned())
}

#[cfg(test)]
mod tests {
    use super::{CachedExchangeRates, RATE_CACHE, RateTable, parse_er_api_json, parse_storage_format};
    use fend_core::Context;
    use std::collections::HashMap;

    #[test]
    fn converts_currency_via_fend_core() {
        let mut rates = HashMap::new();
        rates.insert("USD".to_owned(), 1.0);
        rates.insert("CNY".to_owned(), 6.675404);
        rates.insert("EUR".to_owned(), 0.943107);
        {
            let mut guard = RATE_CACHE.write().unwrap();
            *guard = Some(RateTable {
                rates,
                fetched_at: 0,
                updated_label: "test".to_owned(),
            });
        }
        let mut ctx = Context::new();
        ctx.set_exchange_rate_handler_v2(CachedExchangeRates);
        let res = fend_core::evaluate("100 USD to CNY", &mut ctx);
        assert!(res.is_ok(), "fend failed: {res:?}");
        let main = res.unwrap().get_main_result().to_owned();
        assert!(main.contains("667.54"), "unexpected result: {main}");
        assert!(main.contains("CNY"));
    }

    #[test]
    fn parses_open_er_api_payload_and_storage() {
        let sample = r#"{
            "result":"success",
            "time_last_update_utc":"Wed, 31 Dec 2026 00:02:31 +0000",
            "base_code":"USD",
            "rates":{"USD":1,"CNY":7.25,"EUR":0.92,"GBP":0.79,"JPY":155.4,"HKD":7.78,"TWD":32.5,"KRW":1450,"SGD":1.35,"AUD":1.58,"CAD":1.43}
        }"#;
        let table = parse_er_api_json(sample).unwrap();
        assert_eq!(table.rates.get("CNY"), Some(&7.25));
        assert_eq!(table.rates.get("TWD"), Some(&32.5));
        assert!(table.updated_label.contains("2026"));

        let serialized = format!(
            "{}\n{}\nUSD=1\nCNY=7.25\n",
            table.fetched_at, table.updated_label
        );
        let loaded = parse_storage_format(&serialized).unwrap();
        assert_eq!(loaded.rates.get("CNY"), Some(&7.25));
    }

    #[test]
    #[ignore = "requires network"]
    fn fetches_live_rates_from_open_er_api() {
        let table = super::fetch_rates_from_api().expect("live fetch failed");
        println!("fetched {} rates, updated={}", table.rates.len(), table.updated_label);
        println!("CNY={:?}", table.rates.get("CNY"));
        assert!(table.rates.contains_key("CNY"));
    }
}
