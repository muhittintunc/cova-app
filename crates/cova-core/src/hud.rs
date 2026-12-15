//! Ses/parlaklık HUD'unun ne zaman gösterileceği (ARCHITECTURE.md §7.4, K4-b).
//!
//! Windows ses ve parlaklık değişimlerini kimin yaptığını söylemez. Cova kendi
//! yaptığı değişikliği (adadaki tekerlek, panel kaydırıcısı) önce [`HudGate::mark_local`]
//! ile işaretler; ardından gelen sistem olayı bu işarete bakılarak sınıflanır.
//!
//! - `HudMode::CovaOnly` (varsayılan): yalnızca Cova'dan gelen değişiklikler.
//!   Windows'un kendi göstergesi klavye tuşlarında zaten görünür; ikisi üst üste binmez.
//! - `HudMode::Always`: her değişiklik.
//! - `HudMode::Off`: hiçbiri.

use crate::model::{BrightnessState, HudEvent, HudKind, HudMode, VolumeState};

/// HUD'un ekranda kalma süresi (arayüz aynı değeri kullanır).
pub const HUD_MS: u64 = 1_500;
/// Bir sistem olayının Cova kaynaklı sayılması için işaretten sonra geçebilecek süre.
pub const LOCAL_WINDOW_MS: u64 = 600;
/// Bu kadar küçük farklar (yuvarlama, aynı değerin yeniden yayını) değişiklik sayılmaz.
const EPSILON: f32 = 0.004;

#[derive(Debug, Clone, Default)]
pub struct HudGate {
    mode: HudMode,
    local_volume_at: Option<u64>,
    local_brightness_at: Option<u64>,
    last_volume: Option<VolumeState>,
    last_brightness: Option<BrightnessState>,
}

impl HudGate {
    pub fn new(mode: HudMode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }

    pub fn mode(&self) -> HudMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: HudMode) {
        self.mode = mode;
    }

    /// Cova bu türde bir değişiklik yapmak üzere.
    pub fn mark_local(&mut self, kind: HudKind, now: u64) {
        match kind {
            HudKind::Volume => self.local_volume_at = Some(now),
            HudKind::Brightness => self.local_brightness_at = Some(now),
        }
    }

    fn is_local(at: Option<u64>, now: u64) -> bool {
        at.is_some_and(|t| now >= t && now - t <= LOCAL_WINDOW_MS)
    }

    fn allow(&self, local: bool) -> bool {
        match self.mode {
            HudMode::Off => false,
            HudMode::Always => true,
            HudMode::CovaOnly => local,
        }
    }

    /// Yeni ses durumu. İlk gözlem ve değişmeyen değerler HUD açmaz.
    pub fn on_volume(&mut self, v: VolumeState, now: u64) -> Option<HudEvent> {
        let prev = self.last_volume.replace(v);
        let prev = prev?;
        let changed = (prev.level - v.level).abs() > EPSILON || prev.muted != v.muted;
        if !changed || !self.allow(Self::is_local(self.local_volume_at, now)) {
            return None;
        }
        Some(HudEvent {
            kind: HudKind::Volume,
            level: v.level,
            muted: v.muted,
        })
    }

    /// Yeni parlaklık durumu. Monitör değişince ilk değer yeniden "ilk gözlem" sayılır.
    pub fn on_brightness(&mut self, b: BrightnessState, now: u64) -> Option<HudEvent> {
        let prev = self.last_brightness.replace(b.clone());
        let prev = prev.filter(|p| p.monitor == b.monitor)?;
        let changed = (prev.level - b.level).abs() > EPSILON;
        if !changed || !self.allow(Self::is_local(self.local_brightness_at, now)) {
            return None;
        }
        Some(HudEvent {
            kind: HudKind::Brightness,
            level: b.level,
            muted: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vol(level: f32, muted: bool) -> VolumeState {
        VolumeState { level, muted }
    }

    fn br(level: f32) -> BrightnessState {
        BrightnessState {
            monitor: "m1".into(),
            level,
        }
    }

    #[test]
    fn first_observation_never_shows() {
        let mut g = HudGate::new(HudMode::Always);
        assert_eq!(g.on_volume(vol(0.5, false), 0), None);
        assert_eq!(g.on_brightness(br(0.5), 0), None);
    }

    #[test]
    fn cova_only_needs_a_recent_local_mark() {
        let mut g = HudGate::new(HudMode::CovaOnly);
        g.on_volume(vol(0.5, false), 0);
        assert_eq!(
            g.on_volume(vol(0.6, false), 100),
            None,
            "dışarıdan gelen değişiklik"
        );
        g.mark_local(HudKind::Volume, 1_000);
        let e = g.on_volume(vol(0.7, false), 1_200);
        assert_eq!(e.map(|e| e.kind), Some(HudKind::Volume));
        assert_eq!(
            g.on_volume(vol(0.8, false), 1_000 + LOCAL_WINDOW_MS + 1),
            None
        );
        g.mark_local(HudKind::Volume, 5_000);
        assert_eq!(g.on_brightness(br(0.1), 5_000), None, "işaret türe özeldir");
    }

    #[test]
    fn always_and_off() {
        let mut g = HudGate::new(HudMode::Always);
        g.on_volume(vol(0.5, false), 0);
        assert!(
            g.on_volume(vol(0.5, true), 10).is_some(),
            "susturma da değişikliktir"
        );
        g.set_mode(HudMode::Off);
        g.mark_local(HudKind::Volume, 20);
        assert_eq!(g.on_volume(vol(0.1, true), 20), None);
        assert_eq!(g.mode(), HudMode::Off);
    }

    #[test]
    fn tiny_changes_and_monitor_switches_are_ignored() {
        let mut g = HudGate::new(HudMode::Always);
        g.on_volume(vol(0.5, false), 0);
        assert_eq!(g.on_volume(vol(0.502, false), 10), None);
        g.on_brightness(br(0.5), 0);
        let other = BrightnessState {
            monitor: "m2".into(),
            level: 0.9,
        };
        assert_eq!(
            g.on_brightness(other, 10),
            None,
            "yeni monitörün ilk değeri"
        );
        let e = g.on_brightness(
            BrightnessState {
                monitor: "m2".into(),
                level: 0.4,
            },
            20,
        );
        assert_eq!(e.map(|e| e.level), Some(0.4));
    }
}
