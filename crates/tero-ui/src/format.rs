//! Human-readable formatting shared by every screen, so sizes, times and
//! permissions read the same everywhere.

/// The zone days and times are shown in: `TimeZone::system()` in the app.
pub use jiff::tz::TimeZone;

/// `0 B`, `912 B`, `4.2 KB`, `18 MB`, `1.6 GB` (powers of 1024).
/// `10000` → `10,000`.
/// `n` things, the noun agreeing with the number: "1 host", "3 hosts".
/// English plurals here are regular: the noun takes an "s".
pub fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    if n < 1024 {
        return format!("{n} B");
    }
    let mut value = n as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if value < 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.0} {}", UNITS[unit])
    }
}

/// Relative time for `then` (Unix seconds) seen from `now`:
/// `Just now`, `5 min ago`, `3 h ago`, `Yesterday`, `4 days ago`, or the
/// calendar date (`2026-03-14`) once it is more than a week old.
pub fn ago(then: u64, now: u64) -> String {
    let d = now.saturating_sub(then);
    match d {
        0..60 => "Just now".into(),
        60..3_600 => format!("{} min ago", d / 60),
        3_600..86_400 => format!("{} h ago", d / 3_600),
        86_400..172_800 => "Yesterday".into(),
        172_800..604_800 => format!("{} days ago", d / 86_400),
        _ => date(then),
    }
}

/// `YYYY-MM-DD` (UTC) for Unix seconds.
pub fn date(secs: u64) -> String {
    // Howard Hinnant's days-to-civil algorithm.
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The local day of `then` (Unix seconds) as a log heading, seen from
/// `now`: `Today`, `Yesterday`, a weekday within the week (`Monday`), else
/// `14 Mar 2026`.
pub fn day(then: u64, now: u64, tz: &jiff::tz::TimeZone) -> String {
    let (Some(t), Some(n)) = (local(then, tz), local(now, tz)) else {
        return date(then);
    };
    let days = n
        .date()
        .since(t.date())
        .map_or(i32::MAX, |span| span.get_days());
    match days {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        2..7 => t.strftime("%A").to_string(),
        _ => t.strftime("%-d %b %Y").to_string(),
    }
}

/// The local time of day of `then`: `14:02`.
pub fn clock(then: u64, tz: &jiff::tz::TimeZone) -> String {
    local(then, tz).map_or_else(String::new, |t| t.strftime("%H:%M").to_string())
}

fn local(secs: u64, tz: &jiff::tz::TimeZone) -> Option<jiff::ZonedDateTime> {
    let t = jiff::Timestamp::from_second(i64::try_from(secs).ok()?).ok()?;
    Some(t.to_zoned_datetime(tz.clone()))
}

/// "0.12 s", "1.4 s", "12 s".
pub fn seconds(d: std::time::Duration) -> String {
    let s = d.as_secs_f32();
    if s < 0.05 {
        "under 0.1 s".to_owned()
    } else if s < 1.0 {
        format!("{s:.2} s")
    } else if s < 10.0 {
        format!("{s:.1} s")
    } else {
        format!("{s:.0} s")
    }
}

/// How long something lasted: `40 s`, `12 min`, `1 h 4 min`, `3 d 2 h`.
pub fn span(secs: u64) -> String {
    match secs {
        0..60 => format!("{secs} s"),
        60..3_600 => format!("{} min", secs / 60),
        3_600..86_400 => match (secs / 3_600, secs % 3_600 / 60) {
            (h, 0) => format!("{h} h"),
            (h, m) => format!("{h} h {m} min"),
        },
        _ => match (secs / 86_400, secs % 86_400 / 3_600) {
            (d, 0) => format!("{d} d"),
            (d, h) => format!("{d} d {h} h"),
        },
    }
}

/// `rwxr-xr-x` from Unix mode bits (file type bits are ignored).
pub fn mode(bits: u32) -> String {
    let mut s = String::with_capacity(9);
    for shift in [6, 3, 0] {
        let b = (bits >> shift) & 0o7;
        s.push(if b & 4 != 0 { 'r' } else { '-' });
        s.push(if b & 2 != 0 { 'w' } else { '-' });
        s.push(if b & 1 != 0 { 'x' } else { '-' });
    }
    s
}

/// Transfer rate, e.g. `12 MB/s`.
pub fn rate(bytes_per_sec: f64) -> String {
    format!("{}/s", bytes(bytes_per_sec.max(0.0) as u64))
}

/// Shorten `s` to at most `max` characters by cutting out its middle, so
/// both ends stay readable: `admin@…0.1.21`. The end keeps more than the
/// start, because the end of an address is what tells hosts apart.
pub fn middle_ellipsis(s: &str, max: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max {
        return s.to_string();
    }
    if max <= 1 {
        return "…".chars().take(max).collect();
    }
    let keep = max - 1;
    let head = keep * 2 / 5;
    let tail = keep - head;
    let mut out: String = chars[..head].iter().collect();
    out.push('…');
    out.extend(&chars[chars.len() - tail..]);
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_count_agrees_with_its_noun() {
        assert_eq!(super::count(0, "host"), "0 hosts");
        assert_eq!(super::count(1, "host"), "1 host");
        assert_eq!(super::count(12, "item"), "12 items");
    }

    use super::*;

    #[test]
    fn short_times_say_more_digits() {
        use std::time::Duration;
        assert_eq!(seconds(Duration::from_millis(4)), "under 0.1 s");
        assert_eq!(seconds(Duration::from_millis(120)), "0.12 s");
        assert_eq!(seconds(Duration::from_millis(1400)), "1.4 s");
        assert_eq!(seconds(Duration::from_secs(12)), "12 s");
    }

    #[test]
    fn middle_ellipsis_keeps_both_ends() {
        assert_eq!(middle_ellipsis("root@host", 20), "root@host");
        let cut = middle_ellipsis("admin@10.0.1.21:2222", 16);
        assert_eq!(cut.chars().count(), 16);
        assert!(cut.starts_with("admin@"));
        assert!(cut.ends_with(":2222"));
        assert!(cut.contains('…'));
        assert_eq!(middle_ellipsis("abc", 1), "…");
        assert_eq!(middle_ellipsis("abc", 0), "");
    }

    #[test]
    fn groups_thousands() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_000), "1,000");
        assert_eq!(thousands(100_000), "100,000");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn sizes() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(1023), "1023 B");
        assert_eq!(bytes(4300), "4.2 KB");
        assert_eq!(bytes(18 * 1024 * 1024), "18 MB");
    }

    #[test]
    fn times() {
        let now = 1_800_000_000;
        assert_eq!(ago(now - 5, now), "Just now");
        assert_eq!(ago(now - 300, now), "5 min ago");
        assert_eq!(ago(now - 90_000, now), "Yesterday");
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_765_929_600), "2025-12-17");
    }

    #[test]
    fn modes() {
        assert_eq!(mode(0o755), "rwxr-xr-x");
        assert_eq!(mode(0o100644), "rw-r--r--");
    }

    #[test]
    fn a_log_day_reads_today_yesterday_a_weekday_then_a_date() {
        let tz = jiff::tz::TimeZone::UTC;
        // Thursday 2026-12-17 15:00 UTC.
        let now = 1_797_519_600;
        assert_eq!(day(now - 3_600, now, &tz), "Today");
        assert_eq!(day(now - 15 * 3_600 - 1, now, &tz), "Yesterday");
        assert_eq!(day(now - 3 * 86_400, now, &tz), "Monday");
        assert_eq!(day(now - 10 * 86_400, now, &tz), "7 Dec 2026");
    }

    #[test]
    fn a_log_day_follows_the_local_zone() {
        // 23:30 UTC on the 16th is the 17th in Dhaka (UTC+6).
        let dhaka = jiff::tz::TimeZone::fixed(jiff::tz::offset(6));
        let then = 1_797_463_800;
        let now = then + 3_600;
        assert_eq!(day(then, now, &dhaka), "Today");
        assert_eq!(clock(then, &dhaka), "05:30");
        assert_eq!(clock(then, &jiff::tz::TimeZone::UTC), "23:30");
    }

    #[test]
    fn a_span_says_the_two_largest_units() {
        assert_eq!(span(40), "40 s");
        assert_eq!(span(12 * 60 + 5), "12 min");
        assert_eq!(span(3_600), "1 h");
        assert_eq!(span(3_600 + 4 * 60), "1 h 4 min");
        assert_eq!(span(3 * 86_400 + 2 * 3_600), "3 d 2 h");
    }
}
