//! 计算结果格式化：可选千分位分隔。

/// 为 `fend-core` 返回的纯十进制数值部分添加千分位逗号。
///
/// 会保留可选的 `approx. ` 前缀与尾部单位（如 `approx. 1234.56 mi` → `approx. 1,234.56 mi`）；
/// 对十六进制、二进制、八进制或科学计数法原样返回。
pub fn format_display(raw: &str, thousands: bool) -> String {
    if !thousands {
        return raw.to_owned();
    }
    let (prefix, rest) = if let Some(r) = raw.strip_prefix("approx. ") {
        ("approx. ", r)
    } else {
        ("", raw)
    };
    let (num, suffix) = match rest.find(' ') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };
    let formatted_num = add_thousands_sep(num);
    format!("{prefix}{formatted_num}{suffix}")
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
    }
}
