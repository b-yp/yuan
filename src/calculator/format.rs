//! 计算结果格式化：货币 2 位小数规范化与可选千分位分隔。

/// 为 `fend-core` 返回的结果做轻量展示格式化：
/// - 货币结果（如 `667.540400001 CNY`）四舍五入到 2 位小数；
/// - 可选千分位分隔（保留 `approx. ` 前缀与单位）；
/// - 十六进制、二进制、八进制、分数与科学计数法原样返回。
pub fn format_display(raw: &str, thousands: bool) -> String {
    let (prefix, rest) = if let Some(r) = raw.strip_prefix("approx. ") {
        ("approx. ", r)
    } else {
        ("", raw)
    };
    let (num, suffix) = match rest.find(' ') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };

    let rounded = round_currency_if_applicable(num, suffix);
    let formatted_num = if thousands {
        add_thousands_sep(&rounded)
    } else {
        rounded
    };
    format!("{prefix}{formatted_num}{suffix}")
}

fn round_currency_if_applicable(num: &str, suffix: &str) -> String {
    let unit = suffix.trim();
    if unit.len() == 3 && unit.bytes().all(|b| b.is_ascii_uppercase()) {
        if let Ok(v) = num.parse::<f64>() {
            if v.is_finite() {
                let s = format!("{v:.2}");
                return if s == "-0.00" { "0.00".to_owned() } else { s };
            }
        }
    }
    num.to_owned()
}

/// 为已格式化的十进制数字字符串添加千分位逗号。
pub fn add_thousands_sep(num: &str) -> String {
    if num.contains('e')
        || num.contains('E')
        || num.contains('/')
        || num.starts_with("0x")
        || num.starts_with("0b")
        || num.starts_with("0o")
    {
        return num.to_owned();
    }
    let (sign, rest) = match num.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", num),
    };
    if !rest.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return num.to_owned();
    }
    let (int_part, frac_part) = match rest.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (rest, None),
    };
    if int_part.len() <= 3 {
        return num.to_owned();
    }

    let mut out = String::with_capacity(num.len() + int_part.len() / 3);
    out.push_str(sign);
    for (idx, ch) in int_part.chars().enumerate() {
        if idx > 0 && (int_part.len() - idx) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if let Some(f) = frac_part {
        out.push('.');
        out.push_str(f);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{add_thousands_sep, format_display};

    #[test]
    fn adds_thousands_separator_safely() {
        assert_eq!(add_thousands_sep("1234567.89"), "1,234,567.89");
        assert_eq!(add_thousands_sep("-1000"), "-1,000");
        assert_eq!(add_thousands_sep("123"), "123");
        assert_eq!(add_thousands_sep("0xff00"), "0xff00");
        assert_eq!(add_thousands_sep("1/3"), "1/3");
        assert_eq!(format_display("2048 MB", true), "2,048 MB");
        assert_eq!(
            format_display("approx. 1234.5 km", true),
            "approx. 1,234.5 km"
        );
        assert_eq!(format_display("2048 MB", false), "2048 MB");
        assert_eq!(format_display("667.5404 CNY", false), "667.54 CNY");
        assert_eq!(format_display("16246.1095 JPY", true), "16,246.11 JPY");
    }
}
