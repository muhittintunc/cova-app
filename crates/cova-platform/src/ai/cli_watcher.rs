//! Claude Code günlük izleyicisi (ARCHITECTURE.md §8.A, kaynak 3: LocalCli).
//!
//! `<claude>/projects/**/*.jsonl` dosyalarını artımlı okur: her dosyada nerede
//! kaldığını hatırlar, yalnızca tamamlanmış satırları ayrıştırır, kısalan
//! (yeniden yazılan) dosyayı baştan okur. Son 24 saatin kayıtlarını bellekte
//! tutar ve etkin 5 saatlik bloğu hesaplar. Dosya sistemine dokunan tek yer
//! burasıdır; hesaplamaların tamamı `cova_core::ai` içindedir.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use cova_core::ai::blocks::active_session;
use cova_core::ai::jsonl::{JsonlParser, ParseStats, UsageEntry};
use cova_core::model::{CliSession, EpochMs};

/// Bellekte tutulan geçmiş.
pub const LOOKBACK_MS: u64 = 24 * 60 * 60 * 1000;
/// Klasör ağacında inilecek en fazla derinlik (`projects/<proje>/<alt>/x.jsonl`).
const MAX_DEPTH: usize = 4;
/// Taranacak en fazla dosya; bozuk bir kurulumda sonsuz taramayı önler.
const MAX_FILES: usize = 5_000;
/// Bir dosyadan tek turda okunacak en fazla bayt; kalan bir sonraki turda okunur.
const MAX_READ_PER_POLL: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, Copy, Default)]
struct FileState {
    offset: u64,
}

/// Bir tarama turunun sonucu.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CliSnapshot {
    /// Etkin 5 saatlik blok; yoksa `None`.
    pub session: Option<CliSession>,
    /// En son değişen günlük dosyasının zamanı (aktiflik rozeti için).
    pub last_write_ms: Option<EpochMs>,
    /// İzlenen dosya sayısı.
    pub files: usize,
    pub stats: ParseStats,
}

/// Artımlı JSONL okuyucu.
#[derive(Debug)]
pub struct CliWatcher {
    root: PathBuf,
    files: HashMap<PathBuf, FileState>,
    parser: JsonlParser,
    entries: Vec<UsageEntry>,
}

fn mtime_ms(meta: &std::fs::Metadata) -> Option<EpochMs> {
    meta.modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as u64)
}

/// `dir` altındaki `.jsonl` dosyaları (derinlik sınırlı, sembolik bağlar izlenmez).
fn walk(dir: &Path, depth: usize, out: &mut Vec<(PathBuf, std::fs::Metadata)>) {
    if depth > MAX_DEPTH || out.len() >= MAX_FILES {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        if out.len() >= MAX_FILES {
            return;
        }
        let Ok(ft) = entry.file_type() else { continue };
        let path = entry.path();
        if ft.is_dir() {
            walk(&path, depth + 1, out);
        } else if ft.is_file()
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("jsonl"))
            && let Ok(meta) = entry.metadata()
        {
            out.push((path, meta));
        }
    }
}

impl CliWatcher {
    /// `root` bir `.claude` klasörüdür (içinde `projects/` bulunur).
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            files: HashMap::new(),
            parser: JsonlParser::new(),
            entries: Vec::new(),
        }
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Bellekteki kayıt sayısı (testler ve tanılama).
    #[must_use]
    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Bir dosyanın yeni satırlarını okur.
    fn read_new(&mut self, path: &Path, len: u64) {
        let state = self.files.entry(path.to_path_buf()).or_default();
        if len < state.offset {
            // Dosya kısalmış: yeniden yazılmış ya da kesilmiş. Baştan okunur;
            // daha önce görülen yanıtlar tekilleştirme anahtarıyla elenir.
            state.offset = 0;
        }
        if len == state.offset {
            return;
        }
        let offset = state.offset;
        let want = (len - offset).min(MAX_READ_PER_POLL);
        let Ok(mut f) = File::open(path) else { return };
        if f.seek(SeekFrom::Start(offset)).is_err() {
            return;
        }
        let mut buf = Vec::with_capacity(usize::try_from(want).unwrap_or(0));
        if f.take(want).read_to_end(&mut buf).is_err() {
            return;
        }
        // Yalnızca son satır sonuna kadar olan kısım işlenir; yarım satır bir
        // sonraki turda tamamlanmış hâliyle okunur.
        let consumed = match buf.iter().rposition(|b| *b == b'\n') {
            Some(i) => i + 1,
            // Tek turluk sınırdan uzun ve satır sonu olmayan bir parça: atlanır.
            None if want == MAX_READ_PER_POLL => buf.len(),
            None => 0,
        };
        if consumed == 0 {
            return;
        }
        let text = String::from_utf8_lossy(&buf[..consumed]);
        let new = self.parser.feed_text(&text);
        self.entries.extend(new);
        if let Some(s) = self.files.get_mut(path) {
            s.offset = offset + consumed as u64;
        }
    }

    /// Bir tarama turu. Bloklama yapar; asenkron koddan `spawn_blocking` ile çağrılır.
    pub fn poll(&mut self, now_ms: EpochMs) -> CliSnapshot {
        let cutoff = now_ms.saturating_sub(LOOKBACK_MS);
        let mut found = Vec::new();
        walk(&self.root.join("projects"), 0, &mut found);

        let mut last_write: Option<EpochMs> = None;
        let mut live = HashMap::with_capacity(found.len());
        for (path, meta) in found {
            let mtime = mtime_ms(&meta);
            if let Some(m) = mtime {
                last_write = Some(last_write.map_or(m, |l| l.max(m)));
                if m < cutoff {
                    // 24 saatten eski dosyalar son blokları etkileyemez.
                    continue;
                }
            }
            self.read_new(&path, meta.len());
            if let Some(s) = self.files.get(&path) {
                live.insert(path, *s);
            }
        }
        // Silinen ya da eskiyen dosyalar unutulur.
        self.files = live;
        self.entries.retain(|e| e.ts_ms >= cutoff);
        self.parser.prune_before(cutoff);

        CliSnapshot {
            session: active_session(&self.entries, now_ms),
            last_write_ms: last_write,
            files: self.files.len(),
            stats: self.parser.stats,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const H: u64 = 3_600_000;
    /// 2026-12-15T10:00:00Z
    const T0: u64 = 1_797_328_800_000;

    fn line(ts: u64, id: &str, input: u64, output: u64) -> String {
        let iso = cova_core::ai::time::format_rfc3339(ts);
        format!(
            r#"{{"type":"assistant","timestamp":"{iso}","sessionId":"s","requestId":"r-{id}","message":{{"id":"m-{id}","model":"claude-demo-model","usage":{{"input_tokens":{input},"output_tokens":{output}}}}}}}"#
        )
    }

    fn project(dir: &Path) -> PathBuf {
        let p = dir.join("projects").join("-home-demo-app");
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn append(path: &Path, text: &str) {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .unwrap();
        f.write_all(text.as_bytes()).unwrap();
        touch(path);
    }

    /// Testler sistem saatine bağlı kalmasın diye değişiklik zamanı sabitlenir.
    fn touch(path: &Path) {
        let f = std::fs::OpenOptions::new().write(true).open(path).unwrap();
        f.set_modified(UNIX_EPOCH + std::time::Duration::from_millis(T0 + H))
            .unwrap();
    }

    #[test]
    fn reads_incrementally_and_waits_for_complete_lines() {
        let tmp = tempfile::tempdir().unwrap();
        let file = project(tmp.path()).join("a.jsonl");
        append(&file, &format!("{}\n", line(T0 + 60_000, "1", 10, 20)));
        let mut w = CliWatcher::new(tmp.path().to_path_buf());

        let s = w.poll(T0 + H);
        let session = s.session.unwrap();
        assert_eq!(session.tokens.input, 10);
        assert_eq!(session.resets_at_ms, T0 + 5 * H);
        assert_eq!(s.files, 1);

        // Yarım satır: henüz sayılmaz.
        let second = line(T0 + 120_000, "2", 1, 2);
        let (head, tail) = second.split_at(30);
        append(&file, head);
        assert_eq!(w.poll(T0 + H).session.unwrap().messages, 1);
        append(&file, &format!("{tail}\n"));
        let s = w.poll(T0 + H);
        assert_eq!(s.session.unwrap().messages, 2);
        assert_eq!(s.stats.invalid, 0);
    }

    #[test]
    fn truncated_file_is_reread_without_double_counting() {
        let tmp = tempfile::tempdir().unwrap();
        let file = project(tmp.path()).join("a.jsonl");
        append(
            &file,
            &format!("{}\n{}\n", line(T0, "1", 5, 5), line(T0 + 1, "2", 5, 5)),
        );
        let mut w = CliWatcher::new(tmp.path().to_path_buf());
        assert_eq!(w.poll(T0 + H).session.unwrap().messages, 2);

        // Dosya yeniden yazıldı (kısaldı): eski yanıt yeniden sayılmamalı, yenisi eklenmeli.
        std::fs::write(&file, format!("{}\n", line(T0 + 2, "3", 7, 7))).unwrap();
        touch(&file);
        let s = w.poll(T0 + H).session.unwrap();
        assert_eq!(s.messages, 3);
        assert_eq!(s.tokens.input, 17);
    }

    #[test]
    fn walks_nested_folders_and_ignores_other_files() {
        let tmp = tempfile::tempdir().unwrap();
        let p = project(tmp.path());
        let nested = p.join("subagents");
        std::fs::create_dir_all(&nested).unwrap();
        append(
            &nested.join("b.jsonl"),
            &format!("{}\n", line(T0, "1", 1, 1)),
        );
        append(&p.join("notes.txt"), &format!("{}\n", line(T0, "2", 1, 1)));
        let mut w = CliWatcher::new(tmp.path().to_path_buf());
        let s = w.poll(T0 + H);
        assert_eq!(s.files, 1);
        assert_eq!(s.session.unwrap().messages, 1);
        assert!(s.last_write_ms.is_some());
    }

    #[test]
    fn old_entries_are_pruned_and_missing_dir_is_quiet() {
        let tmp = tempfile::tempdir().unwrap();
        let file = project(tmp.path()).join("a.jsonl");
        append(&file, &format!("{}\n", line(T0, "1", 1, 1)));
        let mut w = CliWatcher::new(tmp.path().to_path_buf());
        w.poll(T0 + H);
        assert_eq!(w.entry_count(), 1);
        // 30 saat sonra kayıt bellekten düşer, etkin blok da kalmaz.
        let s = w.poll(T0 + 30 * H);
        assert_eq!(w.entry_count(), 0);
        assert!(s.session.is_none());

        let mut none = CliWatcher::new(tmp.path().join("yok"));
        let s = none.poll(T0);
        assert_eq!(s, CliSnapshot::default());
    }
}
