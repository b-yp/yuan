//! 剪贴板列表的时间分区与扁平化行类型。

#[cfg(not(target_os = "windows"))]
use super::store::now_millis;

/// 剪贴板列表分组（置顶项固定在最前，其余按本地自然日分区）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TimeSection {
    Pinned,
    Today,
    Yesterday,
    Last7Days,
    Earlier,
}

impl TimeSection {
    pub(super) const fn from_days_ago(days_ago: i64) -> Self {
        if days_ago <= 0 {
            Self::Today
        } else if days_ago == 1 {
            Self::Yesterday
        } else if days_ago < 7 {
            Self::Last7Days
        } else {
            Self::Earlier
        }
    }

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Pinned => "置顶",
            Self::Today => "今天",
            Self::Yesterday => "昨天",
            Self::Last7Days => "最近 7 天",
            Self::Earlier => "更早",
        }
    }

    pub(super) const fn key(self) -> &'static str {
        match self {
            Self::Pinned => "hdr:pinned",
            Self::Today => "hdr:today",
            Self::Yesterday => "hdr:yesterday",
            Self::Last7Days => "hdr:last7days",
            Self::Earlier => "hdr:earlier",
        }
    }
}

/// 虚拟列表中的扁平化行：时间分区标题或真实记录（保存 `filtered_indices` 内的逻辑下标）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DisplayRow {
    Header { section: TimeSection, first: bool },
    Item(usize),
}

const MILLIS_PER_DAY: i64 = 86_400_000;

/// 计算本地自然日序号，用于精确区分「今天 / 昨天 / 最近 7 天 / 更早」。
pub(super) fn local_day_index(timestamp_ms: i64, offset_ms: i64) -> i64 {
    (timestamp_ms + offset_ms).div_euclid(MILLIS_PER_DAY)
}

/// 获取当前本地时区相对 UTC 的偏移（毫秒）。
pub(super) fn local_utc_offset_ms() -> i64 {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct WinSystemTime {
            year: u16,
            month: u16,
            day_of_week: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            milliseconds: u16,
        }

        unsafe extern "system" {
            fn GetLocalTime(lp_system_time: *mut WinSystemTime);
            fn GetSystemTime(lp_system_time: *mut WinSystemTime);
        }

        let mut local = WinSystemTime {
            year: 0,
            month: 0,
            day_of_week: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            milliseconds: 0,
        };
        let mut utc = WinSystemTime {
            year: 0,
            month: 0,
            day_of_week: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            milliseconds: 0,
        };
        unsafe {
            GetLocalTime(&mut local);
            GetSystemTime(&mut utc);
        }
        let to_ms = |t: &WinSystemTime| {
            let days = days_from_civil(i64::from(t.year), u32::from(t.month), u32::from(t.day));
            days * MILLIS_PER_DAY
                + i64::from(t.hour) * 3_600_000
                + i64::from(t.minute) * 60_000
                + i64::from(t.second) * 1_000
                + i64::from(t.milliseconds)
        };
        // 四舍五入到分钟，消除两次系统调用之间的毫秒抖动。
        let diff_ms = to_ms(&local) - to_ms(&utc);
        ((diff_ms + if diff_ms >= 0 { 30_000 } else { -30_000 }) / 60_000) * 60_000
    }
    #[cfg(not(target_os = "windows"))]
    {
        #[repr(C)]
        struct Tm {
            tm_sec: i32,
            tm_min: i32,
            tm_hour: i32,
            tm_mday: i32,
            tm_mon: i32,
            tm_year: i32,
            tm_wday: i32,
            tm_yday: i32,
            tm_isdst: i32,
            tm_gmtoff: isize,
            tm_zone: *const std::ffi::c_char,
        }

        unsafe extern "C" {
            fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm;
        }

        let now_secs = now_millis() / 1000;
        let mut tm = Tm {
            tm_sec: 0,
            tm_min: 0,
            tm_hour: 0,
            tm_mday: 0,
            tm_mon: 0,
            tm_year: 0,
            tm_wday: 0,
            tm_yday: 0,
            tm_isdst: 0,
            tm_gmtoff: 0,
            tm_zone: std::ptr::null(),
        };
        unsafe {
            if !localtime_r(&now_secs, &mut tm).is_null() {
                return (tm.tm_gmtoff as i64) * 1000;
            }
        }
        0
    }
}

/// Howard Hinnant 算法：将公历年月日换算为相对 1970-01-01 的天数。
#[cfg(target_os = "windows")]
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400) as u64;
    let m = u64::from(month);
    let d = u64::from(day);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}
