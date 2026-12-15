//! Albüm kapağından renk çıkarma (ARCHITECTURE.md §8.B "Kapak ve renk motoru").
//!
//! Girdi, küçültülmüş kapağın RGB pikselleridir (görsel çözme `cova-platform`'da yapılır).
//! Adımlar:
//! 1. **Medyan kesim (median cut):** renk uzayı, en geniş kanalı boyunca ortadan
//!    bölünen kutulara ayrılır; her kutunun ortalaması bir aday renktir.
//! 2. **Baskın renk:** en kalabalık kutu (neredeyse siyah/beyaz kutular ancak
//!    başka aday yoksa seçilir; aksi hâlde ışıma her kapakta gri olurdu).
//! 3. **Vurgu rengi:** baskın renkten yeterince uzak, doygunluk × kalabalık puanı
//!    en yüksek aday; yoksa baskın rengin tonu kaydırılır.
//! 4. **Kontrast düzeltme:** iki renk koyu ada zeminine karşı WCAG kontrast oranı
//!    hedefine ulaşana kadar açılır (ton korunur).

use crate::model::Palette;

/// Varsayılan palet (kapak yoksa veya okunamazsa). Arayüzdeki `tintFrom` ile aynıdır.
pub const FALLBACK_PRIMARY: Rgb = Rgb(0x6D, 0x5D, 0xFC);
pub const FALLBACK_SECONDARY: Rgb = Rgb(0x2D, 0xD4, 0xBF);

/// Adanın en koyu zemini (obsidian ve OLED temaları); kontrast buna göre ölçülür.
pub const ISLAND_BACKGROUND: Rgb = Rgb(0x0B, 0x0B, 0x0F);
/// Işıma (baskın renk) için en az kontrast oranı.
pub const MIN_PRIMARY_CONTRAST: f32 = 2.5;
/// Ekolayzır çubukları ve ilerleme çizgisi (vurgu rengi) için en az kontrast oranı.
pub const MIN_SECONDARY_CONTRAST: f32 = 4.5;

const MAX_BOXES: usize = 8;
/// Vurgu renginin baskın renkten en az bu kadar uzak olması istenir (RGB öklid).
const MIN_ACCENT_DISTANCE: f32 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.0, self.1, self.2)
    }

    fn channels(self) -> [u8; 3] {
        [self.0, self.1, self.2]
    }

    /// WCAG göreli parlaklık.
    pub fn luminance(self) -> f32 {
        fn lin(c: u8) -> f32 {
            let c = f32::from(c) / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * lin(self.0) + 0.7152 * lin(self.1) + 0.0722 * lin(self.2)
    }

    /// WCAG kontrast oranı (1..=21).
    pub fn contrast(self, other: Rgb) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        let (hi, lo) = if a > b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }

    fn distance(self, other: Rgb) -> f32 {
        let d = |a: u8, b: u8| f32::from(a) - f32::from(b);
        (d(self.0, other.0).powi(2) + d(self.1, other.1).powi(2) + d(self.2, other.2).powi(2))
            .sqrt()
    }

    /// HSL (ton 0..360, doygunluk ve açıklık 0..1).
    fn to_hsl(self) -> (f32, f32, f32) {
        let r = f32::from(self.0) / 255.0;
        let g = f32::from(self.1) / 255.0;
        let b = f32::from(self.2) / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let l = (max + min) / 2.0;
        let d = max - min;
        if d <= f32::EPSILON {
            return (0.0, 0.0, l);
        }
        let s = d / (1.0 - (2.0 * l - 1.0).abs());
        let h = if (max - r).abs() <= f32::EPSILON {
            60.0 * (((g - b) / d).rem_euclid(6.0))
        } else if (max - g).abs() <= f32::EPSILON {
            60.0 * ((b - r) / d + 2.0)
        } else {
            60.0 * ((r - g) / d + 4.0)
        };
        (h, s.clamp(0.0, 1.0), l)
    }

    fn from_hsl(h: f32, s: f32, l: f32) -> Rgb {
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let hp = h.rem_euclid(360.0) / 60.0;
        let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
        let (r, g, b) = match hp {
            v if v < 1.0 => (c, x, 0.0),
            v if v < 2.0 => (x, c, 0.0),
            v if v < 3.0 => (0.0, c, x),
            v if v < 4.0 => (0.0, x, c),
            v if v < 5.0 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = l - c / 2.0;
        let to = |v: f32| {
            let scaled = ((v + m).clamp(0.0, 1.0) * 255.0).round();
            // Aralık [0, 255] olduğu için dönüşüm kayıpsızdır.
            scaled as u8
        };
        Rgb(to(r), to(g), to(b))
    }

    fn saturation(self) -> f32 {
        self.to_hsl().1
    }

    /// Neredeyse siyah, beyaz veya gri mi (ışıma için anlamsız renkler).
    fn is_neutral(self) -> bool {
        let (_, s, l) = self.to_hsl();
        s < 0.15 || !(0.08..=0.92).contains(&l)
    }
}

/// Tek bir medyan kesim kutusu.
#[derive(Debug, Clone)]
struct ColorBox {
    pixels: Vec<[u8; 3]>,
}

impl ColorBox {
    fn range(&self, ch: usize) -> u8 {
        let (mut lo, mut hi) = (u8::MAX, u8::MIN);
        for p in &self.pixels {
            lo = lo.min(p[ch]);
            hi = hi.max(p[ch]);
        }
        hi.saturating_sub(lo)
    }

    fn widest_channel(&self) -> (usize, u8) {
        (0..3)
            .map(|ch| (ch, self.range(ch)))
            .max_by_key(|&(_, r)| r)
            .unwrap_or((0, 0))
    }

    fn average(&self) -> Rgb {
        let n = self.pixels.len().max(1) as u64;
        let mut sum = [0u64; 3];
        for p in &self.pixels {
            for (s, c) in sum.iter_mut().zip(p) {
                *s += u64::from(*c);
            }
        }
        let avg = |s: u64| u8::try_from(s / n).unwrap_or(u8::MAX);
        Rgb(avg(sum[0]), avg(sum[1]), avg(sum[2]))
    }

    fn split(mut self) -> (ColorBox, ColorBox) {
        let (ch, _) = self.widest_channel();
        self.pixels.sort_unstable_by_key(|p| p[ch]);
        // Aynı kanal değerine sahip pikseller aynı kutuda kalır; böylece tek renkli
        // bir bölge iki kutuya bölünüp aynı rengi iki kez aday yapmaz.
        let median = self.pixels[self.pixels.len() / 2][ch];
        let mut cut = self.pixels.partition_point(|p| p[ch] < median);
        if cut == 0 {
            cut = self.pixels.partition_point(|p| p[ch] <= median);
        }
        let upper = self.pixels.split_off(cut);
        (self, ColorBox { pixels: upper })
    }
}

/// Bir aday renk ve kapsadığı piksel sayısı.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swatch {
    pub color: Rgb,
    pub population: usize,
}

/// Medyan kesim ile en fazla `max_boxes` aday renk üretir (kalabalıktan seyreğe).
pub fn median_cut(pixels: &[[u8; 3]], max_boxes: usize) -> Vec<Swatch> {
    if pixels.is_empty() || max_boxes == 0 {
        return Vec::new();
    }
    let mut boxes = vec![ColorBox {
        pixels: pixels.to_vec(),
    }];
    while boxes.len() < max_boxes {
        // Bölünecek kutu: (en geniş kanal aralığı × piksel sayısı) en büyük olan.
        let Some((idx, score)) = boxes
            .iter()
            .enumerate()
            .map(|(i, b)| (i, u64::from(b.widest_channel().1) * b.pixels.len() as u64))
            .max_by_key(|&(_, s)| s)
        else {
            break;
        };
        if score == 0 || boxes[idx].pixels.len() < 2 {
            break;
        }
        let target = boxes.swap_remove(idx);
        let (a, b) = target.split();
        boxes.push(a);
        boxes.push(b);
    }
    let mut swatches: Vec<Swatch> = boxes
        .iter()
        .filter(|b| !b.pixels.is_empty())
        .map(|b| Swatch {
            color: b.average(),
            population: b.pixels.len(),
        })
        .collect();
    swatches.sort_by_key(|s| std::cmp::Reverse(s.population));
    swatches
}

/// Rengi tonunu koruyarak zemine karşı `min_ratio` kontrasta ulaşana dek açar.
pub fn ensure_contrast(color: Rgb, background: Rgb, min_ratio: f32) -> Rgb {
    if color.contrast(background) >= min_ratio {
        return color;
    }
    let (h, s, mut l) = color.to_hsl();
    let mut out = color;
    for _ in 0..40 {
        l = (l + 0.025).min(1.0);
        out = Rgb::from_hsl(h, s, l);
        if out.contrast(background) >= min_ratio || l >= 1.0 {
            break;
        }
    }
    out
}

/// Kapağın piksellerinden ada paletini üretir. Piksel yoksa varsayılan palet döner.
pub fn extract_palette(pixels: &[[u8; 3]]) -> (Rgb, Rgb) {
    let swatches = median_cut(pixels, MAX_BOXES);
    let Some(first) = swatches.first() else {
        return (FALLBACK_PRIMARY, FALLBACK_SECONDARY);
    };

    let primary = swatches
        .iter()
        .find(|s| !s.color.is_neutral())
        .unwrap_or(first)
        .color;

    let accent = swatches
        .iter()
        .filter(|s| s.color != primary && s.color.distance(primary) >= MIN_ACCENT_DISTANCE)
        .filter(|s| !s.color.is_neutral())
        .max_by(|a, b| {
            let score = |s: &Swatch| s.color.saturation() * (s.population as f32).sqrt();
            score(a).total_cmp(&score(b))
        })
        .map(|s| s.color)
        .unwrap_or_else(|| {
            // Tek renkli kapak: baskın rengin tonu 35° kaydırılıp doygunlaştırılır.
            let (h, s, l) = primary.to_hsl();
            Rgb::from_hsl(h + 35.0, (s + 0.25).min(0.9), l.clamp(0.45, 0.65))
        });

    (
        ensure_contrast(primary, ISLAND_BACKGROUND, MIN_PRIMARY_CONTRAST),
        ensure_contrast(accent, ISLAND_BACKGROUND, MIN_SECONDARY_CONTRAST),
    )
}

/// `extract_palette` sonucunu IPC tipine çevirir.
pub fn palette_from_pixels(pixels: &[[u8; 3]]) -> Palette {
    let (primary, secondary) = extract_palette(pixels);
    Palette {
        primary: primary.hex(),
        secondary: secondary.hex(),
    }
}

/// Kapak olmadığında kullanılan palet.
pub fn fallback_palette() -> Palette {
    Palette {
        primary: FALLBACK_PRIMARY.hex(),
        secondary: FALLBACK_SECONDARY.hex(),
    }
}

/// `#RRGGBB` metnini çözer.
pub fn parse_hex(s: &str) -> Option<Rgb> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
    Some(Rgb(byte(0)?, byte(2)?, byte(4)?))
}

impl From<Rgb> for [u8; 3] {
    fn from(c: Rgb) -> Self {
        c.channels()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(color: [u8; 3], n: usize) -> Vec<[u8; 3]> {
        vec![color; n]
    }

    #[test]
    fn empty_input_gives_fallback() {
        assert_eq!(extract_palette(&[]), (FALLBACK_PRIMARY, FALLBACK_SECONDARY));
        assert_eq!(fallback_palette().primary, "#6D5DFC");
    }

    #[test]
    fn median_cut_separates_distinct_colors() {
        let mut px = fill([200, 30, 30], 600);
        px.extend(fill([30, 60, 200], 300));
        px.extend(fill([20, 180, 60], 100));
        let s = median_cut(&px, 8);
        assert_eq!(s.len(), 3, "aynı renkli kutular daha fazla bölünmez");
        assert_eq!(s[0].color, Rgb(200, 30, 30));
        assert_eq!(s[0].population, 600);
        assert_eq!(s.iter().map(|s| s.population).sum::<usize>(), 1000);
    }

    #[test]
    fn dominant_skips_neutral_background() {
        // Kapağın çoğu siyah zemin; asıl renk kırmızı.
        let mut px = fill([5, 5, 5], 800);
        px.extend(fill([210, 40, 40], 150));
        px.extend(fill([40, 90, 220], 50));
        let (primary, secondary) = extract_palette(&px);
        let (h, _, _) = primary.to_hsl();
        assert!(
            !(20.0..=340.0).contains(&h),
            "kırmızı ton bekleniyordu: {h}"
        );
        let (h2, _, _) = secondary.to_hsl();
        assert!(
            (200.0..=240.0).contains(&h2),
            "mavi vurgu bekleniyordu: {h2}"
        );
    }

    #[test]
    fn single_color_cover_gets_shifted_accent() {
        let px = fill([180, 120, 30], 500);
        let (primary, secondary) = extract_palette(&px);
        assert!(primary.distance(secondary) > 30.0);
    }

    #[test]
    fn contrast_is_raised_on_dark_colors() {
        let dark = Rgb(40, 10, 10);
        assert!(dark.contrast(ISLAND_BACKGROUND) < MIN_SECONDARY_CONTRAST);
        let fixed = ensure_contrast(dark, ISLAND_BACKGROUND, MIN_SECONDARY_CONTRAST);
        assert!(fixed.contrast(ISLAND_BACKGROUND) >= MIN_SECONDARY_CONTRAST);
        let (h0, _, _) = Rgb(200, 50, 50).to_hsl();
        let (h1, _, _) = fixed.to_hsl();
        assert!((h0 - h1).abs() < 8.0, "ton korunmalı: {h0} → {h1}");
        // Zaten yeterli renk değişmez.
        let bright = Rgb(250, 220, 90);
        assert_eq!(ensure_contrast(bright, ISLAND_BACKGROUND, 4.5), bright);
    }

    #[test]
    fn every_extracted_palette_meets_contrast_targets() {
        let covers: [&[[u8; 3]]; 4] = [
            &[[1, 1, 1], [2, 2, 2], [3, 3, 3]],
            &[[255, 255, 255], [250, 250, 250]],
            &[[20, 0, 60], [0, 30, 10], [60, 0, 0]],
            &[[120, 200, 255], [255, 120, 0]],
        ];
        for px in covers {
            let (p, s) = extract_palette(px);
            assert!(
                p.contrast(ISLAND_BACKGROUND) >= MIN_PRIMARY_CONTRAST,
                "{p:?}"
            );
            assert!(
                s.contrast(ISLAND_BACKGROUND) >= MIN_SECONDARY_CONTRAST,
                "{s:?}"
            );
        }
    }

    #[test]
    fn hsl_round_trip_and_hex() {
        for c in [
            Rgb(255, 0, 0),
            Rgb(12, 200, 99),
            Rgb(128, 128, 128),
            Rgb(7, 7, 250),
        ] {
            let (h, s, l) = c.to_hsl();
            let back = Rgb::from_hsl(h, s, l);
            assert!(c.distance(back) < 2.5, "{c:?} → {back:?}");
        }
        assert_eq!(Rgb(0x0B, 0xA0, 0xFF).hex(), "#0BA0FF");
        assert_eq!(parse_hex("#0BA0FF"), Some(Rgb(0x0B, 0xA0, 0xFF)));
        assert_eq!(parse_hex("0BA0FF"), None);
        assert_eq!(parse_hex("#XYZ123"), None);
    }
}
