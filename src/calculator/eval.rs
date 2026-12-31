//! 基于 `fend-core` 的实时计算器求值引擎：
//! 支持任意精度算术、严格量纲单位换算、进制/分数转换与安全中断。

use std::time::{Duration, Instant};

use fend_core::{Context, Interrupt};

use super::format::format_display;
use super::settings::{CalcOptions, live_options};

const MAX_INPUT_LEN: usize = 256;
const EVAL_TIMEOUT: Duration = Duration::from_millis(20);

/// 计算结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalcResult {
    /// 用于展示的规范化输入表达式。
    pub expr: String,
    /// `fend-core` 返回的原始格式化结果（用于复制）。
    pub formatted: String,
    /// 用于卡片右侧主展示的文本（按偏好包含千分位）。
    pub display_value: String,
}

impl CalcResult {
    /// 用于复制到剪贴板的文本（移除 `approx. ` 前缀，保持纯净）。
    pub fn copy_text(&self) -> String {
        self.formatted
            .strip_prefix("approx. ")
            .unwrap_or(&self.formatted)
            .to_owned()
    }

    /// 用于卡片右侧主展示的文本。
    pub fn display_text(&self) -> String {
        self.display_value.clone()
    }
}

/// 超时中断器，防止 `9^9^9` 等超大幂运算阻塞 UI 线程。
struct DeadlineInterrupt {
    deadline: Instant,
}

impl DeadlineInterrupt {
    fn new(timeout: Duration) -> Self {
        Self {
            deadline: Instant::now() + timeout,
        }
    }
}

impl Interrupt for DeadlineInterrupt {
    fn should_interrupt(&self) -> bool {
        Instant::now() >= self.deadline
    }
}

/// 尝试对启动器输入进行实时求值（读取当前设置偏好）。
pub fn evaluate(input: &str) -> Option<CalcResult> {
    evaluate_with_options(input, live_options())
}

/// 按指定偏好尝试对启动器输入进行实时求值。
///
/// 在进入 `fend-core` 前先做极轻的快速短路与防误判检查，避免影响普通应用搜索。
pub fn evaluate_with_options(input: &str, opts: CalcOptions) -> Option<CalcResult> {
    let raw = input.trim();
    if raw.is_empty() || raw.len() > MAX_INPUT_LEN {
        return None;
    }

    let (explicit, body) = strip_calc_prefix(raw);
    if !explicit && !opts.enabled {
        return None;
    }
    let body = body.trim();
    if body.is_empty() {
        return None;
    }

    // 快速短路：非显式前缀且不含任何 ASCII 数字时直接返回 None
    if !explicit && !body.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }

    // 防误判：纯数字（如 `12306`、`360`、`3.14`）不触发计算卡片
    if !explicit && is_plain_number(body) {
        return None;
    }

    let normalized = normalize_expr(body);
    let mut ctx = Context::new();
    let interrupt = DeadlineInterrupt::new(EVAL_TIMEOUT);
    let result = fend_core::evaluate_with_interrupt(&normalized, &mut ctx, &interrupt).ok()?;
    let main = result.get_main_result().trim();

    if main.is_empty()
        || (!explicit
            && (main.eq_ignore_ascii_case(body) || main.eq_ignore_ascii_case(&normalized)))
    {
        return None;
    }

    let formatted = main.to_owned();
    let display_value = format_display(&formatted, opts.thousands);

    Some(CalcResult {
        expr: body.to_owned(),
        formatted,
        display_value,
    })
}

fn strip_calc_prefix(s: &str) -> (bool, &str) {
    if let Some(rest) = s.strip_prefix('=') {
        return (true, rest);
    }
    if s.len() >= 4 && s[..4].eq_ignore_ascii_case("calc") {
        let rest = &s[4..];
        if rest.starts_with(char::is_whitespace) {
            return (true, rest);
        }
    }
    (false, s)
}

/// 判断是否为单个纯数字（允许负号、小数点、下划线、逗号）。
fn is_plain_number(s: &str) -> bool {
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    if s.is_empty() {
        return false;
    }
    let mut seen_digit = false;
    let mut seen_dot = false;
    for b in s.bytes() {
        if b.is_ascii_digit() {
            seen_digit = true;
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
        } else if b == b',' || b == b'_' {
            continue;
        } else {
            return false;
        }
    }
    seen_digit
}

/// 轻度预处理常见中文/键盘符号与自然写法。
fn normalize_expr(input: &str) -> String {
    let mut out = input
        .replace('×', "*")
        .replace('÷', "/")
        .replace('−', "-")
        .replace('（', "(")
        .replace('）', ")");

    // 支持 `15% of 200` 这种常用百分比写法，避免 fend 保留 `%` 单位输出 `3000%`
    let lower = out.to_ascii_lowercase();
    if let Some(idx) = lower.find(" of ") {
        let left = out[..idx].trim();
        let right = out[idx + 4..].trim();
        if let Some(pct) = left.strip_suffix('%').map(str::trim) {
            if !pct.is_empty() && !right.is_empty() {
                out = format!("({pct} / 100) * ({right})");
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::evaluate_with_options;
    use crate::calculator::settings::CalcOptions;

    fn eval(s: &str) -> Option<String> {
        evaluate_with_options(s, CalcOptions::default()).map(|r| r.display_text())
    }

    #[test]
    fn skips_plain_numbers_and_text() {
        assert_eq!(eval("chrome"), None);
        assert_eq!(eval("12306"), None);
        assert_eq!(eval("7-Zip"), None);
        assert_eq!(eval("1 +"), None);
        assert_eq!(eval("=123").as_deref(), Some("123"));
    }

    #[test]
    fn evaluates_arithmetic_and_functions() {
        assert_eq!(eval("1 + 2 * 3").as_deref(), Some("7"));
        assert_eq!(eval("(100 + 25) * 0.8").as_deref(), Some("100"));
        assert_eq!(eval("2^10").as_deref(), Some("1024"));
        assert_eq!(eval("sqrt 144").as_deref(), Some("12"));
        assert_eq!(eval("0.1 + 0.2").as_deref(), Some("0.3"));
        assert_eq!(eval("15% of 200").as_deref(), Some("30"));
    }

    #[test]
    fn converts_units_and_bases() {
        assert_eq!(eval("100 °C to °F").as_deref(), Some("212 °F"));
        assert_eq!(eval("2 GiB to MiB").as_deref(), Some("2048 MiB"));
        assert_eq!(eval("3 hours to minutes").as_deref(), Some("180 minutes"));
        assert_eq!(eval("0xff to decimal").as_deref(), Some("255"));
        assert_eq!(eval("10 to binary").as_deref(), Some("1010"));
    }
}
