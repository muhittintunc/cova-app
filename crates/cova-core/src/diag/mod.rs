//! Tanılama: günlük dosyası adları ve saklama süresi, gizli bilgi maskeleme,
//! tanılama paketinin içeriği ve geri bildirim bağlantısı.
//!
//! Dosya sistemine dokunmayan saf mantık buradadır; dosya yazma ve paketleme
//! `src-tauri/src/diagnostics.rs` içindedir.

pub mod redact;
pub mod zip;

pub use redact::{MASK, redact, redact_json};
pub use zip::{ZipBuilder, ZipTooLarge, crc32};

/// Günlük dosyaları bu kadar gün saklanır.
pub const LOG_KEEP_DAYS: u64 = 7;
/// Tek günlük dosyası bu boyutu aşınca aynı gün için yeni parça açılır.
pub const LOG_PART_MAX_BYTES: u64 = 5 * 1024 * 1024;
/// Bir günün en fazla parça sayısı; aşılırsa o gün için yazma durur (disk koruması).
pub const LOG_MAX_PARTS_PER_DAY: u32 = 4;
/// Tanılama paketine giren son günlük günleri.
pub const BUNDLE_LOG_DAYS: u64 = 3;
/// Paket başına günlük baytı üst sınırı (en yeni parçalardan geriye doğru).
pub const BUNDLE_LOG_MAX_BYTES: usize = 8 * 1024 * 1024;

/// Geri bildirim sayfası. Depo gizli olduğu için yalnızca depo sahibi açabilir;
/// satıştan önce herkese açık bir destek adresiyle değiştirilmelidir.
pub const FEEDBACK_URL: &str = "https://github.com/muhittintunc/cova-app/issues/new";

/// UTC gün numarası (1970-01-01 = 0).
#[must_use]
pub fn utc_day(unix_secs: u64) -> u64 {
    unix_secs / 86_400
}

/// `cova-YYYY-MM-DD.log` (part 0) veya `cova-YYYY-MM-DD.N.log`. Tarih UTC'dir.
#[must_use]
pub fn log_file_name(day: u64, part: u32) -> String {
    let (y, m, d) = crate::ai::time::civil_from_days(i64::try_from(day).unwrap_or(0));
    if part == 0 {
        format!("cova-{y:04}-{m:02}-{d:02}.log")
    } else {
        format!("cova-{y:04}-{m:02}-{d:02}.{part}.log")
    }
}

/// Dosya adından UTC gün numarası ve parça. Cova'nın günlüğü değilse `None`.
#[must_use]
pub fn parse_log_file_name(name: &str) -> Option<(u64, u32)> {
    let rest = name.strip_prefix("cova-")?.strip_suffix(".log")?;
    let (date, part) = match rest.split_once('.') {
        Some((date, part)) => (date, part.parse::<u32>().ok()?),
        None => (rest, 0),
    };
    let mut it = date.split('-');
    let (y, m, d) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some() || y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return None;
    }
    let (y, m, d): (i64, i64, i64) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = crate::ai::time::days_from_civil(y, m, d);
    // Ay sonunu aşan tarih (ör. 02-31) geri çevrilince tutmaz.
    if crate::ai::time::civil_from_days(day) != (y, m, d) {
        return None;
    }
    Some((u64::try_from(day).ok()?, part))
}

/// Saklama süresini aşan Cova günlüklerinin adları (diğer dosyalara dokunulmaz).
#[must_use]
pub fn expired_logs<'a>(names: impl IntoIterator<Item = &'a str>, today: u64) -> Vec<&'a str> {
    names
        .into_iter()
        .filter(|n| {
            parse_log_file_name(n)
                .is_some_and(|(day, _)| day.saturating_add(LOG_KEEP_DAYS) <= today)
        })
        .collect()
}

/// Pakete girecek günlükler: son `BUNDLE_LOG_DAYS` gün, en yeniden eskiye sıralı.
#[must_use]
pub fn bundle_logs<'a>(names: impl IntoIterator<Item = &'a str>, today: u64) -> Vec<&'a str> {
    let mut picked: Vec<(u64, u32, &str)> = names
        .into_iter()
        .filter_map(|n| parse_log_file_name(n).map(|(d, p)| (d, p, n)))
        .filter(|(d, _, _)| today.saturating_sub(*d) < BUNDLE_LOG_DAYS)
        .collect();
    picked.sort_by_key(|&(d, p, _)| std::cmp::Reverse((d, p)));
    picked.into_iter().map(|(_, _, n)| n).collect()
}

/// Paket adı: `cova-tanilama-YYYYMMDD-HHMMSS.zip` (UTC).
#[must_use]
pub fn bundle_file_name(unix_secs: u64) -> String {
    let (y, m, d) =
        crate::ai::time::civil_from_days(i64::try_from(utc_day(unix_secs)).unwrap_or(0));
    let rem = unix_secs % 86_400;
    format!(
        "cova-tanilama-{y:04}{m:02}{d:02}-{:02}{:02}{:02}.zip",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// URL sorgu değeri için yüzde kodlama (RFC 3986 ayrılmamış karakterler korunur).
#[must_use]
pub fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Geri bildirim sayfasının adresi: başlık ve gövde yalnızca sürümü ve işletim
/// sistemini içerir; kişisel bilgi yoktur. Paket kullanıcı tarafından eklenir.
#[must_use]
pub fn feedback_url(version: &str, os: &str) -> String {
    let title = format!("Cova {version}: ");
    let body = format!(
        "**Ne oldu?**\n\n\n**Ne bekliyordun?**\n\n\n**Adımlar**\n1. \n\n---\nSürüm: {version}\nSistem: {os}\n\nTanılama paketini (Ayarlar > Hakkında) buraya sürükleyebilirsin.\n"
    );
    format!(
        "{FEEDBACK_URL}?title={}&body={}",
        percent_encode(&title),
        percent_encode(&body)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEC_18: u64 = 20_805; // 2026-12-18

    #[test]
    fn log_names_round_trip() {
        assert_eq!(log_file_name(DEC_18, 0), "cova-2026-12-18.log");
        assert_eq!(log_file_name(DEC_18, 2), "cova-2026-12-18.2.log");
        assert_eq!(
            parse_log_file_name("cova-2026-12-18.log"),
            Some((DEC_18, 0))
        );
        assert_eq!(
            parse_log_file_name("cova-2026-12-18.2.log"),
            Some((DEC_18, 2))
        );
        for bad in [
            "cova-2026-02-31.log",
            "cova-2026-13-01.log",
            "cova-26-12-18.log",
            "cova-2026-12-18.x.log",
            "notes.txt",
            "cova-2026-12-18.log.bak",
        ] {
            assert_eq!(parse_log_file_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn expired_logs_keeps_last_week_and_foreign_files() {
        let names = [
            "cova-2026-12-18.log",
            "cova-2026-12-12.log",
            "cova-2026-12-11.log",
            "cova-2026-12-11.1.log",
            "cova-2026-11-30.log",
            "settings.json",
        ];
        assert_eq!(
            expired_logs(names, DEC_18),
            [
                "cova-2026-12-11.log",
                "cova-2026-12-11.1.log",
                "cova-2026-11-30.log"
            ]
        );
    }

    #[test]
    fn bundle_picks_last_three_days_newest_first() {
        let names = [
            "cova-2026-12-15.log",
            "cova-2026-12-16.log",
            "cova-2026-12-18.log",
            "cova-2026-12-18.1.log",
            "cova-2026-12-17.log",
            "other.log",
        ];
        assert_eq!(
            bundle_logs(names, DEC_18),
            [
                "cova-2026-12-18.1.log",
                "cova-2026-12-18.log",
                "cova-2026-12-17.log",
                "cova-2026-12-16.log"
            ]
        );
    }

    #[test]
    fn bundle_name_uses_utc_stamp() {
        assert_eq!(
            bundle_file_name(1_797_582_644),
            "cova-tanilama-20261218-083044.zip"
        );
    }

    #[test]
    fn feedback_url_is_fixed_and_encoded() {
        let url = feedback_url("0.1.0", "Windows 11 & co");
        assert!(url.starts_with(
            "https://github.com/muhittintunc/cova-app/issues/new?title=Cova%200.1.0%3A%20&body="
        ));
        assert!(url.contains("Windows%2011%20%26%20co"));
        assert!(!url.contains(' '));
        assert_eq!(percent_encode("a b/ğ"), "a%20b%2F%C4%9F");
    }
}
