//! Albüm kapağı önbelleği ve renk çıkarma (ARCHITECTURE.md §8.B).
//!
//! Kaynak (SMTC küçük resmi) ham bayt olarak gelir. Görsel 256 px'e küçültülür,
//! PNG olarak `<önbellek>/<özet>.png` dosyasına atomik yazılır ve küçültülmüş
//! piksellerden `cova_core::palette` ile baskın + vurgu rengi çıkarılır.
//! Arayüze yalnızca dosya yolu ve palet gider; büyük görsel IPC'den geçmez.
//!
//! Bu modül platformdan bağımsızdır ve Linux'ta test edilir.

use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use cova_core::model::Palette;
use cova_core::palette::palette_from_pixels;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, RgbImage};

use crate::error::PlatformError;

/// Önbellekteki kapakların kenar uzunluğu (piksel).
pub const ARTWORK_SIZE: u32 = 256;
/// Önbellekte tutulan en fazla kapak; aşılınca en eski dosyalar silinir.
pub const MAX_CACHED: usize = 200;
/// Kabul edilen en büyük kaynak (kötü niyetli veya bozuk akışlara karşı).
pub const MAX_SOURCE_BYTES: usize = 16 * 1024 * 1024;

/// Önbelleğe alınmış bir kapak.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedArtwork {
    pub path: PathBuf,
    pub palette: Palette,
}

/// Kapak önbelleği. Windows'ta kök `%LOCALAPPDATA%\Cova\cache\artwork`.
#[derive(Debug, Clone)]
pub struct ArtworkCache {
    dir: PathBuf,
}

/// FNV-1a 64 bit özet; aynı kapak tekrar gelince yeniden kodlamamak için.
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn io_err(context: &str, e: impl std::fmt::Display) -> PlatformError {
    PlatformError::Os(format!("{context}: {e}"))
}

fn pixels_of(img: &RgbImage) -> Vec<[u8; 3]> {
    img.pixels().map(|p| p.0).collect()
}

impl ArtworkCache {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Platformun varsayılan önbellek dizini: Windows'ta `%LOCALAPPDATA%\Cova\cache\artwork`,
    /// diğerlerinde `$XDG_CACHE_HOME/cova/artwork` (yoksa geçici dizin).
    pub fn default_dir() -> PathBuf {
        if cfg!(target_os = "windows")
            && let Some(local) = std::env::var_os("LOCALAPPDATA")
        {
            return PathBuf::from(local)
                .join("Cova")
                .join("cache")
                .join("artwork");
        }
        if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME") {
            return PathBuf::from(xdg).join("cova").join("artwork");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".cache")
                .join("cova")
                .join("artwork");
        }
        std::env::temp_dir().join("cova").join("artwork")
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Ham görsel baytlarını önbelleğe alır ve paleti döndürür.
    pub fn store(&self, source: &[u8]) -> Result<CachedArtwork, PlatformError> {
        if source.is_empty() {
            return Err(PlatformError::InvalidArgument("boş kapak verisi".into()));
        }
        if source.len() > MAX_SOURCE_BYTES {
            return Err(PlatformError::InvalidArgument(format!(
                "kapak çok büyük: {} bayt",
                source.len()
            )));
        }
        let path = self.dir.join(format!("{:016x}.png", fnv1a(source)));

        // Önbellekte varsa küçük dosyadan palet çıkarmak yeterlidir.
        if path.is_file()
            && let Ok(small) = image::open(&path)
        {
            let rgb = small.to_rgb8();
            // Erişim zamanını yenile ki temizlikte en son kullanılanlar kalsın.
            if let Ok(f) = fs::File::options().append(true).open(&path) {
                let _ = f.set_modified(SystemTime::now());
            }
            return Ok(CachedArtwork {
                palette: palette_from_pixels(&pixels_of(&rgb)),
                path,
            });
        }

        let decoded = image::load_from_memory(source).map_err(|e| io_err("kapak çözülemedi", e))?;
        let small = shrink(&decoded);
        fs::create_dir_all(&self.dir).map_err(|e| io_err("önbellek dizini açılamadı", e))?;
        write_png_atomic(&small, &path)?;
        self.evict();
        Ok(CachedArtwork {
            palette: palette_from_pixels(&pixels_of(&small)),
            path,
        })
    }

    /// En eski dosyaları siler; hata olursa sessizce bırakır (önbellek kritik değildir).
    fn evict(&self) {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        let mut files: Vec<(SystemTime, PathBuf)> = entries
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|x| x == "png"))
            .filter_map(|e| {
                let modified = e.metadata().ok()?.modified().ok()?;
                Some((modified, e.path()))
            })
            .collect();
        if files.len() <= MAX_CACHED {
            return;
        }
        files.sort_by_key(|(t, _)| *t);
        let excess = files.len() - MAX_CACHED;
        for (_, p) in files.into_iter().take(excess) {
            if let Err(e) = fs::remove_file(&p) {
                tracing::debug!("eski kapak silinemedi {}: {e}", p.display());
            }
        }
    }
}

/// Uzun kenarı `ARTWORK_SIZE` olacak şekilde küçültür (büyütmez).
fn shrink(img: &DynamicImage) -> RgbImage {
    let rgb = img.to_rgb8();
    if rgb.width() <= ARTWORK_SIZE && rgb.height() <= ARTWORK_SIZE {
        return rgb;
    }
    DynamicImage::ImageRgb8(rgb)
        .resize(ARTWORK_SIZE, ARTWORK_SIZE, FilterType::Triangle)
        .to_rgb8()
}

fn write_png_atomic(img: &RgbImage, path: &Path) -> Result<(), PlatformError> {
    let tmp = path.with_extension("png.tmp");
    {
        let file = fs::File::create(&tmp).map_err(|e| io_err("geçici kapak dosyası", e))?;
        let mut w = BufWriter::new(file);
        let mut buf = std::io::Cursor::new(Vec::with_capacity(64 * 1024));
        img.write_to(&mut buf, ImageFormat::Png)
            .map_err(|e| io_err("kapak kodlanamadı", e))?;
        w.write_all(buf.get_ref())
            .map_err(|e| io_err("kapak yazılamadı", e))?;
        w.flush().map_err(|e| io_err("kapak yazılamadı", e))?;
    }
    fs::rename(&tmp, path).map_err(|e| io_err("kapak yerine konamadı", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    fn encoded(width: u32, height: u32, color: [u8; 3], format: ImageFormat) -> Vec<u8> {
        let mut img = RgbImage::from_pixel(width, height, Rgb(color));
        // Sağ yarıyı farklı renkle boya ki vurgu rengi de bulunsun.
        for (x, _, p) in img.enumerate_pixels_mut() {
            if x > width / 2 {
                *p = Rgb([20, 80, 230]);
            }
        }
        let mut out = std::io::Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(img)
            .write_to(&mut out, format)
            .unwrap();
        out.into_inner()
    }

    #[test]
    fn large_cover_is_shrunk_cached_and_reused() {
        let dir = tempfile::tempdir().unwrap();
        let cache = ArtworkCache::new(dir.path().join("artwork"));
        let src = encoded(1200, 800, [220, 40, 40], ImageFormat::Png);

        let first = cache.store(&src).unwrap();
        assert!(first.path.is_file());
        let saved = image::open(&first.path).unwrap();
        assert_eq!(saved.width(), ARTWORK_SIZE);
        assert!(saved.height() <= ARTWORK_SIZE);
        assert!(first.palette.primary.starts_with('#'));
        assert_ne!(first.palette.primary, first.palette.secondary);

        let again = cache.store(&src).unwrap();
        assert_eq!(again, first, "aynı kapak aynı dosya ve palet");
        let count = fs::read_dir(cache.dir()).unwrap().count();
        assert_eq!(count, 1, "geçici dosya kalmaz");
    }

    #[test]
    fn jpeg_and_small_images_work() {
        let dir = tempfile::tempdir().unwrap();
        let cache = ArtworkCache::new(dir.path());
        let jpg = encoded(64, 64, [30, 200, 90], ImageFormat::Jpeg);
        let art = cache.store(&jpg).unwrap();
        assert_eq!(
            image::open(&art.path).unwrap().width(),
            64,
            "küçük görsel büyütülmez"
        );
    }

    #[test]
    fn invalid_input_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let cache = ArtworkCache::new(dir.path());
        assert!(cache.store(&[]).is_err());
        assert!(cache.store(b"not an image").is_err());
    }

    #[test]
    fn cache_is_bounded() {
        let dir = tempfile::tempdir().unwrap();
        let cache = ArtworkCache::new(dir.path());
        fs::create_dir_all(dir.path()).unwrap();
        for i in 0..(MAX_CACHED + 5) {
            fs::write(dir.path().join(format!("{i:016x}.png")), b"x").unwrap();
        }
        let src = encoded(8, 8, [1, 2, 3], ImageFormat::Png);
        cache.store(&src).unwrap();
        let count = fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(count, MAX_CACHED);
    }

    #[test]
    fn hash_is_stable() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_ne!(fnv1a(b"a"), fnv1a(b"b"));
    }
}
