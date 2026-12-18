//! Ada penceresinin ekran kenarındaki yerleşimi (16 Aralık 2026 tasarım güncellemesi).
//!
//! Ada artık varsayılan olarak ekranın altında, görev çubuğunun hemen üstünde durur
//! ("koy / küçük mağara" konsepti) ve kenar boyunca sola-sağa taşınabilir. Bu modül
//! saf geometridir: monitörün çalışma alanı (`work_area`, fiziksel piksel), ölçek ve
//! ayarlar girer; pencerenin fiziksel konumu ile adanın pencere içindeki yatay
//! merkezi çıkar. Tauri'ye bağlı değildir ve her yerde test edilir.
//!
//! Kavramlar:
//! - **Yatay konum** (`horizontal_offset`, 0..=1): 0 sol, 0,5 orta, 1 sağ. Uçlarda
//!   ada (bekleme genişliğinde) çalışma alanının kenarına `EDGE_PAD` kadar yaklaşır.
//! - **Pencere**: sabit boyutlu ve saydamdır; ada adanın merkezi, mümkün olduğunca
//!   pencerenin ortasına gelecek biçimde yerleşir, ama pencere çalışma alanından
//!   taşmaz. Bu yüzden kenara yakın konumlarda ada pencere içinde ortadan kayar;
//!   arayüz bu kaymayı `anchor_x` ile öğrenir.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::LogicalRect;
use crate::settings::DockEdge;

/// Bekleme hâlindeki adanın yarı genişliği (mantıksal px). Arayüzdeki
/// `SHAPES.idle.width` ile aynı tutulmalıdır (`src/lib/motion.ts`). 16 Aralık 2026
/// "kenardan bakan yaratık" tasarımı; 18 Aralık 2026'dan beri boştaki ada 56×28
/// px'lik tam yarım daire bir "mağara ağzı"dır.
pub const IDLE_HALF_WIDTH: f64 = 28.0;
/// Uçlarda adanın çalışma alanı kenarına bıraktığı boşluk (mantıksal px).
pub const EDGE_PAD: f64 = 12.0;
/// Sol, orta ve sağ mıknatıs noktaları.
pub const SNAP_POINTS: [f32; 3] = [0.0, 0.5, 1.0];
/// Bir mıknatıs noktasına bu kadar (oran) yaklaşınca konum o noktaya oturur.
pub const SNAP_THRESHOLD: f32 = 0.035;
/// Üst kenarda kapsülün pencere üstüne uzaklığı (gölge payı); `top_margin_px`
/// ayarından düşülür ki eski üst yerleşim birebir korunsun.
pub const TOP_SHADOW_PAD: f64 = 8.0;
/// Üst kenarda sürükle-bırak bölgesinin yüksekliği (eski davranış).
pub const TOP_DROP_ZONE_HEIGHT: f64 = 56.0;
/// Alt kenarda mağara ağzının çevresindeki bırakma bölgesi (mantıksal px).
pub const BOTTOM_DROP_ZONE_WIDTH: f64 = 360.0;
pub const BOTTOM_DROP_ZONE_HEIGHT: f64 = 64.0;

/// Fiziksel piksel cinsinden dikdörtgen (monitörün çalışma alanı).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Yerleşim girdisi.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockInput {
    pub work_area: PhysRect,
    pub scale: f64,
    /// Pencerenin mantıksal boyutu.
    pub window_width: f64,
    pub window_height: f64,
    pub edge: DockEdge,
    pub horizontal_offset: f32,
    pub top_margin_px: u16,
}

/// Arayüze bildirilen yerleşim: hangi kenar ve adanın pencere içindeki yatay merkezi.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IslandPlacement {
    pub edge: DockEdge,
    /// Adanın merkezinin pencere içindeki x'i (mantıksal px, ölçeklenmiş pencere).
    pub anchor_x: f64,
    /// O anda sürükleniyor mu? (arayüz tutamacı vurgular, yay animasyonunu kısar)
    pub dragging: bool,
}

/// Yerleşim çıktısı.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockLayout {
    /// Pencerenin sol üst köşesi (fiziksel px).
    pub window_x: i32,
    pub window_y: i32,
    /// Adanın merkezinin pencere içindeki x'i (mantıksal px).
    pub anchor_x: f64,
    /// Sürükle-bırak bekleme bölgesi (pencereye göre mantıksal px).
    pub drop_zone: LogicalRect,
}

fn sane_scale(scale: f64) -> f64 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

fn clamp_or_mid(v: f64, lo: f64, hi: f64) -> f64 {
    if hi < lo {
        (lo + hi) / 2.0
    } else {
        v.clamp(lo, hi)
    }
}

/// Oranı 0..=1 aralığına çeker; sayı değilse ortayı döndürür.
pub fn clamp_offset(offset: f32) -> f32 {
    if offset.is_finite() {
        offset.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

/// Mıknatıs: sol, orta ve sağ noktalara yakın konumu o noktaya oturtur; arada
/// serbest bırakılan konum olduğu gibi kalır.
pub fn snap_offset(offset: f32) -> f32 {
    let o = clamp_offset(offset);
    SNAP_POINTS
        .iter()
        .copied()
        .find(|p| (o - p).abs() <= SNAP_THRESHOLD)
        .unwrap_or(o)
}

/// Çalışma alanının mantıksal genişliği.
fn area_width(input: &DockInput) -> f64 {
    f64::from(input.work_area.width) / sane_scale(input.scale)
}

/// Adanın merkezinin çalışma alanına göre mantıksal x'i.
pub fn island_center(area_width: f64, offset: f32) -> f64 {
    let lo = EDGE_PAD + IDLE_HALF_WIDTH;
    let span = area_width - 2.0 * lo;
    if span <= 0.0 {
        return area_width / 2.0;
    }
    lo + f64::from(clamp_offset(offset)) * span
}

/// Çalışma alanına göre mantıksal merkezden orana (ters işlem).
pub fn offset_for_center(area_width: f64, center: f64) -> f32 {
    let lo = EDGE_PAD + IDLE_HALF_WIDTH;
    let span = area_width - 2.0 * lo;
    if span <= 0.0 || !center.is_finite() {
        return 0.5;
    }
    #[allow(clippy::cast_possible_truncation)]
    let r = ((center - lo) / span) as f32;
    clamp_offset(r)
}

/// Sürükle-bırak bekleme bölgesi. Üst kenarda eski davranış (pencerenin üst şeridi);
/// alt kenarda mağara ağzının çevresi.
pub fn drop_zone(
    edge: DockEdge,
    anchor_x: f64,
    window_width: f64,
    window_height: f64,
) -> LogicalRect {
    match edge {
        DockEdge::Top => LogicalRect::new(0.0, 0.0, window_width, TOP_DROP_ZONE_HEIGHT),
        DockEdge::Bottom => {
            let w = BOTTOM_DROP_ZONE_WIDTH.min(window_width);
            let x = clamp_or_mid(anchor_x - w / 2.0, 0.0, window_width - w);
            let h = BOTTOM_DROP_ZONE_HEIGHT.min(window_height);
            LogicalRect::new(x, window_height - h, w, h)
        }
    }
}

/// Pencerenin konumunu ve adanın pencere içindeki merkezini hesaplar.
pub fn layout(input: &DockInput) -> DockLayout {
    let scale = sane_scale(input.scale);
    let wa = input.work_area;
    let area_w = area_width(input);
    let area_h = f64::from(wa.height) / scale;
    let win_w = input.window_width;
    let win_h = input.window_height;

    let center = island_center(area_w, input.horizontal_offset);
    let window_left = clamp_or_mid(center - win_w / 2.0, 0.0, area_w - win_w);
    let anchor_x = center - window_left;

    let window_top = match input.edge {
        DockEdge::Bottom => area_h - win_h,
        DockEdge::Top => (f64::from(input.top_margin_px) - TOP_SHADOW_PAD).max(0.0),
    };

    let to_px = |v: f64| -> i32 {
        #[allow(clippy::cast_possible_truncation)]
        let px = (v * scale).round() as i32;
        px
    };
    let window_x = wa.x.saturating_add(to_px(window_left));
    let window_y = match input.edge {
        // Pencerenin alt kenarı çalışma alanının alt kenarına tam oturur: önce alt
        // sınır hesaplanır, sonra fiziksel yükseklik düşülür (yuvarlama payı yok).
        DockEdge::Bottom => {
            let bottom =
                wa.y.saturating_add(i32::try_from(wa.height).unwrap_or(i32::MAX));
            bottom.saturating_sub(to_px(win_h))
        }
        DockEdge::Top => wa.y.saturating_add(to_px(window_top)),
    };

    DockLayout {
        window_x,
        window_y,
        anchor_x,
        drop_zone: drop_zone(input.edge, anchor_x, win_w, win_h),
    }
}

/// Sürüklemede imlecin fiziksel x'inden yeni yatay konumu bulur. `grab_dx`, sürükleme
/// başladığında imleç ile ada merkezi arasındaki mantıksal farktır; böylece ada
/// imlecin altında zıplamaz. Mıknatıs uygulanır.
pub fn offset_from_cursor(work_area: PhysRect, scale: f64, cursor_x: f64, grab_dx: f64) -> f32 {
    let scale = sane_scale(scale);
    let area_w = f64::from(work_area.width) / scale;
    let center = (cursor_x - f64::from(work_area.x)) / scale - grab_dx;
    snap_offset(offset_for_center(area_w, center))
}

/// Sürükleme başlangıcında imleç ile ada merkezi arasındaki mantıksal fark.
pub fn grab_offset(work_area: PhysRect, scale: f64, cursor_x: f64, offset: f32) -> f64 {
    let scale = sane_scale(scale);
    let area_w = f64::from(work_area.width) / scale;
    let cursor = (cursor_x - f64::from(work_area.x)) / scale;
    let d = cursor - island_center(area_w, offset);
    // Tutamak adanın üstündedir; aşırı bir fark (yanlış ölçüm) sıfırlanır.
    if d.is_finite() && d.abs() <= 400.0 {
        d
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1920×1080, 48 px görev çubuğu altta.
    const FHD: PhysRect = PhysRect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1032,
    };

    fn input(edge: DockEdge, offset: f32) -> DockInput {
        DockInput {
            work_area: FHD,
            scale: 1.0,
            window_width: 760.0,
            window_height: 420.0,
            edge,
            horizontal_offset: offset,
            top_margin_px: 8,
        }
    }

    #[test]
    fn bottom_dock_sits_exactly_on_work_area_bottom() {
        let l = layout(&input(DockEdge::Bottom, 0.5));
        assert_eq!(
            l.window_y + 420,
            1032,
            "pencerenin altı görev çubuğunun üstünde"
        );
        assert_eq!(l.window_x, (1920 - 760) / 2);
        assert!((l.anchor_x - 380.0).abs() < 1e-9);
    }

    #[test]
    fn bottom_dock_respects_dpi_and_offset_monitor() {
        // İkinci monitör: solda, 150 % ölçek, görev çubuğu 60 px.
        let wa = PhysRect {
            x: -2560,
            y: 200,
            width: 2560,
            height: 1380,
        };
        let l = layout(&DockInput {
            work_area: wa,
            scale: 1.5,
            ..input(DockEdge::Bottom, 0.5)
        });
        assert_eq!(l.window_y + 630, 200 + 1380);
        assert_eq!(
            l.window_x,
            -2560 + ((2560.0 / 1.5 / 2.0 - 380.0) * 1.5_f64).round() as i32
        );
    }

    #[test]
    fn top_dock_keeps_old_behaviour() {
        let l = layout(&input(DockEdge::Top, 0.5));
        assert_eq!(l.window_y, 0, "8 px üst boşluk - 8 px gölge payı");
        let l = layout(&DockInput {
            top_margin_px: 20,
            ..input(DockEdge::Top, 0.5)
        });
        assert_eq!(l.window_y, 12);
        assert_eq!(
            l.drop_zone,
            LogicalRect::new(0.0, 0.0, 760.0, TOP_DROP_ZONE_HEIGHT)
        );
    }

    #[test]
    fn left_and_right_keep_window_on_screen_and_shift_the_anchor() {
        let left = layout(&input(DockEdge::Bottom, 0.0));
        assert_eq!(left.window_x, 0);
        assert!((left.anchor_x - (EDGE_PAD + IDLE_HALF_WIDTH)).abs() < 1e-9);
        let right = layout(&input(DockEdge::Bottom, 1.0));
        assert_eq!(right.window_x, 1920 - 760);
        assert!((right.anchor_x - (760.0 - EDGE_PAD - IDLE_HALF_WIDTH)).abs() < 1e-9);
    }

    #[test]
    fn bottom_drop_zone_follows_the_cave_mouth() {
        let l = layout(&input(DockEdge::Bottom, 0.0));
        assert_eq!(l.drop_zone.x, 0.0, "pencereye sığacak biçimde kırpılır");
        assert_eq!(l.drop_zone.y, 420.0 - BOTTOM_DROP_ZONE_HEIGHT);
        let mid = layout(&input(DockEdge::Bottom, 0.5));
        assert!((mid.drop_zone.x - (380.0 - BOTTOM_DROP_ZONE_WIDTH / 2.0)).abs() < 1e-9);
        assert!(mid.drop_zone.contains(380.0, 410.0));
        assert!(!mid.drop_zone.contains(380.0, 100.0));
    }

    #[test]
    fn snap_magnets_and_free_positions() {
        assert_eq!(snap_offset(0.02), 0.0);
        assert_eq!(snap_offset(0.47), 0.5);
        assert_eq!(snap_offset(0.98), 1.0);
        assert_eq!(snap_offset(0.3), 0.3, "ara nokta serbest");
        assert_eq!(snap_offset(f32::NAN), 0.5);
        assert_eq!(snap_offset(-3.0), 0.0);
    }

    #[test]
    fn cursor_round_trip_without_jump() {
        let start = 0.3_f32;
        let center = island_center(1920.0, start);
        // Tutamak merkezden 10 px sağda yakalandı.
        let grab = grab_offset(FHD, 1.0, center + 10.0, start);
        assert!((grab - 10.0).abs() < 1e-6);
        let same = offset_from_cursor(FHD, 1.0, center + 10.0, grab);
        assert!(
            (same - start).abs() < 1e-5,
            "imleç kıpırdamadan konum değişmez"
        );
        let moved = offset_from_cursor(FHD, 1.0, center + 10.0 + 200.0, grab);
        assert!(moved > start);
        assert_eq!(offset_from_cursor(FHD, 1.0, 5000.0, 0.0), 1.0);
        assert_eq!(offset_from_cursor(FHD, 1.0, -50.0, 0.0), 0.0);
    }

    #[test]
    fn tiny_work_area_does_not_panic() {
        let l = layout(&DockInput {
            work_area: PhysRect {
                x: 0,
                y: 0,
                width: 400,
                height: 300,
            },
            ..input(DockEdge::Bottom, 1.0)
        });
        assert_eq!(l.window_y + 420, 300);
        assert!(l.anchor_x.is_finite());
        let bad = layout(&DockInput {
            scale: 0.0,
            horizontal_offset: f32::NAN,
            ..input(DockEdge::Bottom, 0.5)
        });
        assert!(bad.anchor_x.is_finite());
    }
}
