//! Dönen günlük dosyaları ve tanılama paketi (Adım 1/3).
//!
//! Günlükler `%LOCALAPPDATA%\Cova\logs\` altına UTC gününe göre ayrı dosyalara
//! yazılır. Her satır diske inmeden önce `cova_core::diag::redact` ile
//! maskelenir; anahtarlar, köprü belirteci ve kullanıcı klasörü adı dosyaya
//! hiç yazılmaz. Pano, raf ve not içerikleri zaten hiçbir günlük satırında yer
//! almaz; maskeleme ikinci bir emniyettir.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use cova_core::diag::{
    self, BUNDLE_LOG_MAX_BYTES, LOG_MAX_PARTS_PER_DAY, LOG_PART_MAX_BYTES, ZipBuilder,
};
use parking_lot::Mutex;
use tracing_subscriber::fmt::MakeWriter;

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Günlük klasörü. Windows'ta `%LOCALAPPDATA%\Cova\logs`; geliştirme için
/// diğer sistemlerde XDG durum klasörü, o da yoksa geçici klasör.
pub fn log_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        return PathBuf::from(local).join("Cova").join("logs");
    }
    if let Some(state) = std::env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(state).join("cova").join("logs");
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("cova")
            .join("logs");
    }
    std::env::temp_dir().join("cova").join("logs")
}

/// Klasördeki dosya adları (okunamayanlar atlanır).
fn file_names(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .map(|it| {
            it.filter_map(Result::ok)
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .filter_map(|e| e.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Saklama süresini aşan günlük dosyalarını siler; silinen sayıyı döner.
pub fn prune(dir: &Path, today: u64) -> usize {
    let names = file_names(dir);
    let mut removed = 0;
    for name in diag::expired_logs(names.iter().map(String::as_str), today) {
        if fs::remove_file(dir.join(name)).is_ok() {
            removed += 1;
        }
    }
    removed
}

struct Current {
    day: u64,
    part: u32,
    file: File,
    written: u64,
}

struct Inner {
    current: Option<Current>,
    /// Günün tüm parçaları doldu; gün değişene kadar satırlar düşürülür.
    full_day: Option<u64>,
}

/// Güne göre dönen, boyutla parçalanan günlük dosyası.
pub struct RollingLog {
    dir: PathBuf,
    max_part: u64,
    max_parts: u32,
    inner: Mutex<Inner>,
}

impl RollingLog {
    pub fn open(dir: PathBuf) -> io::Result<Arc<Self>> {
        Self::with_limits(dir, LOG_PART_MAX_BYTES, LOG_MAX_PARTS_PER_DAY)
    }

    fn with_limits(dir: PathBuf, max_part: u64, max_parts: u32) -> io::Result<Arc<Self>> {
        fs::create_dir_all(&dir)?;
        Ok(Arc::new(Self {
            dir,
            max_part,
            max_parts: max_parts.max(1),
            inner: Mutex::new(Inner {
                current: None,
                full_day: None,
            }),
        }))
    }

    fn open_part(&self, day: u64, part: u32) -> io::Result<Current> {
        let path = self.dir.join(diag::log_file_name(day, part));
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let written = file.metadata().map(|m| m.len()).unwrap_or(0);
        Ok(Current {
            day,
            part,
            file,
            written,
        })
    }

    /// Günün yazılabilir ilk parçasını açar; hepsi doluysa `None`.
    fn open_day(&self, day: u64, from: u32) -> io::Result<Option<Current>> {
        for part in from..self.max_parts {
            let cur = self.open_part(day, part)?;
            if cur.written < self.max_part {
                return Ok(Some(cur));
            }
        }
        Ok(None)
    }

    /// Bir olayın metnini maskeleyip yazar.
    pub fn write_event(&self, raw: &[u8], now_secs: u64) -> io::Result<()> {
        if raw.is_empty() {
            return Ok(());
        }
        let text = diag::redact(&String::from_utf8_lossy(raw));
        let bytes = text.as_bytes();
        let day = diag::utc_day(now_secs);
        let mut inner = self.inner.lock();
        if inner.full_day == Some(day) {
            return Ok(());
        }
        let stale = inner.current.as_ref().is_none_or(|c| c.day != day);
        if stale {
            inner.current = self.open_day(day, 0)?;
        }
        let needs_next = inner
            .current
            .as_ref()
            .is_some_and(|c| c.written > 0 && c.written + bytes.len() as u64 > self.max_part);
        if needs_next {
            let next = inner.current.as_ref().map_or(0, |c| c.part + 1);
            inner.current = self.open_day(day, next)?;
        }
        let Some(cur) = inner.current.as_mut() else {
            inner.full_day = Some(day);
            return Ok(());
        };
        cur.file.write_all(bytes)?;
        cur.written += bytes.len() as u64;
        Ok(())
    }
}

/// `tracing` için yazıcı üreticisi: her olay tek parça yazılır.
#[derive(Clone)]
pub struct LogSink(pub Arc<RollingLog>);

pub struct EventWriter {
    log: Arc<RollingLog>,
    buf: Vec<u8>,
}

impl Write for EventWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.buf.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let buf = std::mem::take(&mut self.buf);
        self.log.write_event(&buf, now_secs())
    }
}

impl Drop for EventWriter {
    fn drop(&mut self) {
        // Günlük yazılamıyorsa uygulama çalışmaya devam eder.
        let _ = self.flush();
    }
}

impl<'a> MakeWriter<'a> for LogSink {
    type Writer = EventWriter;

    fn make_writer(&'a self) -> Self::Writer {
        EventWriter {
            log: Arc::clone(&self.0),
            buf: Vec::with_capacity(256),
        }
    }
}

/// Tanılama paketinin `info.txt` içeriği için girdiler.
pub struct BundleInfo {
    pub version: String,
    pub os: String,
    pub schema_version: u32,
    pub tier: String,
    pub monitors: Vec<String>,
}

/// Maskelenmiş ayarlar, özet bilgi ve son günlüklerden ZIP üretir.
pub fn build_bundle(
    settings: &serde_json::Value,
    info: &BundleInfo,
    log_dir: &Path,
    now: u64,
) -> Result<Vec<u8>, String> {
    let mut zip = ZipBuilder::new(now);

    let mut masked = settings.clone();
    diag::redact_json(&mut masked);
    let settings_text =
        serde_json::to_string_pretty(&masked).map_err(|e| format!("ayarlar yazılamadı: {e}"))?;
    zip.add("settings.json", settings_text.as_bytes())
        .map_err(|e| e.to_string())?;

    let names = file_names(log_dir);
    let mut budget = BUNDLE_LOG_MAX_BYTES;
    let mut included = Vec::new();
    let mut truncated = false;
    for name in diag::bundle_logs(names.iter().map(String::as_str), diag::utc_day(now)) {
        if budget == 0 {
            truncated = true;
            break;
        }
        let Ok(bytes) = fs::read(log_dir.join(name)) else {
            continue;
        };
        // Günlükler yazılırken maskelenir; eski bir sürümün satırları için yine geçirilir.
        let text = diag::redact(&String::from_utf8_lossy(&bytes));
        let data = text.as_bytes();
        let data = if data.len() > budget {
            truncated = true;
            tail_on_char_boundary(&text, budget).as_bytes()
        } else {
            data
        };
        budget -= data.len();
        zip.add(&format!("logs/{name}"), data)
            .map_err(|e| e.to_string())?;
        included.push(name.to_owned());
    }

    let mut text = String::new();
    text.push_str("Cova tanılama paketi\n");
    text.push_str(&format!("olusturuldu_unix: {now}\n"));
    text.push_str(&format!("surum: {}\n", info.version));
    text.push_str(&format!("isletim_sistemi: {}\n", info.os));
    text.push_str(&format!("mimari: {}\n", std::env::consts::ARCH));
    text.push_str(&format!("ayar_semasi: v{}\n", info.schema_version));
    text.push_str(&format!("lisans_duzeyi: {}\n", info.tier));
    text.push_str("monitorler:\n");
    for m in &info.monitors {
        text.push_str(&format!("  - {m}\n"));
    }
    text.push_str(&format!("gunluk_dosyalari: {}\n", included.len()));
    for n in &included {
        text.push_str(&format!("  - {n}\n"));
    }
    if truncated {
        text.push_str("not: gunlukler boyut sinirinda kesildi\n");
    }
    zip.add("info.txt", diag::redact(&text).as_bytes())
        .map_err(|e| e.to_string())?;

    zip.finish().map_err(|e| e.to_string())
}

/// Metnin en fazla `max` baytlık sonunu, karakter sınırından keserek döner.
fn tail_on_char_boundary(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut start = text.len() - max;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

/// Paketin yazılacağı klasör: İndirilenler, yoksa Masaüstü, yoksa geçici klasör.
pub fn bundle_dir(download: Option<PathBuf>, desktop: Option<PathBuf>) -> PathBuf {
    download
        .filter(|p| p.is_dir())
        .or_else(|| desktop.filter(|p| p.is_dir()))
        .unwrap_or_else(std::env::temp_dir)
}

/// Dosyayı Gezgin'de seçili gösterir (yalnızca Windows).
pub fn reveal(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let arg = format!("/select,\"{}\"", path.display());
        if let Err(e) = std::process::Command::new("explorer.exe")
            .raw_arg(arg)
            .spawn()
        {
            tracing::warn!("tanılama paketi Gezgin'de gösterilemedi: {}", e.kind());
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = path;
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEC_18: u64 = 1_797_552_000; // 2026-12-18 00:00:00 UTC

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cova-diag-{tag}-{}-{}",
            std::process::id(),
            now_secs()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn writes_masked_lines_to_daily_file() {
        let dir = temp_dir("mask");
        let log = RollingLog::open(dir.clone()).unwrap();
        log.write_event(
            b"anahtar sk-ant-admin01-ABCDEFGHIJKLMNOP kaydedildi\n",
            DEC_18,
        )
        .unwrap();
        let text = fs::read_to_string(dir.join("cova-2026-12-18.log")).unwrap();
        assert!(text.contains("sk-ant-[gizli]"));
        assert!(!text.contains("ABCDEFGHIJKLMNOP"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rolls_to_next_day_and_next_part() {
        let dir = temp_dir("roll");
        let log = RollingLog::with_limits(dir.clone(), 40, 2).unwrap();
        let line = b"0123456789012345678901234567890\n"; // 32 bayt
        log.write_event(line, DEC_18).unwrap();
        log.write_event(line, DEC_18).unwrap(); // ikinci parçaya geçer
        log.write_event(line, DEC_18).unwrap(); // gün doldu, düşer
        log.write_event(line, DEC_18 + 86_400).unwrap(); // yeni gün
        let mut names = file_names(&dir);
        names.sort();
        assert_eq!(
            names,
            vec![
                "cova-2026-12-18.1.log".to_owned(),
                "cova-2026-12-18.log".to_owned(),
                "cova-2026-12-19.log".to_owned(),
            ]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prune_removes_only_expired_logs() {
        let dir = temp_dir("prune");
        fs::create_dir_all(&dir).unwrap();
        for n in ["cova-2026-12-01.log", "cova-2026-12-17.log", "notlar.txt"] {
            fs::write(dir.join(n), b"x").unwrap();
        }
        assert_eq!(prune(&dir, diag::utc_day(DEC_18)), 1);
        let mut names = file_names(&dir);
        names.sort();
        assert_eq!(names, vec!["cova-2026-12-17.log", "notlar.txt"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bundle_masks_settings_and_logs() {
        let dir = temp_dir("bundle");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("cova-2026-12-18.log"),
            "köprü token=abcdefabcdefabcdefabcdefabcdefabcdef bağlandı\n",
        )
        .unwrap();
        let settings = serde_json::json!({
            "ai": { "keyHint": "9f3a", "claudeDirOverride": "C:\\Users\\Ayse\\.claude" },
            "bridge": { "extensionId": "abcdefghijklmnopabcdefghijklmnop" }
        });
        let info = BundleInfo {
            version: "0.1.0".into(),
            os: "windows (native)".into(),
            schema_version: 9,
            tier: "Pro".into(),
            monitors: vec!["1920x1080 @1.25".into()],
        };
        let zip = build_bundle(&settings, &info, &dir, DEC_18 + 60).unwrap();
        let text = String::from_utf8_lossy(&zip);
        assert!(text.contains("settings.json"));
        assert!(text.contains("logs/cova-2026-12-18.log"));
        assert!(text.contains("info.txt"));
        assert!(!text.contains("9f3a"));
        assert!(!text.contains("Ayse"));
        assert!(!text.contains("abcdefabcdefabcdef"));
        assert!(text.contains("lisans_duzeyi: Pro"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tail_respects_char_boundaries() {
        assert_eq!(tail_on_char_boundary("abcçdef", 4), "def");
        assert_eq!(tail_on_char_boundary("kısa", 100), "kısa");
    }
}
