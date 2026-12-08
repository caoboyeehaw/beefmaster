//! US equity market clock (America/New_York, regular session 09:30–16:00, Mon–Fri).
//!
//! DST follows the US rule since 2007: second Sunday of March 02:00 local to the
//! first Sunday of November 02:00 local. Exchange holidays are not modeled; on a
//! holiday Yahoo quotes simply do not move and the crew sees a closed market state.

const DAY: i64 = 86_400;

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Civil (year, month, day) for days since 1970-01-01.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// 0 = Sunday.
fn weekday(days: i64) -> i64 {
    (days + 4).rem_euclid(7)
}

/// Day number of the n-th Sunday (1-based) of a month.
fn nth_sunday(y: i64, m: i64, n: i64) -> i64 {
    let first = days_from_civil(y, m, 1);
    let to_sun = (7 - weekday(first)) % 7;
    first + to_sun + 7 * (n - 1)
}

/// New York UTC offset in seconds at a UTC instant (-4h in DST, else -5h).
pub fn ny_offset(utc: i64) -> i64 {
    let (y, _, _) = civil_from_days(utc.div_euclid(DAY));
    // DST starts 02:00 EST (07:00 UTC), ends 02:00 EDT (06:00 UTC).
    let start = nth_sunday(y, 3, 2) * DAY + 7 * 3600;
    let end = nth_sunday(y, 11, 1) * DAY + 6 * 3600;
    if utc >= start && utc < end {
        -4 * 3600
    } else {
        -5 * 3600
    }
}

/// New York local time: (days since epoch, seconds into the day).
pub fn ny_local(utc: i64) -> (i64, i64) {
    let local = utc + ny_offset(utc);
    (local.div_euclid(DAY), local.rem_euclid(DAY))
}

/// True during the regular session on a weekday.
pub fn market_open(utc: i64) -> bool {
    let (days, secs) = ny_local(utc);
    let wd = weekday(days);
    (1..=5).contains(&wd) && (9 * 3600 + 30 * 60..16 * 3600).contains(&secs)
}

/// The New York trading date as `YYYY-MM-DD` (used to roll the daily-loss window).
pub fn ny_date(utc: i64) -> String {
    let (y, m, d) = civil_from_days(ny_local(utc).0);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(y: i64, m: i64, d: i64, h: i64, min: i64) -> i64 {
        days_from_civil(y, m, d) * DAY + h * 3600 + min * 60
    }

    #[test]
    fn civil_roundtrip() {
        for z in [-1000, 0, 19_000, 20_000, 30_000] {
            let (y, m, d) = civil_from_days(z);
            assert_eq!(days_from_civil(y, m, d), z);
        }
        assert_eq!(weekday(days_from_civil(2026, 12, 8)), 2); // Tuesday
    }

    #[test]
    fn dst_boundaries_2026() {
        // DST 2026: Mar 8 to Nov 1.
        assert_eq!(ny_offset(utc(2026, 3, 8, 6, 59)), -5 * 3600);
        assert_eq!(ny_offset(utc(2026, 3, 8, 7, 0)), -4 * 3600);
        assert_eq!(ny_offset(utc(2026, 11, 1, 5, 59)), -4 * 3600);
        assert_eq!(ny_offset(utc(2026, 11, 1, 6, 0)), -5 * 3600);
    }

    #[test]
    fn session_hours() {
        // Tue 2026-12-08, EST: open 14:30 UTC, close 21:00 UTC.
        assert!(!market_open(utc(2026, 12, 8, 14, 29)));
        assert!(market_open(utc(2026, 12, 8, 14, 30)));
        assert!(market_open(utc(2026, 12, 8, 20, 59)));
        assert!(!market_open(utc(2026, 12, 8, 21, 0)));
        // Summer (EDT): open 13:30 UTC.
        assert!(market_open(utc(2026, 7, 8, 13, 30)));
        // Saturday.
        assert!(!market_open(utc(2026, 12, 12, 16, 0)));
        assert_eq!(ny_date(utc(2026, 12, 9, 3, 0)), "2026-12-08");
    }
}
