//! RFC 3339 zaman damgaları. Yalnızca Claude Code ve Admin API'nin kullandığı
//! biçimler desteklenir: `2026-12-15T10:20:30Z`, `…30.123Z`, `…30+03:00`.

use crate::model::EpochMs;

/// Proleptik Gregoryen takvimde 1970-01-01'den bu yana gün sayısı.
/// (Howard Hinnant'ın `days_from_civil` algoritması.)
pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub(crate) fn civil_from_days(z: i64) -> (i64, i64, i64) {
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

fn digits(s: &str) -> Option<i64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// RFC 3339 metnini 1970'ten bu yana milisaniyeye çevirir. Geçersizse `None`.
#[must_use]
pub fn parse_rfc3339(s: &str) -> Option<EpochMs> {
    let s = s.trim();
    if s.len() < 20 || !s.is_ascii() {
        return None;
    }
    let (date, rest) = s.split_at(10);
    let b = date.as_bytes();
    if b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let y = digits(&date[0..4])?;
    let mo = digits(&date[5..7])?;
    let d = digits(&date[8..10])?;
    let sep = rest.as_bytes()[0];
    if sep != b'T' && sep != b't' && sep != b' ' {
        return None;
    }
    let rest = &rest[1..];
    if rest.len() < 9 || rest.as_bytes()[2] != b':' || rest.as_bytes()[5] != b':' {
        return None;
    }
    let h = digits(&rest[0..2])?;
    let mi = digits(&rest[3..5])?;
    let sec = digits(&rest[6..8])?;
    let mut tail = &rest[8..];
    let mut millis = 0i64;
    if let Some(frac) = tail.strip_prefix('.') {
        let n = frac.bytes().take_while(u8::is_ascii_digit).count();
        if n == 0 {
            return None;
        }
        let f = &frac[..n];
        let ms = format!("{:0<3}", &f[..n.min(3)]);
        millis = digits(&ms)?;
        tail = &frac[n..];
    }
    let offset_min: i64 = match tail {
        "Z" | "z" => 0,
        t if t.len() == 6 && (t.starts_with('+') || t.starts_with('-')) && &t[3..4] == ":" => {
            let oh = digits(&t[1..3])?;
            let om = digits(&t[4..6])?;
            let v = oh * 60 + om;
            if t.starts_with('-') { -v } else { v }
        }
        _ => return None,
    };
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 60 {
        return None;
    }
    let days = days_from_civil(y, mo, d);
    let secs = days * 86_400 + h * 3600 + mi * 60 + sec.min(59) - offset_min * 60;
    let ms = secs.checked_mul(1000)?.checked_add(millis)?;
    u64::try_from(ms).ok()
}

/// Milisaniyeyi `YYYY-MM-DDTHH:MM:SSZ` biçiminde (UTC, saniye hassasiyeti) yazar.
#[must_use]
pub fn format_rfc3339(ms: EpochMs) -> String {
    let secs = i64::try_from(ms / 1000).unwrap_or(i64::MAX / 2);
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        sod / 3600,
        (sod / 60) % 60,
        sod % 60
    )
}

/// Saat başına aşağı yuvarlar (UTC).
#[must_use]
pub fn floor_to_hour(ms: EpochMs) -> EpochMs {
    ms - ms % 3_600_000
}

/// Ay başı (UTC) 00:00.
#[must_use]
pub fn start_of_month(ms: EpochMs) -> EpochMs {
    let days = i64::try_from(ms / 86_400_000).unwrap_or(0);
    let (y, m, _) = civil_from_days(days);
    let first = days_from_civil(y, m, 1);
    u64::try_from(first).unwrap_or(0) * 86_400_000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_forms() {
        assert_eq!(parse_rfc3339("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_rfc3339("1970-01-01T00:00:01.5Z"), Some(1500));
        assert_eq!(parse_rfc3339("1970-01-01T00:00:01.123456Z"), Some(1123));
        assert_eq!(parse_rfc3339("1970-01-01T03:00:00+03:00"), Some(0));
        assert_eq!(
            parse_rfc3339("2026-12-15T10:20:30.000Z"),
            Some(1_797_330_030_000)
        );
    }

    #[test]
    fn rejects_garbage() {
        for bad in [
            "",
            "2026-12-15",
            "2026-13-01T00:00:00Z",
            "2026-12-15T10:20:30",
            "abcd-ef-ghT00:00:00Z",
            "2026-12-15T10:20:30.Z",
        ] {
            assert_eq!(parse_rfc3339(bad), None, "{bad}");
        }
    }

    #[test]
    fn format_round_trips() {
        for ms in [0, 1_797_330_030_000, 951_782_400_000 /* 2000-02-29 */] {
            assert_eq!(parse_rfc3339(&format_rfc3339(ms)), Some(ms));
        }
        assert_eq!(format_rfc3339(1_797_330_030_999), "2026-12-15T10:20:30Z");
    }

    #[test]
    fn month_and_hour_floors() {
        let t = parse_rfc3339("2026-12-15T10:20:30Z").unwrap_or_default();
        assert_eq!(format_rfc3339(floor_to_hour(t)), "2026-12-15T10:00:00Z");
        assert_eq!(format_rfc3339(start_of_month(t)), "2026-12-01T00:00:00Z");
    }
}
