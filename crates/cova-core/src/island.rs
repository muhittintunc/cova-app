//! Ada durum makinesi ve imleç/hit-test kararları (ARCHITECTURE.md §7.2–§7.3).
//!
//! Buradaki her şey saf fonksiyondur: zaman, imleç konumu ve tuş durumu dışarıdan
//! verilir. Böylece hem birim testleri hem de `tests/fixtures/island-transitions.json`
//! üzerinden TypeScript tarafıyla ortak tablo testleri yapılabilir.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::{GAZE_STEPS, Gaze, IslandMode, LogicalRect, PointerState};

/// Durum makinesine giren olaylar.
///
/// Gecikmeler (hover için 150 ms, ayrılma için 400 ms) arayüzde zamanlayıcıyla
/// uygulanır; makineye "yerleşmiş" olay olarak gelirler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum IslandEvent {
    /// Hakem çıktısında gösterilecek bir şey var.
    ContentAppeared,
    /// Hakem çıktısı boşaldı.
    ContentCleared,
    /// İmleç kapsülün üzerinde hover gecikmesi kadar kaldı.
    PointerSettledInside,
    /// İmleç ayrılma gecikmesi kadar dışarıda kaldı.
    PointerSettledOutside,
    /// Kapsüle tıklandı: Expanded'ı sabitle veya sabitlemeyi kaldır.
    Click,
    /// Escape veya tepsi komutu: Expanded'ı kapat.
    Dismiss,
    /// Sürüklenen bir öğe bırakma bölgesine geldi (dwell sonrası).
    DragEntered,
    /// Sürükleme bitti ya da bölgeden çıktı.
    DragLeft,
}

/// Durum makinesinin tüm durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IslandMachine {
    pub mode: IslandMode,
    pub has_content: bool,
    /// Tıkla açıldıysa imleç ayrılınca kapanmaz.
    pub pinned: bool,
    pub drag_active: bool,
}

impl Default for IslandMachine {
    fn default() -> Self {
        Self {
            mode: IslandMode::Idle,
            has_content: false,
            pinned: false,
            drag_active: false,
        }
    }
}

impl IslandMachine {
    fn resting_mode(has_content: bool) -> IslandMode {
        if has_content {
            IslandMode::Compact
        } else {
            IslandMode::Idle
        }
    }

    /// Bir olay uygulanmış yeni durumu döndürür.
    #[must_use]
    pub fn apply(self, event: IslandEvent) -> Self {
        let mut next = self;
        match event {
            IslandEvent::ContentAppeared => {
                next.has_content = true;
                if next.mode == IslandMode::Idle {
                    next.mode = IslandMode::Compact;
                }
            }
            IslandEvent::ContentCleared => {
                next.has_content = false;
                if next.mode == IslandMode::Compact {
                    next.mode = IslandMode::Idle;
                }
            }
            IslandEvent::PointerSettledInside => {
                next.mode = IslandMode::Expanded;
            }
            IslandEvent::PointerSettledOutside => {
                if next.mode == IslandMode::Expanded && !next.pinned && !next.drag_active {
                    next.mode = Self::resting_mode(next.has_content);
                }
            }
            IslandEvent::Click => {
                if next.mode == IslandMode::Expanded && next.pinned {
                    next.pinned = false;
                    next.mode = Self::resting_mode(next.has_content);
                } else {
                    next.pinned = true;
                    next.mode = IslandMode::Expanded;
                }
            }
            IslandEvent::Dismiss => {
                next.pinned = false;
                next.drag_active = false;
                next.mode = Self::resting_mode(next.has_content);
            }
            IslandEvent::DragEntered => {
                next.drag_active = true;
                next.mode = IslandMode::Expanded;
            }
            IslandEvent::DragLeft => {
                next.drag_active = false;
                if !next.pinned && next.mode == IslandMode::Expanded {
                    next.mode = Self::resting_mode(next.has_content);
                }
            }
        }
        next
    }
}

// ───────────────────────── Hit-test ve imleç döngüsü ─────────────────────────

/// Bırakma bölgesi için varsayılan bekleme süresi (onaylı ek, §7.2).
pub const DEFAULT_SHELF_DWELL_MS: u32 = 180;
pub const MIN_SHELF_DWELL_MS: u32 = 120;
pub const MAX_SHELF_DWELL_MS: u32 = 400;

/// Gözlerin imleci izlediği uzaklık (ağzın merkezinden, mantıksal px). 18 Aralık
/// 2026: gözler fareyi ekranın hemen her yerinde izler (eskiden 260 px).
pub const GAZE_RADIUS: f64 = 2000.0;
/// Bir bakış adımına karşılık gelen yatay ve dikey uzaklık (mantıksal px).
const GAZE_STEP_X: f64 = 70.0;
const GAZE_STEP_Y: f64 = 45.0;

/// İmlecin adanın merkezine göre yönünü kaba adımlara çevirir. İmleç
/// `GAZE_RADIUS`'tan uzaktaysa gözler ortaya döner (`None`).
pub fn gaze_toward(region: LogicalRect, x: f64, y: f64) -> Option<Gaze> {
    let cx = region.x + region.width / 2.0;
    let cy = region.y + region.height / 2.0;
    let (dx, dy) = (x - cx, y - cy);
    if !(dx.is_finite() && dy.is_finite()) || dx.hypot(dy) > GAZE_RADIUS {
        return None;
    }
    let step = |d: f64, unit: f64| -> i8 {
        let max = f64::from(GAZE_STEPS);
        #[allow(clippy::cast_possible_truncation)]
        let v = (d / unit).round().clamp(-max, max) as i8;
        v
    };
    Some(Gaze {
        x: step(dx, GAZE_STEP_X),
        y: step(dy, GAZE_STEP_Y),
    })
}

/// İmleç döngüsünün yoklama hızı.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PollRate {
    /// İmleç adadan uzakta: saniyede 4 kez.
    Far,
    /// İmleç adanın yakınında: ~60 Hz.
    Near,
}

impl PollRate {
    pub const fn interval_ms(self) -> u64 {
        match self {
            PollRate::Far => 250,
            PollRate::Near => 16,
        }
    }
}

/// Bir yoklama adımının girdisi. Koordinatlar pencereye göre mantıksal piksel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerSample {
    pub now_ms: u64,
    pub x: f64,
    pub y: f64,
    pub primary_down: bool,
}

/// Bir yoklama adımının çıktısı.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointerDecision {
    /// Pencere tıklamaları alttaki uygulamaya geçirmeli mi?
    pub click_through: bool,
    pub state: PointerState,
    pub next_poll: PollRate,
}

/// Hit-test ve sürükleme bekleme (dwell) mantığı.
#[derive(Debug, Clone)]
pub struct PointerTracker {
    region: Option<LogicalRect>,
    /// Sürükle-bırak bekleme bölgesi (pencereye göre mantıksal px). Üst kenarda
    /// pencerenin üst şeridi, alt kenarda mağara ağzının çevresi (`dock::drop_zone`).
    drop_zone: LogicalRect,
    near_margin: f64,
    dwell_ms: u32,
    drag_zone_entered_at: Option<u64>,
    /// Sol tuş, imleç bölgedeyken basıldıysa bu bir iç tıklamadır, sürükleme değil.
    press_started_inside: bool,
    was_down: bool,
    state: PointerState,
}

impl PointerTracker {
    pub fn new(drop_zone: LogicalRect, dwell_ms: u32) -> Self {
        Self {
            region: None,
            drop_zone,
            near_margin: 80.0,
            dwell_ms: dwell_ms.clamp(MIN_SHELF_DWELL_MS, MAX_SHELF_DWELL_MS),
            drag_zone_entered_at: None,
            press_started_inside: false,
            was_down: false,
            state: PointerState::default(),
        }
    }

    pub fn set_region(&mut self, region: LogicalRect) {
        if region.is_finite_and_positive() {
            self.region = Some(region);
        }
    }

    pub fn region(&self) -> Option<LogicalRect> {
        self.region
    }

    pub fn set_dwell_ms(&mut self, dwell_ms: u32) {
        self.dwell_ms = dwell_ms.clamp(MIN_SHELF_DWELL_MS, MAX_SHELF_DWELL_MS);
    }

    /// Ada taşındığında veya kenar değiştiğinde bırakma bölgesini günceller.
    pub fn set_drop_zone(&mut self, zone: LogicalRect) {
        if zone.is_finite_and_positive() {
            self.drop_zone = zone;
        }
    }

    pub fn drop_zone(&self) -> LogicalRect {
        self.drop_zone
    }

    pub fn state(&self) -> PointerState {
        self.state
    }

    /// Bir yoklama adımını işler.
    pub fn step(&mut self, s: PointerSample) -> PointerDecision {
        // Kapsülün kenarında titremeyi önlemek için 4 px tolerans.
        let inside = self
            .region
            .map(|r| r.inflate(4.0).contains(s.x, s.y))
            .unwrap_or(false);

        let pressed_now = s.primary_down && !self.was_down;
        if pressed_now {
            self.press_started_inside = inside;
        }
        if !s.primary_down {
            self.press_started_inside = false;
        }
        self.was_down = s.primary_down;

        let in_drop_zone = self.drop_zone.contains(s.x, s.y);
        let dragging_from_outside = s.primary_down && !self.press_started_inside;

        let drag_hover = if dragging_from_outside && in_drop_zone {
            let entered = *self.drag_zone_entered_at.get_or_insert(s.now_ms);
            s.now_ms.saturating_sub(entered) >= u64::from(self.dwell_ms)
        } else {
            self.drag_zone_entered_at = None;
            false
        };

        let gaze = self.region.and_then(|r| gaze_toward(r, s.x, s.y));
        self.state = PointerState {
            inside,
            drag_hover,
            gaze,
        };
        let near = self
            .region
            .map(|r| r.inflate(self.near_margin).contains(s.x, s.y))
            .unwrap_or(false)
            || in_drop_zone;

        PointerDecision {
            click_through: !(inside || drag_hover),
            state: self.state,
            next_poll: if near || s.primary_down {
                PollRate::Near
            } else {
                PollRate::Far
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Case {
        name: String,
        start: IslandMachine,
        events: Vec<IslandEvent>,
        expect: IslandMachine,
    }

    /// TypeScript tarafı aynı tabloyu `src/stores/island.test.ts` içinde koşar.
    #[test]
    fn shared_transition_table() {
        let raw = include_str!("../../../tests/fixtures/island-transitions.json");
        let cases: Vec<Case> = serde_json::from_str(raw).expect("fixture parses");
        assert!(cases.len() >= 10);
        for case in cases {
            let got = case.events.iter().fold(case.start, |m, e| m.apply(*e));
            assert_eq!(got, case.expect, "case: {}", case.name);
        }
    }

    fn tracker() -> PointerTracker {
        let mut t = PointerTracker::new(
            LogicalRect::new(0.0, 0.0, 760.0, 60.0),
            DEFAULT_SHELF_DWELL_MS,
        );
        t.set_region(LogicalRect::new(260.0, 8.0, 240.0, 36.0));
        t
    }

    fn sample(now_ms: u64, x: f64, y: f64, primary_down: bool) -> PointerSample {
        PointerSample {
            now_ms,
            x,
            y,
            primary_down,
        }
    }

    #[test]
    fn outside_region_is_click_through_and_far() {
        let mut t = tracker();
        let d = t.step(sample(0, 10.0, 400.0, false));
        assert!(d.click_through);
        assert!(!d.state.inside);
        assert_eq!(d.next_poll, PollRate::Far);
    }

    #[test]
    fn inside_region_captures_clicks_and_polls_fast() {
        let mut t = tracker();
        let d = t.step(sample(0, 300.0, 20.0, false));
        assert!(!d.click_through);
        assert!(d.state.inside);
        assert_eq!(d.next_poll, PollRate::Near);
    }

    #[test]
    fn drag_needs_dwell_before_opening_shelf() {
        let mut t = tracker();
        // Sürükleme adanın dışında başladı.
        t.step(sample(0, 50.0, 300.0, true));
        // Üst bölgeye girdi: henüz 180 ms dolmadı.
        let d = t.step(sample(100, 50.0, 30.0, true));
        assert!(!d.state.drag_hover);
        assert!(d.click_through);
        let d = t.step(sample(279, 60.0, 30.0, true));
        assert!(!d.state.drag_hover);
        let d = t.step(sample(280, 60.0, 30.0, true));
        assert!(d.state.drag_hover, "180 ms dolunca açılmalı");
        assert!(!d.click_through);
    }

    #[test]
    fn passing_through_drop_zone_quickly_does_not_open_shelf() {
        let mut t = tracker();
        t.step(sample(0, 50.0, 300.0, true));
        t.step(sample(10, 50.0, 30.0, true)); // bölgeye girdi
        t.step(sample(120, 50.0, 200.0, true)); // 110 ms sonra çıktı
        let d = t.step(sample(400, 50.0, 30.0, true)); // tekrar girdi, sayaç sıfırlandı
        assert!(!d.state.drag_hover);
    }

    #[test]
    fn press_inside_island_is_not_a_drag() {
        let mut t = tracker();
        t.step(sample(0, 300.0, 20.0, true));
        let d = t.step(sample(500, 300.0, 20.0, true));
        assert!(!d.state.drag_hover);
        assert!(d.state.inside);
    }

    #[test]
    fn dwell_is_clamped() {
        let mut t = PointerTracker::new(LogicalRect::new(0.0, 0.0, 760.0, 60.0), 5);
        t.step(sample(0, 50.0, 300.0, true));
        t.step(sample(1, 50.0, 30.0, true));
        let d = t.step(sample(60, 50.0, 30.0, true));
        assert!(!d.state.drag_hover, "en az 120 ms beklenmeli");
        let d = t.step(sample(121, 50.0, 30.0, true));
        assert!(d.state.drag_hover);
    }

    #[test]
    fn bottom_drop_zone_at_the_cave_mouth() {
        // Alt kenar: pencere 420 px, ada altta; bölge mağara ağzının çevresinde.
        let zone = crate::dock::drop_zone(crate::settings::DockEdge::Bottom, 380.0, 760.0, 420.0);
        let mut t = PointerTracker::new(zone, DEFAULT_SHELF_DWELL_MS);
        t.set_region(LogicalRect::new(326.0, 396.0, 108.0, 24.0));
        t.step(sample(0, 380.0, 100.0, true)); // sürükleme yukarıda başladı
        // Pencerenin üst şeridi artık bırakma bölgesi değil.
        let d = t.step(sample(10, 380.0, 20.0, true));
        let d2 = t.step(sample(400, 380.0, 20.0, true));
        assert!(!d.state.drag_hover && !d2.state.drag_hover);
        // Mağara ağzına inip 180 ms bekleyince açılır.
        t.step(sample(500, 380.0, 380.0, true));
        let d = t.step(sample(680, 382.0, 381.0, true));
        assert!(d.state.drag_hover);
        // Ağzın çok yanında (bölge dışında) açılmaz.
        let mut t = PointerTracker::new(zone, DEFAULT_SHELF_DWELL_MS);
        t.step(sample(0, 20.0, 100.0, true));
        t.step(sample(10, 20.0, 400.0, true));
        let d = t.step(sample(400, 20.0, 400.0, true));
        assert!(!d.state.drag_hover);
    }

    #[test]
    fn eyes_follow_the_cursor_across_the_screen() {
        let region = LogicalRect::new(348.0, 404.0, 64.0, 16.0); // merkez (380, 412)
        assert_eq!(gaze_toward(region, 380.0, 412.0), Some(Gaze { x: 0, y: 0 }));
        assert_eq!(gaze_toward(region, 450.0, 412.0), Some(Gaze { x: 1, y: 0 }));
        assert_eq!(
            gaze_toward(region, 200.0, 300.0),
            Some(Gaze { x: -2, y: -2 }),
            "adımlar sınırlanır"
        );
        // Ekranın öbür ucundaki imleç de izlenir (yön adımları sınırlı kalır).
        assert_eq!(
            gaze_toward(region, 1900.0, 412.0),
            Some(Gaze { x: 2, y: 0 }),
            "uzaktaki imleç de izlenir"
        );
        assert_eq!(
            gaze_toward(region, 380.0, -3000.0),
            None,
            "çok uzakta ortaya döner"
        );
        assert_eq!(gaze_toward(region, f64::NAN, 0.0), None);

        let mut t = tracker();
        let near = t.step(sample(0, 380.0, 60.0, false));
        assert_eq!(near.state.gaze, Some(Gaze { x: 0, y: 1 }));
        let mid = t.step(sample(10, 10.0, 400.0, false));
        assert_eq!(mid.state.gaze, Some(Gaze { x: -2, y: 2 }));
        let far = t.step(sample(20, -3000.0, 400.0, false));
        assert_eq!(far.state.gaze, None);
    }

    #[test]
    fn invalid_drop_zone_is_ignored() {
        let mut t = tracker();
        t.set_drop_zone(LogicalRect::new(0.0, 0.0, 0.0, 10.0));
        assert_eq!(t.drop_zone(), LogicalRect::new(0.0, 0.0, 760.0, 60.0));
    }

    #[test]
    fn invalid_region_is_ignored() {
        let mut t = tracker();
        t.set_region(LogicalRect::new(0.0, 0.0, f64::NAN, 10.0));
        assert_eq!(t.region(), Some(LogicalRect::new(260.0, 8.0, 240.0, 36.0)));
    }
}
