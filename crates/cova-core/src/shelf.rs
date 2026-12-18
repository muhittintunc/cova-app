//! Drop Shelf modeli (Modül C, Karar K14).
//!
//! En fazla [`SHELF_CAPACITY`] öğe tutulur; dolunca en eski öğe çıkar (FIFO).
//! Dosyalar için yalnızca **yol referansı** saklanır. Metin, bağlantı ve görsel
//! parçaları platform katmanı tarafından geçici klasöre yazılır; o dosyalar
//! "sahipli"dir (`owned`) ve öğe raftan çıkınca, raf temizlenince veya uygulama
//! kapanınca silinmelidir. Bu modül dosya sistemine dokunmaz; silinecek dosyaları
//! çağırana döndürür.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::EpochMs;

/// Raftaki en fazla öğe (lisans uygulanmadan önceki varsayılan).
pub const SHELF_CAPACITY: usize = 10;
/// Aşama 2: Pro'da raf "sınırsız"dır; bellek ve geçici klasör için güvenlik
/// sınırı bu kadardır.
pub const PRO_SHELF_CAPACITY: usize = 200;
/// Rafa bırakılabilecek en uzun metin (bayt). Daha uzunu reddedilir.
pub const MAX_SHELF_TEXT_BYTES: usize = 1024 * 1024;
/// Rafa bırakılabilecek en büyük görsel (bayt).
pub const MAX_SHELF_IMAGE_BYTES: usize = 20 * 1024 * 1024;
const PREVIEW_CHARS: usize = 160;
const NAME_CHARS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ShelfKind {
    File,
    Folder,
    Image,
    Text,
    Url,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ShelfItem {
    #[ts(type = "number")]
    pub id: u64,
    pub kind: ShelfKind,
    pub display_name: String,
    /// Dosyanın tam yolu. Metin/bağlantı/görselde Cova'nın yazdığı geçici dosya.
    pub path: String,
    /// Geçici dosya Cova'ya mı ait (çıkınca silinir).
    pub owned: bool,
    /// Metin ve bağlantılarda kısa önizleme.
    pub preview: Option<String>,
    #[ts(type = "number | null")]
    pub size_bytes: Option<u64>,
    #[ts(type = "number")]
    pub added_at_ms: EpochMs,
}

/// Bırakılan içerik (platformun drop hedefinden gelir).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DroppedContent {
    /// Gezgin'den dosya/klasör yolları (`CF_HDROP`).
    Paths(Vec<DroppedPath>),
    /// Tarayıcıdan veya bir düzenleyiciden metin (`CF_UNICODETEXT`).
    Text(String),
    /// Bağlantı (`UniformResourceLocatorW`).
    Url(String),
    /// Görsel baytları (PNG).
    Image { png: Vec<u8> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedPath {
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: Option<u64>,
}

/// Rafa eklenecek, henüz kimliği olmayan öğe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewShelfItem {
    pub kind: ShelfKind,
    pub display_name: String,
    pub path: String,
    pub owned: bool,
    pub preview: Option<String>,
    pub size_bytes: Option<u64>,
}

/// Geçici dosyaya yazılması gereken parça.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragment {
    pub kind: ShelfKind,
    pub display_name: String,
    pub preview: Option<String>,
    /// Önerilen dosya uzantısı (`txt`, `url`, `png`).
    pub extension: &'static str,
    pub bytes: Vec<u8>,
}

/// Bırakma işleminin çözümlenmesi: doğrudan eklenecek dosyalar ve diske yazılacak
/// parçalar.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DropPlan {
    pub files: Vec<NewShelfItem>,
    pub fragment: Option<Fragment>,
    /// Reddedilen içerik için kısa neden (arayüzde gösterilir).
    pub rejected: Option<&'static str>,
}

fn one_line(s: &str, max: usize) -> String {
    let flat = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        flat
    } else {
        let mut cut: String = flat.chars().take(max.saturating_sub(1)).collect();
        cut.push('…');
        cut
    }
}

fn file_name(path: &str) -> String {
    path.trim_end_matches(['\\', '/'])
        .rsplit(['\\', '/'])
        .next()
        .filter(|n| !n.is_empty())
        .unwrap_or(path)
        .to_owned()
}

/// Tek satırlık, boşluksuz bir http(s) adresi mi.
pub fn as_url(text: &str) -> Option<&str> {
    let t = text.trim();
    let lower = t.to_ascii_lowercase();
    ((lower.starts_with("https://") || lower.starts_with("http://"))
        && t.len() > 8
        && !t.chars().any(char::is_whitespace))
    .then_some(t)
}

fn url_host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or(rest)
        .to_owned()
}

/// Windows internet kısayolu (`.url`); dışarı sürüklenince tarayıcı ve Gezgin tanır.
fn url_shortcut(url: &str) -> Vec<u8> {
    format!("[InternetShortcut]\r\nURL={url}\r\n").into_bytes()
}

/// Bırakılan içeriği rafa nasıl ekleneceğine çevirir.
pub fn plan_drop(content: DroppedContent) -> DropPlan {
    match content {
        DroppedContent::Paths(paths) => DropPlan {
            files: paths
                .into_iter()
                .filter(|p| !p.path.trim().is_empty())
                .map(|p| NewShelfItem {
                    kind: if p.is_dir {
                        ShelfKind::Folder
                    } else {
                        ShelfKind::File
                    },
                    display_name: one_line(&file_name(&p.path), NAME_CHARS),
                    path: p.path,
                    owned: false,
                    preview: None,
                    size_bytes: p.size_bytes,
                })
                .collect(),
            ..DropPlan::default()
        },
        DroppedContent::Url(url) => match as_url(&url) {
            Some(u) => DropPlan {
                fragment: Some(Fragment {
                    kind: ShelfKind::Url,
                    display_name: one_line(&url_host(u), NAME_CHARS),
                    preview: Some(one_line(u, PREVIEW_CHARS)),
                    extension: "url",
                    bytes: url_shortcut(u),
                }),
                ..DropPlan::default()
            },
            None => plan_drop(DroppedContent::Text(url)),
        },
        DroppedContent::Text(text) => {
            if text.trim().is_empty() {
                return DropPlan {
                    rejected: Some("empty"),
                    ..DropPlan::default()
                };
            }
            if text.len() > MAX_SHELF_TEXT_BYTES {
                return DropPlan {
                    rejected: Some("too_large"),
                    ..DropPlan::default()
                };
            }
            if as_url(&text).is_some() {
                return plan_drop(DroppedContent::Url(text));
            }
            DropPlan {
                fragment: Some(Fragment {
                    kind: ShelfKind::Text,
                    display_name: one_line(text.lines().next().unwrap_or_default(), NAME_CHARS),
                    preview: Some(one_line(&text, PREVIEW_CHARS)),
                    extension: "txt",
                    bytes: text.into_bytes(),
                }),
                ..DropPlan::default()
            }
        }
        DroppedContent::Image { png } => {
            if png.is_empty() || png.len() > MAX_SHELF_IMAGE_BYTES {
                return DropPlan {
                    rejected: Some(if png.is_empty() { "empty" } else { "too_large" }),
                    ..DropPlan::default()
                };
            }
            DropPlan {
                fragment: Some(Fragment {
                    kind: ShelfKind::Image,
                    display_name: String::new(),
                    preview: None,
                    extension: "png",
                    bytes: png,
                }),
                ..DropPlan::default()
            }
        }
    }
}

/// Geçici parça dosyasının adı.
pub fn fragment_file_name(id_hint: u64, extension: &str) -> String {
    format!("cova-shelf-{id_hint}.{extension}")
}

/// Bir ekleme sonucunda raftan düşen öğeler (sahipli dosyaları silinmeli).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PushOutcome {
    pub added: Vec<ShelfItem>,
    pub evicted: Vec<ShelfItem>,
}

#[derive(Debug, Clone, Default)]
pub struct Shelf {
    /// En yeni önde.
    items: VecDeque<ShelfItem>,
    next_id: u64,
    /// Lisansın verdiği sınır; `None` = [`SHELF_CAPACITY`].
    limit: Option<usize>,
}

impl Shelf {
    pub fn new() -> Self {
        Self {
            items: VecDeque::new(),
            next_id: 1,
            limit: None,
        }
    }

    pub fn capacity(&self) -> usize {
        self.limit.unwrap_or(SHELF_CAPACITY).max(1)
    }

    /// Aşama 2: lisans sınırını uygular (Free 3, Pro [`PRO_SHELF_CAPACITY`]).
    /// Sığmayan en eski öğeler çıkar ve döner (sahipli dosyaları silinmelidir).
    pub fn set_capacity(&mut self, capacity: Option<usize>) -> Vec<ShelfItem> {
        self.limit = Some(capacity.unwrap_or(PRO_SHELF_CAPACITY));
        self.evict_over()
    }

    fn evict_over(&mut self) -> Vec<ShelfItem> {
        let cap = self.capacity();
        let mut out = Vec::new();
        while self.items.len() > cap {
            if let Some(old) = self.items.pop_back() {
                out.push(old);
            }
        }
        out
    }

    /// Sıradaki öğenin alacağı kimlik (geçici dosya adı için).
    pub fn peek_id(&self) -> u64 {
        self.next_id.max(1)
    }

    pub fn items(&self) -> Vec<ShelfItem> {
        self.items.iter().cloned().collect()
    }

    pub fn get(&self, id: u64) -> Option<&ShelfItem> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Öğeleri ekler. Aynı dosya yolu (sahipsiz) zaten raftaysa yeniden eklenmez,
    /// öne alınır. Kapasite aşılırsa en eskiler çıkar.
    pub fn push(&mut self, new: Vec<NewShelfItem>, now: EpochMs) -> PushOutcome {
        let mut out = PushOutcome::default();
        for n in new {
            if !n.owned
                && let Some(pos) = self
                    .items
                    .iter()
                    .position(|i| !i.owned && i.path.eq_ignore_ascii_case(&n.path))
                && let Some(mut existing) = self.items.remove(pos)
            {
                existing.added_at_ms = now;
                self.items.push_front(existing.clone());
                out.added.push(existing);
                continue;
            }
            let id = self.peek_id();
            self.next_id = id + 1;
            let display_name = if n.display_name.is_empty() {
                format!("#{id}")
            } else {
                n.display_name
            };
            let item = ShelfItem {
                id,
                kind: n.kind,
                display_name,
                path: n.path,
                owned: n.owned,
                preview: n.preview,
                size_bytes: n.size_bytes,
                added_at_ms: now,
            };
            self.items.push_front(item.clone());
            out.added.push(item);
        }
        out.evicted.extend(self.evict_over());
        // Aynı işlemde eklenip hemen düşen öğe "eklendi" listesinde kalmasın.
        out.added
            .retain(|a| !out.evicted.iter().any(|e| e.id == a.id));
        out
    }

    pub fn remove(&mut self, id: u64) -> Option<ShelfItem> {
        let pos = self.items.iter().position(|i| i.id == id)?;
        self.items.remove(pos)
    }

    pub fn clear(&mut self) -> Vec<ShelfItem> {
        self.items.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(p: &str) -> NewShelfItem {
        plan_drop(DroppedContent::Paths(vec![DroppedPath {
            path: p.into(),
            is_dir: false,
            size_bytes: Some(3),
        }]))
        .files
        .remove(0)
    }

    #[test]
    fn fifo_keeps_ten_newest_and_reports_evicted() {
        let mut s = Shelf::new();
        for i in 0..12 {
            let out = s.push(vec![file(&format!(r"C:\d\f{i}.txt"))], i);
            assert_eq!(out.added.len(), 1);
            if i < 10 {
                assert!(out.evicted.is_empty());
            } else {
                assert_eq!(out.evicted.len(), 1);
            }
        }
        assert_eq!(s.len(), SHELF_CAPACITY);
        let names: Vec<String> = s.items().into_iter().map(|i| i.display_name).collect();
        assert_eq!(names.first().map(String::as_str), Some("f11.txt"));
        assert_eq!(names.last().map(String::as_str), Some("f2.txt"));
    }

    #[test]
    fn same_path_moves_to_front_instead_of_duplicating() {
        let mut s = Shelf::new();
        s.push(vec![file(r"C:\a.txt"), file(r"C:\b.txt")], 1);
        let out = s.push(vec![file(r"c:\A.TXT")], 2);
        assert_eq!(s.len(), 2);
        assert_eq!(out.added[0].id, 1);
        assert_eq!(s.items()[0].display_name, "a.txt");
    }

    #[test]
    fn evicting_inside_one_big_drop_is_consistent() {
        let mut s = Shelf::new();
        let many: Vec<NewShelfItem> = (0..13).map(|i| file(&format!("/t/{i}"))).collect();
        let out = s.push(many, 0);
        assert_eq!(s.len(), SHELF_CAPACITY);
        assert_eq!(out.added.len(), SHELF_CAPACITY);
        assert_eq!(out.evicted.len(), 3);
    }

    #[test]
    fn plans_text_urls_and_images() {
        let p = plan_drop(DroppedContent::Text("  https://example.com/a?b=1 ".into()));
        let f = p.fragment.unwrap_or_else(|| unreachable!());
        assert_eq!(f.kind, ShelfKind::Url);
        assert_eq!(f.display_name, "example.com");
        assert_eq!(f.extension, "url");
        assert!(String::from_utf8_lossy(&f.bytes).contains("URL=https://example.com/a?b=1"));

        let p = plan_drop(DroppedContent::Text("İlk satır\nikinci   satır".into()));
        let f = p.fragment.unwrap_or_else(|| unreachable!());
        assert_eq!(f.kind, ShelfKind::Text);
        assert_eq!(f.display_name, "İlk satır");
        assert_eq!(f.preview.as_deref(), Some("İlk satır ikinci satır"));

        assert_eq!(
            plan_drop(DroppedContent::Text("   ".into())).rejected,
            Some("empty")
        );
        let huge = "x".repeat(MAX_SHELF_TEXT_BYTES + 1);
        assert_eq!(
            plan_drop(DroppedContent::Text(huge)).rejected,
            Some("too_large")
        );
        assert_eq!(
            plan_drop(DroppedContent::Url("not a url".into()))
                .fragment
                .map(|f| f.kind),
            Some(ShelfKind::Text)
        );
        let img = plan_drop(DroppedContent::Image { png: vec![1, 2, 3] });
        assert_eq!(img.fragment.map(|f| f.extension), Some("png"));
    }

    #[test]
    fn folders_and_names() {
        let p = plan_drop(DroppedContent::Paths(vec![DroppedPath {
            path: r"D:\Projeler\Cova\".into(),
            is_dir: true,
            size_bytes: None,
        }]));
        assert_eq!(p.files[0].kind, ShelfKind::Folder);
        assert_eq!(p.files[0].display_name, "Cova");
        assert_eq!(fragment_file_name(7, "txt"), "cova-shelf-7.txt");
    }

    #[test]
    fn remove_and_clear_return_items() {
        let mut s = Shelf::new();
        s.push(vec![file("/a"), file("/b")], 0);
        assert_eq!(s.remove(1).map(|i| i.path), Some("/a".into()));
        assert_eq!(s.remove(1), None);
        assert_eq!(s.clear().len(), 1);
        assert!(s.is_empty());
    }

    #[test]
    fn free_capacity_is_three_and_pro_is_large() {
        let mut s = Shelf::new();
        for i in 0..5 {
            s.push(vec![file(&format!("C:\\{i}.txt"))], 0);
        }
        assert_eq!(s.len(), 5);
        let gone = s.set_capacity(Some(3));
        assert_eq!(gone.len(), 2);
        assert_eq!(s.len(), 3);
        let out = s.push(vec![file("C:\\new.txt")], 1);
        assert_eq!(out.evicted.len(), 1, "FIFO: en eski çıkar");
        assert_eq!(s.len(), 3);
        assert!(s.set_capacity(None).is_empty());
        assert_eq!(s.capacity(), PRO_SHELF_CAPACITY);
    }
}
