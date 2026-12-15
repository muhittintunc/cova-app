//! Tam ekran ve oyun modu politikası (ARCHITECTURE.md §7.4).
//!
//! Platform katmanı ön plan penceresini sınıflandırır ([`ForegroundState`]); bu modül
//! adanın o anda nasıl davranacağına karar verir. Gizlilik noktası (mikrofon/kamera)
//! hiçbir politikada bastırılmaz: arayüz `Hidden` durumunda yalnızca noktaları çizer.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Ön plan penceresinin tam ekran türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FullscreenKind {
    #[default]
    None,
    /// Pencere monitörü tamamen kaplıyor (video, kenarlıksız oyun).
    Borderless,
    /// Özel (exclusive) Direct3D tam ekran.
    ExclusiveD3D,
    /// Windows sunum modu.
    Presentation,
}

/// Ön plan penceresi hakkında politikanın ihtiyaç duyduğu her şey.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ForegroundState {
    /// Küçük harfli exe adı (ör. `valorant.exe`); okunamazsa boş.
    pub exe: String,
    pub kind: FullscreenKind,
    /// Pencere adanın bulunduğu monitörde mi.
    pub on_island_monitor: bool,
}

/// Kenarlıksız tam ekranda ne yapılacağı (ayar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum BorderlessMode {
    #[default]
    Hide,
    ClickThrough,
}

/// Adanın görünürlüğü.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum IslandVisibility {
    #[default]
    Visible,
    /// Görünür ama yarı saydam ve tıklamaları her zaman geçirir.
    ClickThrough,
    /// İçerik gizli; yalnızca etkinse gizlilik noktaları görünür.
    Hidden,
}

/// Görünürlüğün sebebi (tepside ve hata ayıklamada gösterilir).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum VisibilityReason {
    #[default]
    Normal,
    Fullscreen,
    Blacklist,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VisibilityState {
    pub state: IslandVisibility,
    pub reason: VisibilityReason,
}

/// Exe adını karşılaştırma biçimine getirir: küçük harf, yol ve boşluk yok.
pub fn normalize_exe(name: &str) -> String {
    let base = name
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(name)
        .trim()
        .to_lowercase();
    if base.is_empty() || base.ends_with(".exe") {
        base
    } else {
        format!("{base}.exe")
    }
}

/// Politika kararı.
pub fn decide(
    fg: &ForegroundState,
    borderless: BorderlessMode,
    blacklist: &[String],
) -> VisibilityState {
    let exe = normalize_exe(&fg.exe);
    if !exe.is_empty() && blacklist.iter().any(|b| normalize_exe(b) == exe) {
        return VisibilityState {
            state: IslandVisibility::Hidden,
            reason: VisibilityReason::Blacklist,
        };
    }
    if !fg.on_island_monitor {
        return VisibilityState::default();
    }
    let state = match fg.kind {
        FullscreenKind::None => return VisibilityState::default(),
        FullscreenKind::ExclusiveD3D | FullscreenKind::Presentation => IslandVisibility::Hidden,
        FullscreenKind::Borderless => match borderless {
            BorderlessMode::Hide => IslandVisibility::Hidden,
            BorderlessMode::ClickThrough => IslandVisibility::ClickThrough,
        },
    };
    VisibilityState {
        state,
        reason: VisibilityReason::Fullscreen,
    }
}

/// Bir pencerenin monitörü kaplayıp kaplamadığı (piksel; ±1 tolerans).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

pub fn covers_monitor(window: PixelRect, monitor: PixelRect) -> bool {
    window.left <= monitor.left + 1
        && window.top <= monitor.top + 1
        && window.right >= monitor.right - 1
        && window.bottom >= monitor.bottom - 1
}

/// Tam ekran sayılmaması gereken kabuk pencereleri (masaüstü, görev çubuğu, kilit ekranı).
pub fn is_shell_window(class_name: &str) -> bool {
    matches!(
        class_name,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Windows.UI.Core.CoreWindow"
            | "LockScreenControllerProxyWindow"
    )
}

/// `SHQueryUserNotificationState` sonucu ve pencere/monitör geometrisinden tür çıkarır.
/// `quns` değerleri Win32 sabitleriyle aynıdır (2 = BUSY, 3 = D3D, 4 = PRESENTATION).
pub fn classify(quns: i32, covers: bool, shell_window: bool) -> FullscreenKind {
    if shell_window {
        return FullscreenKind::None;
    }
    match quns {
        3 => FullscreenKind::ExclusiveD3D,
        4 => FullscreenKind::Presentation,
        _ if covers => FullscreenKind::Borderless,
        _ => FullscreenKind::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fg(exe: &str, kind: FullscreenKind, on: bool) -> ForegroundState {
        ForegroundState {
            exe: exe.into(),
            kind,
            on_island_monitor: on,
        }
    }

    #[test]
    fn exe_names_are_normalized() {
        assert_eq!(normalize_exe(r"C:\Games\Riot\VALORANT.exe"), "valorant.exe");
        assert_eq!(normalize_exe("  Zoom "), "zoom.exe");
        assert_eq!(normalize_exe(""), "");
    }

    #[test]
    fn exclusive_and_presentation_hide() {
        for kind in [FullscreenKind::ExclusiveD3D, FullscreenKind::Presentation] {
            let v = decide(
                &fg("game.exe", kind, true),
                BorderlessMode::ClickThrough,
                &[],
            );
            assert_eq!(v.state, IslandVisibility::Hidden);
            assert_eq!(v.reason, VisibilityReason::Fullscreen);
        }
    }

    #[test]
    fn borderless_follows_setting() {
        let f = fg("vlc.exe", FullscreenKind::Borderless, true);
        assert_eq!(
            decide(&f, BorderlessMode::Hide, &[]).state,
            IslandVisibility::Hidden
        );
        assert_eq!(
            decide(&f, BorderlessMode::ClickThrough, &[]).state,
            IslandVisibility::ClickThrough
        );
    }

    #[test]
    fn fullscreen_on_other_monitor_is_ignored() {
        let f = fg("game.exe", FullscreenKind::ExclusiveD3D, false);
        assert_eq!(
            decide(&f, BorderlessMode::Hide, &[]),
            VisibilityState::default()
        );
    }

    #[test]
    fn blacklist_hides_even_windowed_and_on_other_monitor() {
        let list = vec!["Valorant.EXE".to_string()];
        let v = decide(
            &fg("valorant.exe", FullscreenKind::None, false),
            BorderlessMode::Hide,
            &list,
        );
        assert_eq!(v.state, IslandVisibility::Hidden);
        assert_eq!(v.reason, VisibilityReason::Blacklist);
        let other = decide(
            &fg("notepad.exe", FullscreenKind::None, true),
            BorderlessMode::Hide,
            &list,
        );
        assert_eq!(other, VisibilityState::default());
    }

    #[test]
    fn classification_uses_quns_then_geometry() {
        assert_eq!(classify(3, false, false), FullscreenKind::ExclusiveD3D);
        assert_eq!(classify(4, false, false), FullscreenKind::Presentation);
        assert_eq!(classify(2, true, false), FullscreenKind::Borderless);
        assert_eq!(classify(5, true, false), FullscreenKind::Borderless);
        assert_eq!(classify(5, false, false), FullscreenKind::None);
        assert_eq!(classify(3, true, true), FullscreenKind::None);
        assert!(is_shell_window("WorkerW"));
        assert!(!is_shell_window("Chrome_WidgetWin_1"));
    }

    #[test]
    fn monitor_cover_check_has_tolerance() {
        let mon = PixelRect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        assert!(covers_monitor(
            PixelRect {
                left: -1,
                top: 0,
                right: 1921,
                bottom: 1080
            },
            mon
        ));
        assert!(covers_monitor(
            PixelRect {
                left: 1,
                top: 1,
                right: 1919,
                bottom: 1079
            },
            mon
        ));
        assert!(!covers_monitor(
            PixelRect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040
            },
            mon
        ));
    }
}
