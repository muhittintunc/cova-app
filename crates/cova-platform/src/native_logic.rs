//! Windows uygulamalarının kullandığı saf yardımcılar.
//!
//! Bu fonksiyonlar Win32/WinRT çağrısı yapmaz; yalnızca gelen ham değerleri
//! yorumlar. Ayrı tutulmalarının sebebi her platformda birim testle
//! doğrulanabilmeleridir (`windows/` modülü yalnızca Windows'ta derlenir).

// Windows dışı hedeflerde bu yardımcıları yalnızca testler kullanır.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use cova_core::model::{PlaybackStatus, PowerState};

/// 1601-01-01 ile 1970-01-01 arası, 100 ns birimiyle.
const FILETIME_UNIX_OFFSET: i64 = 116_444_736_000_000_000;

/// WinRT `DateTime.UniversalTime` / Win32 FILETIME (100 ns, 1601'den) → Unix ms.
pub fn filetime_to_unix_ms(ticks: i64) -> u64 {
    let since_unix = ticks.saturating_sub(FILETIME_UNIX_OFFSET).max(0);
    u64::try_from(since_unix / 10_000).unwrap_or(0)
}

/// WinRT `TimeSpan.Duration` (100 ns) → ms; negatif değerler 0 olur.
pub fn ticks_to_ms(ticks: i64) -> u64 {
    u64::try_from(ticks.max(0) / 10_000).unwrap_or(0)
}

/// ms → WinRT `TimeSpan.Duration`.
pub fn ms_to_ticks(ms: u64) -> i64 {
    i64::try_from(ms)
        .unwrap_or(i64::MAX / 10_000)
        .saturating_mul(10_000)
}

/// SMTC oynatma durumu (enum değeri) → model.
/// 0 Closed, 1 Opened, 2 Changing, 3 Stopped, 4 Playing, 5 Paused.
pub fn playback_status(raw: i32) -> PlaybackStatus {
    match raw {
        4 => PlaybackStatus::Playing,
        5 => PlaybackStatus::Paused,
        _ => PlaybackStatus::Stopped,
    }
}

/// SMTC zaman çizelgesinin "o an"ki konumu.
///
/// `LastUpdatedTime` geçmişte kalmışsa ve parça çalıyorsa, uygulamaların çoğu konumu
/// sürekli güncellemediği için aradaki süre eklenir; sonuç süreyle sınırlanır.
pub fn timeline_position(
    position_ms: u64,
    last_updated_ms: u64,
    duration_ms: u64,
    playing: bool,
    now_ms: u64,
) -> u64 {
    let mut pos = position_ms;
    if playing && last_updated_ms > 0 && now_ms > last_updated_ms {
        pos = pos.saturating_add(now_ms - last_updated_ms);
    }
    if duration_ms > 0 {
        pos = pos.min(duration_ms);
    }
    pos
}

/// SMTC `SourceAppUserModelId` değerinden okunur uygulama adı.
///
/// Örnekler: `Spotify.exe` → Spotify, `SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify`
/// → Spotify, `MSEdge` → Edge, `Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic`
/// → Medya Oynatıcı.
pub fn app_name_from_aumid(aumid: &str) -> String {
    let raw = aumid.trim();
    if raw.is_empty() {
        return String::new();
    }
    let last = raw.rsplit('!').next().unwrap_or(raw);
    let last = last.rsplit(['\\', '/']).next().unwrap_or(last);
    let stem = last
        .strip_suffix(".exe")
        .or_else(|| last.strip_suffix(".EXE"))
        .unwrap_or(last);
    let key = stem.rsplit('.').next().unwrap_or(stem).to_lowercase();
    let known = match key.as_str() {
        "chrome" => Some("Chrome"),
        "msedge" => Some("Edge"),
        "firefox" => Some("Firefox"),
        "spotify" => Some("Spotify"),
        "zunemusic" => Some("Medya Oynatıcı"),
        "vlc" => Some("VLC"),
        "applemusic" | "applemusicwin" => Some("Apple Music"),
        "brave" => Some("Brave"),
        "opera" => Some("Opera"),
        "foobar2000" => Some("foobar2000"),
        _ => None,
    };
    if let Some(name) = known {
        return name.to_string();
    }
    let base = stem.rsplit('.').next().unwrap_or(stem);
    // Paket adı: yayımcı ekini (`_8wekyb3d8bbwe`) at.
    let base = base.split('_').next().unwrap_or(base);
    let mut chars = base.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// `CapabilityAccessManager\ConsentStore` alt anahtar adından uygulama adı.
///
/// Paketli uygulamalar paket aile adıyla (`Microsoft.WindowsCamera_8wekyb3d8bbwe`),
/// paketsizler `NonPackaged` altında `#` ile kodlanmış tam yolla
/// (`C:#Program Files#Zoom#bin#Zoom.exe`) tutulur.
pub fn consent_app_name(key_name: &str) -> String {
    let decoded = key_name.replace('#', "\\");
    if decoded.contains('\\') {
        let file = decoded.rsplit('\\').next().unwrap_or(&decoded);
        let stem = file
            .strip_suffix(".exe")
            .or_else(|| file.strip_suffix(".EXE"))
            .unwrap_or(file);
        return stem.to_string();
    }
    let family = key_name.split('_').next().unwrap_or(key_name);
    family.rsplit('.').next().unwrap_or(family).to_string()
}

/// Bir izin kaydı "şu an kullanımda" mı: başlamış ve bitmemiş.
pub fn consent_in_use(last_used_start: u64, last_used_stop: u64) -> bool {
    last_used_start > 0 && last_used_stop == 0
}

/// Kullanımdaki uygulamaları sıralar ve tekrarlarını atar (olay gürültüsünü azaltır).
pub fn normalize_app_list(mut apps: Vec<String>) -> Vec<String> {
    apps.retain(|a| !a.trim().is_empty());
    apps.sort_by_key(|a| a.to_lowercase());
    apps.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    apps
}

/// Yüzde (0–100) → 0.0–1.0.
pub fn percent_to_level(pct: u32) -> f32 {
    pct.min(100) as f32 / 100.0
}

/// 0.0–1.0 → yüzde (0–100).
pub fn level_to_percent(level: f32) -> u32 {
    let clamped = if level.is_finite() {
        level.clamp(0.0, 1.0)
    } else {
        0.0
    };
    // Aralık [0, 100] olduğu için dönüşüm kayıpsızdır.
    (clamped * 100.0).round() as u32
}

/// DDC/CI aralığını (`min..=max`) 0.0–1.0'a çevirir.
pub fn ddc_to_level(current: u32, min: u32, max: u32) -> f32 {
    if max <= min {
        return 0.0;
    }
    (current.clamp(min, max) - min) as f32 / (max - min) as f32
}

/// 0.0–1.0 → DDC/CI değeri.
pub fn level_to_ddc(level: f32, min: u32, max: u32) -> u32 {
    if max <= min {
        return min;
    }
    let l = if level.is_finite() {
        level.clamp(0.0, 1.0)
    } else {
        0.0
    };
    min + ((max - min) as f32 * l).round() as u32
}

/// Sıfır sonlu UTF-16 tampondan metin.
pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// `SYSTEM_POWER_STATUS` alanlarından güç durumu. 255 = bilinmiyor, bayrak 128 = pil yok,
/// bayrak 8 = şarj oluyor. Pil yüzdesi bilinmiyorsa `None` döner.
pub fn power_from_raw(ac_line: u8, battery_flag: u8, percent: u8) -> PowerState {
    let has_battery = battery_flag != 128 && battery_flag != 255;
    PowerState {
        has_battery,
        percent: (has_battery && percent <= 100).then_some(percent),
        charging: has_battery && (battery_flag & 8 != 0 || (ac_line == 1 && percent < 100)),
    }
}

/// Bağlı Bluetooth uç noktalarını cihaz adına göre sayar. Bir kulaklık hem klasik
/// hem BLE uç noktası olarak görünebilir; ad ilk kez görünür olunca "bağlandı",
/// son uç nokta gidince "ayrıldı" üretilir. `ready` olmadan (ilk numaralandırma)
/// olay üretilmez.
#[derive(Debug, Default)]
pub struct ConnectionTracker {
    endpoints: std::collections::HashMap<String, String>,
    names: std::collections::HashMap<String, usize>,
    pub ready: bool,
}

impl ConnectionTracker {
    pub fn add(&mut self, id: String, name: String) -> Option<cova_core::model::BluetoothEvent> {
        if name.trim().is_empty() || self.endpoints.contains_key(&id) {
            return None;
        }
        self.endpoints.insert(id, name.clone());
        let count = self.names.entry(name.clone()).or_insert(0);
        *count += 1;
        (*count == 1 && self.ready).then_some(cova_core::model::BluetoothEvent::Connected {
            name,
            battery: None,
        })
    }

    pub fn remove(&mut self, id: &str) -> Option<cova_core::model::BluetoothEvent> {
        let name = self.endpoints.remove(id)?;
        let count = self.names.get_mut(&name)?;
        *count = count.saturating_sub(1);
        if *count > 0 {
            return None;
        }
        self.names.remove(&name);
        self.ready
            .then_some(cova_core::model::BluetoothEvent::Disconnected { name })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_conversions() {
        assert_eq!(filetime_to_unix_ms(FILETIME_UNIX_OFFSET), 0);
        assert_eq!(
            filetime_to_unix_ms(FILETIME_UNIX_OFFSET + 15_000_000),
            1_500
        );
        assert_eq!(filetime_to_unix_ms(0), 0, "1970 öncesi 0'a sabitlenir");
        assert_eq!(ticks_to_ms(2_000_000), 200);
        assert_eq!(ticks_to_ms(-5), 0);
        assert_eq!(ms_to_ticks(1_500), 15_000_000);
    }

    #[test]
    fn status_mapping() {
        assert_eq!(playback_status(4), PlaybackStatus::Playing);
        assert_eq!(playback_status(5), PlaybackStatus::Paused);
        for raw in [0, 1, 2, 3, 99] {
            assert_eq!(playback_status(raw), PlaybackStatus::Stopped);
        }
    }

    #[test]
    fn timeline_is_extrapolated_only_while_playing() {
        assert_eq!(
            timeline_position(10_000, 1_000, 200_000, true, 4_000),
            13_000
        );
        assert_eq!(
            timeline_position(10_000, 1_000, 200_000, false, 4_000),
            10_000
        );
        assert_eq!(
            timeline_position(199_000, 1_000, 200_000, true, 9_000),
            200_000
        );
        assert_eq!(
            timeline_position(5_000, 0, 0, true, 9_000),
            5_000,
            "zaman yoksa olduğu gibi"
        );
    }

    #[test]
    fn app_names_from_aumid() {
        assert_eq!(app_name_from_aumid("Spotify.exe"), "Spotify");
        assert_eq!(
            app_name_from_aumid("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"),
            "Spotify"
        );
        assert_eq!(app_name_from_aumid("MSEdge"), "Edge");
        assert_eq!(app_name_from_aumid("Chrome"), "Chrome");
        assert_eq!(
            app_name_from_aumid("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"),
            "Medya Oynatıcı"
        );
        assert_eq!(app_name_from_aumid(r"C:\Tools\tidal.exe"), "Tidal");
        assert_eq!(app_name_from_aumid("  "), "");
    }

    #[test]
    fn consent_store_names() {
        assert_eq!(
            consent_app_name("C:#Program Files#Zoom#bin#Zoom.exe"),
            "Zoom"
        );
        assert_eq!(
            consent_app_name("Microsoft.WindowsCamera_8wekyb3d8bbwe"),
            "WindowsCamera"
        );
        assert_eq!(consent_app_name("MSTeams_8wekyb3d8bbwe"), "MSTeams");
        assert!(consent_in_use(133_000, 0));
        assert!(!consent_in_use(133_000, 134_000));
        assert!(!consent_in_use(0, 0));
        assert_eq!(
            normalize_app_list(vec![
                "zoom".into(),
                "Chrome".into(),
                "Zoom".into(),
                " ".into()
            ]),
            vec!["Chrome".to_string(), "zoom".to_string()]
        );
    }

    #[test]
    fn brightness_conversions() {
        assert_eq!(percent_to_level(50), 0.5);
        assert_eq!(percent_to_level(250), 1.0);
        assert_eq!(level_to_percent(0.333), 33);
        assert_eq!(level_to_percent(f32::NAN), 0);
        assert_eq!(ddc_to_level(50, 0, 100), 0.5);
        assert_eq!(ddc_to_level(5, 10, 10), 0.0);
        assert_eq!(level_to_ddc(0.5, 0, 200), 100);
        assert_eq!(level_to_ddc(2.0, 10, 20), 20);
    }

    #[test]
    fn wide_strings() {
        let w: Vec<u16> = "Zoom\0junk".encode_utf16().collect();
        assert_eq!(from_wide(&w), "Zoom");
        let w2: Vec<u16> = "ab".encode_utf16().collect();
        assert_eq!(from_wide(&w2), "ab");
    }
    #[test]
    fn power_status_decoding() {
        let desktop = power_from_raw(1, 128, 255);
        assert!(!desktop.has_battery);
        assert_eq!(desktop.percent, None);
        assert!(!desktop.charging);
        let charging = power_from_raw(1, 8, 55);
        assert!(charging.has_battery && charging.charging);
        assert_eq!(charging.percent, Some(55));
        let discharging = power_from_raw(0, 2, 18);
        assert!(discharging.has_battery && !discharging.charging);
        let full = power_from_raw(1, 1, 100);
        assert!(!full.charging);
        assert_eq!(power_from_raw(255, 255, 255).percent, None);
    }

    #[test]
    fn bluetooth_tracker_dedupes_endpoints() {
        use cova_core::model::BluetoothEvent;
        let mut t = ConnectionTracker::default();
        assert_eq!(
            t.add("a".into(), "Kulaklık".into()),
            None,
            "ilk numaralandırma sessiz"
        );
        t.ready = true;
        assert_eq!(
            t.add("b".into(), "Kulaklık".into()),
            None,
            "ikinci uç nokta"
        );
        assert_eq!(t.remove("a"), None);
        assert_eq!(
            t.remove("b"),
            Some(BluetoothEvent::Disconnected {
                name: "Kulaklık".into()
            })
        );
        assert_eq!(
            t.add("c".into(), "Fare".into()),
            Some(BluetoothEvent::Connected {
                name: "Fare".into(),
                battery: None
            })
        );
        assert_eq!(
            t.add("c".into(), "Fare".into()),
            None,
            "aynı uç nokta iki kez"
        );
        assert_eq!(t.add("d".into(), "  ".into()), None, "adsız");
        assert_eq!(t.remove("yok"), None);
    }
}
