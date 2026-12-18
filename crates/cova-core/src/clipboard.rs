//! Akıllı pano geçmişi (Modül E) ve gizlilik filtreleri (Karar K9).
//!
//! Platform katmanı her `WM_CLIPBOARDUPDATE` olayında bir [`ClipboardCapture`]
//! üretir. [`decide`] iki katmanlı korumayı uygular:
//! 1. Windows'un standart dışlama biçimleri (`ExcludeClipboardContentFromMonitorProcessing`,
//!    `CanIncludeInClipboardHistory = 0`, `Clipboard Viewer Ignore`).
//! 2. Kullanıcının uygulama kara listesi (ör. parola yöneticileri ön plandayken).
//!
//! Sabitlenmemiş geçmiş **yalnızca bellekte** tutulur. Sabitlenen öğeler
//! [`PinnedFile`] olarak JSON'a çevrilir; platform katmanı bu baytları DPAPI ile
//! şifreleyip diske yazar. Bu modül diske veya şifrelemeye dokunmaz.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::fullscreen::normalize_exe;
use crate::license::ClipLimits;
use crate::model::EpochMs;

/// Sabitlenmemiş en fazla öğe.
pub const CLIP_HISTORY_LIMIT: usize = 15;
/// Kaydedilecek en uzun metin (bayt). Daha uzunu atlanır.
pub const MAX_CLIP_TEXT_BYTES: usize = 256 * 1024;
/// Dosya listesinde en fazla yol.
pub const MAX_CLIP_FILES: usize = 64;
const PREVIEW_CHARS: usize = 140;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ClipKind {
    Text,
    Files,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClipItem {
    #[ts(type = "number")]
    pub id: u64,
    pub kind: ClipKind,
    /// Metin öğelerinde tam metin.
    pub text: Option<String>,
    /// Dosya öğelerinde yollar.
    pub files: Vec<String>,
    pub preview: String,
    pub pinned: bool,
    #[ts(type = "number")]
    pub copied_at_ms: EpochMs,
    /// Kopyalandığında ön plandaki uygulama (yalnızca dosya adı).
    pub source_app: Option<String>,
}

/// Arayüze gönderilen pano görünümü.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClipboardView {
    /// Önce sabitliler, sonra en yeni sabitsizler.
    pub items: Vec<ClipItem>,
    /// Sabitlenenler diske şifreli yazılabiliyor mu (Windows DPAPI). Değilse
    /// uygulama kapanınca kaybolur.
    pub pins_persisted: bool,
    pub enabled: bool,
    /// Aşama 2: Free'de toplam öğe sınırı (sabitliler dahil); Pro'da `None`.
    pub limit: Option<u32>,
    /// Yeni bir öğe sabitlenebilir mi.
    pub can_pin: bool,
}

/// Platformdan gelen ham pano okuması.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipboardCapture {
    pub text: Option<String>,
    pub files: Vec<String>,
    /// `ExcludeClipboardContentFromMonitorProcessing` veya `Clipboard Viewer Ignore` var.
    pub excluded_format: bool,
    /// `CanIncludeInClipboardHistory` biçiminin değeri (varsa). 0 ise kaydedilmez.
    pub can_include_in_history: Option<u32>,
    /// Ön plandaki uygulamanın dosya adı (ör. `KeePassXC.exe`).
    pub foreground_exe: Option<String>,
    /// Platform içeriği boyut sınırı yüzünden hiç okumadı.
    pub too_large: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SkipReason {
    Disabled,
    ExcludedFormat,
    AppBlacklisted,
    Empty,
    TooLarge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Record(NewClip),
    Skip(SkipReason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewClip {
    pub kind: ClipKind,
    pub text: Option<String>,
    pub files: Vec<String>,
    pub source_app: Option<String>,
}

fn preview(s: &str) -> String {
    let flat = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= PREVIEW_CHARS {
        flat
    } else {
        let mut cut: String = flat.chars().take(PREVIEW_CHARS - 1).collect();
        cut.push('…');
        cut
    }
}

fn file_preview(files: &[String]) -> String {
    let names: Vec<&str> = files
        .iter()
        .map(|p| {
            p.trim_end_matches(['\\', '/'])
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or(p)
        })
        .collect();
    preview(&names.join(", "))
}

/// Gizlilik filtrelerini uygular. `blacklist` normalize edilmiş dosya adlarıdır.
pub fn decide(capture: ClipboardCapture, enabled: bool, blacklist: &[String]) -> Decision {
    if !enabled {
        return Decision::Skip(SkipReason::Disabled);
    }
    if capture.excluded_format || capture.can_include_in_history == Some(0) {
        return Decision::Skip(SkipReason::ExcludedFormat);
    }
    let source_app = capture
        .foreground_exe
        .as_deref()
        .map(normalize_exe)
        .filter(|s| !s.is_empty());
    if let Some(app) = &source_app
        && blacklist.iter().any(|b| b == app)
    {
        return Decision::Skip(SkipReason::AppBlacklisted);
    }
    if capture.too_large {
        return Decision::Skip(SkipReason::TooLarge);
    }
    let files: Vec<String> = capture
        .files
        .into_iter()
        .filter(|f| !f.trim().is_empty())
        .collect();
    if !files.is_empty() {
        if files.len() > MAX_CLIP_FILES {
            return Decision::Skip(SkipReason::TooLarge);
        }
        return Decision::Record(NewClip {
            kind: ClipKind::Files,
            text: None,
            files,
            source_app,
        });
    }
    match capture.text {
        Some(t) if t.len() > MAX_CLIP_TEXT_BYTES => Decision::Skip(SkipReason::TooLarge),
        Some(t) if !t.trim().is_empty() => Decision::Record(NewClip {
            kind: ClipKind::Text,
            text: Some(t),
            files: Vec::new(),
            source_app,
        }),
        _ => Decision::Skip(SkipReason::Empty),
    }
}

/// Disk biçimi (şifrelenmeden önce). Yalnızca sabitlenmiş öğeler.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinnedFile {
    pub version: u32,
    pub items: Vec<ClipItem>,
}

pub const PINNED_FILE_VERSION: u32 = 1;

#[derive(Debug, Clone, Default)]
pub struct ClipHistory {
    /// En yeni önde.
    items: Vec<ClipItem>,
    next_id: u64,
    limits: ClipLimits,
}

impl ClipHistory {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            next_id: 1,
            limits: ClipLimits::default(),
        }
    }

    pub fn limits(&self) -> ClipLimits {
        self.limits
    }

    /// Aşama 2: lisansa göre sınırları uygular. Sabitli öğeler hiçbir zaman
    /// silinmez (deneme bitince fazla sabitliler korunur, yalnızca yenisi
    /// eklenemez); sabitlenmemiş geçmiş yeni sınıra kırpılır. Kırpılan sayıyı döner.
    pub fn set_limits(&mut self, limits: ClipLimits) -> usize {
        self.limits = limits;
        let before = self.items.len();
        self.trim();
        before - self.items.len()
    }

    fn pinned_count(&self) -> usize {
        self.items.iter().filter(|i| i.pinned).count()
    }

    /// Yeni bir öğe sabitlenebilir mi (Free sınırı).
    pub fn can_pin(&self) -> bool {
        self.limits
            .max_pins()
            .is_none_or(|max| self.pinned_count() < max)
    }

    /// Şu an tutulabilecek sabitlenmemiş öğe sayısı.
    fn unpinned_cap(&self) -> usize {
        match self.limits.total {
            // Toplam sınır içinde sabitlilerden artan yer; en az bir son kopya.
            Some(total) => total
                .saturating_sub(self.pinned_count())
                .max(1)
                .min(self.limits.history),
            None => self.limits.history,
        }
    }

    pub fn items(&self) -> &[ClipItem] {
        &self.items
    }

    pub fn get(&self, id: u64) -> Option<&ClipItem> {
        self.items.iter().find(|i| i.id == id)
    }

    fn same_content(a: &ClipItem, b: &NewClip) -> bool {
        a.kind == b.kind && a.text == b.text && a.files == b.files
    }

    /// Yeni kaydı ekler. Aynı içerik zaten varsa (sabitli olsa da) öne alınır.
    /// Dönen değer eklenen/öne alınan öğedir.
    pub fn record(&mut self, clip: NewClip, now: EpochMs) -> ClipItem {
        if let Some(pos) = self.items.iter().position(|i| Self::same_content(i, &clip)) {
            let mut existing = self.items.remove(pos);
            existing.copied_at_ms = now;
            if clip.source_app.is_some() {
                existing.source_app = clip.source_app;
            }
            self.items.insert(0, existing.clone());
            return existing;
        }
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        let preview = match clip.kind {
            ClipKind::Text => preview(clip.text.as_deref().unwrap_or_default()),
            ClipKind::Files => file_preview(&clip.files),
        };
        let item = ClipItem {
            id,
            kind: clip.kind,
            text: clip.text,
            files: clip.files,
            preview,
            pinned: false,
            copied_at_ms: now,
            source_app: clip.source_app,
        };
        self.items.insert(0, item.clone());
        self.trim();
        item
    }

    fn trim(&mut self) {
        let cap = self.unpinned_cap();
        let mut unpinned = 0usize;
        self.items.retain(|i| {
            if i.pinned {
                return true;
            }
            unpinned += 1;
            unpinned <= cap
        });
    }

    /// Sabitler veya sabitlemeyi kaldırır. Sabitlilik değiştiyse `true`.
    /// Free sınırı doluysa sabitlemez (`can_pin` ile önceden sorulabilir).
    pub fn set_pinned(&mut self, id: u64, pinned: bool) -> bool {
        if pinned && !self.can_pin() {
            return false;
        }
        let changed = match self.items.iter_mut().find(|i| i.id == id) {
            Some(item) if item.pinned != pinned => {
                item.pinned = pinned;
                true
            }
            _ => false,
        };
        if changed {
            self.trim();
        }
        changed
    }

    pub fn remove(&mut self, id: u64) -> Option<ClipItem> {
        let pos = self.items.iter().position(|i| i.id == id)?;
        Some(self.items.remove(pos))
    }

    /// Sabitlenmemiş geçmişi siler; sabitliler kalır. Silinen sayısını döner.
    pub fn clear_unpinned(&mut self) -> usize {
        let before = self.items.len();
        self.items.retain(|i| i.pinned);
        before - self.items.len()
    }

    pub fn pinned(&self) -> Vec<ClipItem> {
        self.items.iter().filter(|i| i.pinned).cloned().collect()
    }

    /// Diskten okunan sabitli öğeleri geri yükler (açılışta, geçmiş boşken).
    pub fn restore_pinned(&mut self, mut items: Vec<ClipItem>) {
        for i in &mut items {
            i.pinned = true;
            i.id = self.next_id.max(1);
            self.next_id = i.id + 1;
        }
        self.items.retain(|i| !i.pinned);
        self.items.extend(items);
    }

    /// Sabitli öğelerin şifrelenmeye hazır JSON hali.
    pub fn pinned_bytes(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(&PinnedFile {
            version: PINNED_FILE_VERSION,
            items: self.pinned(),
        })
    }
}

/// Şifresi çözülmüş baytları okur. Bilinmeyen sürüm veya bozuk içerik boş liste döner.
pub fn parse_pinned(bytes: &[u8]) -> Vec<ClipItem> {
    match serde_json::from_slice::<PinnedFile>(bytes) {
        Ok(f) if f.version == PINNED_FILE_VERSION => f.items,
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str) -> ClipboardCapture {
        ClipboardCapture {
            text: Some(t.into()),
            foreground_exe: Some("Code.exe".into()),
            ..ClipboardCapture::default()
        }
    }

    fn rec(h: &mut ClipHistory, t: &str, now: u64) -> ClipItem {
        match decide(text(t), true, &[]) {
            Decision::Record(c) => h.record(c, now),
            Decision::Skip(r) => unreachable!("{r:?}"),
        }
    }

    #[test]
    fn privacy_filters_skip_marked_and_blacklisted_content() {
        let bl = vec!["keepassxc.exe".to_owned(), "1password.exe".to_owned()];
        let mut c = text("gizli");
        c.excluded_format = true;
        assert_eq!(
            decide(c, true, &bl),
            Decision::Skip(SkipReason::ExcludedFormat)
        );

        let mut c = text("gizli");
        c.can_include_in_history = Some(0);
        assert_eq!(
            decide(c, true, &bl),
            Decision::Skip(SkipReason::ExcludedFormat)
        );

        let mut c = text("normal");
        c.can_include_in_history = Some(1);
        assert!(matches!(decide(c, true, &bl), Decision::Record(_)));

        let mut c = text("parola");
        c.foreground_exe = Some(r"C:\Program Files\KeePassXC\KeePassXC.exe".into());
        assert_eq!(
            decide(c, true, &bl),
            Decision::Skip(SkipReason::AppBlacklisted)
        );

        let mut c = text("parola");
        c.foreground_exe = Some("1Password".into());
        assert_eq!(
            decide(c, true, &bl),
            Decision::Skip(SkipReason::AppBlacklisted)
        );

        assert_eq!(
            decide(text("x"), false, &bl),
            Decision::Skip(SkipReason::Disabled)
        );
        assert_eq!(
            decide(text("  \n"), true, &bl),
            Decision::Skip(SkipReason::Empty)
        );
        let mut c = text("x");
        c.too_large = true;
        assert_eq!(decide(c, true, &bl), Decision::Skip(SkipReason::TooLarge));
        let big = "a".repeat(MAX_CLIP_TEXT_BYTES + 1);
        assert_eq!(
            decide(text(&big), true, &bl),
            Decision::Skip(SkipReason::TooLarge)
        );
    }

    #[test]
    fn files_win_over_text_and_record_source() {
        let c = ClipboardCapture {
            text: Some("ignored".into()),
            files: vec![r"C:\a\rapor.pdf".into(), r"C:\a\b\".into()],
            foreground_exe: Some("explorer.exe".into()),
            ..ClipboardCapture::default()
        };
        let Decision::Record(n) = decide(c, true, &[]) else {
            unreachable!()
        };
        let mut h = ClipHistory::new();
        let item = h.record(n, 1);
        assert_eq!(item.kind, ClipKind::Files);
        assert_eq!(item.preview, "rapor.pdf, b");
        assert_eq!(item.source_app.as_deref(), Some("explorer.exe"));
    }

    #[test]
    fn keeps_fifteen_unpinned_merges_duplicates_and_keeps_pins() {
        let mut h = ClipHistory::new();
        let first = rec(&mut h, "ilk", 0);
        assert!(h.set_pinned(first.id, true));
        for i in 0..20 {
            rec(&mut h, &format!("m{i}"), i + 1);
        }
        let unpinned = h.items().iter().filter(|i| !i.pinned).count();
        assert_eq!(unpinned, CLIP_HISTORY_LIMIT);
        assert!(h.get(first.id).is_some());

        // Aynı metin yeniden kopyalanınca çoğalmaz, öne gelir.
        let again = rec(&mut h, "m10", 100);
        assert_eq!(h.items()[0].id, again.id);
        assert_eq!(
            h.items()
                .iter()
                .filter(|i| i.text.as_deref() == Some("m10"))
                .count(),
            1
        );

        // Sabitli öğe tekrar kopyalanınca sabitli kalır.
        let pinned_again = rec(&mut h, "ilk", 101);
        assert!(pinned_again.pinned);

        assert_eq!(h.clear_unpinned(), CLIP_HISTORY_LIMIT);
        assert_eq!(h.items().len(), 1);
        assert!(h.items()[0].pinned);
    }

    #[test]
    fn unpinning_trims_back_to_limit() {
        let mut h = ClipHistory::new();
        let mut ids = Vec::new();
        for i in 0..CLIP_HISTORY_LIMIT {
            let it = rec(&mut h, &format!("p{i}"), i as u64);
            h.set_pinned(it.id, true);
            ids.push(it.id);
        }
        for i in 0..CLIP_HISTORY_LIMIT {
            rec(&mut h, &format!("u{i}"), 100 + i as u64);
        }
        assert_eq!(h.items().len(), CLIP_HISTORY_LIMIT * 2);
        h.set_pinned(ids[0], false);
        assert_eq!(h.items().len(), CLIP_HISTORY_LIMIT * 2 - 1);
        assert!(!h.set_pinned(ids[1], true));
    }

    #[test]
    fn pinned_round_trip_and_bad_input() {
        let mut h = ClipHistory::new();
        let a = rec(&mut h, "kalıcı not", 5);
        rec(&mut h, "geçici", 6);
        h.set_pinned(a.id, true);
        let bytes = h.pinned_bytes().unwrap_or_else(|e| unreachable!("{e}"));
        let items = parse_pinned(&bytes);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].text.as_deref(), Some("kalıcı not"));

        let mut fresh = ClipHistory::new();
        rec(&mut fresh, "yeni", 7);
        fresh.restore_pinned(items);
        assert_eq!(fresh.items().len(), 2);
        assert_ne!(fresh.items()[0].id, fresh.items()[1].id);
        assert_eq!(fresh.pinned().len(), 1);

        assert!(parse_pinned(b"garbage").is_empty());
        assert!(parse_pinned(br#"{"version":99,"items":[]}"#).is_empty());
    }

    #[test]
    fn remove_drops_item() {
        let mut h = ClipHistory::new();
        let a = rec(&mut h, "a", 0);
        assert!(h.remove(a.id).is_some());
        assert!(h.remove(a.id).is_none());
    }

    fn clip(t: &str) -> NewClip {
        NewClip {
            kind: ClipKind::Text,
            text: Some(t.into()),
            files: Vec::new(),
            source_app: None,
        }
    }

    #[test]
    fn free_limit_counts_pins_and_never_deletes_them() {
        let free = ClipLimits {
            history: 5,
            total: Some(5),
        };
        let mut h = ClipHistory::new();
        for i in 0..8 {
            h.record(clip(&i.to_string()), i);
        }
        assert_eq!(h.set_limits(free), 3);
        assert_eq!(h.items().len(), 5);
        let ids: Vec<u64> = h.items().iter().map(|i| i.id).collect();
        for id in &ids[..4] {
            assert!(h.set_pinned(*id, true));
        }
        assert!(!h.can_pin(), "Free'de en çok 4 sabit");
        assert!(!h.set_pinned(ids[4], true));
        assert_eq!(h.items().len(), 5);
        h.record(clip("yeni"), 99);
        assert_eq!(h.items().len(), 5, "toplam 5'i geçmez");
        assert_eq!(h.items()[0].text.as_deref(), Some("yeni"));
        // Pro'da sabitlenen fazlası Free'ye dönünce silinmez.
        h.set_limits(ClipLimits {
            history: 200,
            total: None,
        });
        let last = h.record(clip("pro"), 100).id;
        assert!(h.set_pinned(last, true));
        h.set_limits(free);
        assert_eq!(h.pinned().len(), 5);
        assert_eq!(h.items().len(), 6, "5 sabit + en az bir son kopya");
    }
}
