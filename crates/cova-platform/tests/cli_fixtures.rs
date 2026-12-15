//! Örnek `.claude` klasörüyle uçtan uca CLI izleyici testleri.
//!
//! Fixture'lar `tests/fixtures/claude/` altındadır ve Claude Code'un
//! `projects/<klasör>/<oturum>.jsonl` düzenini taklit eder: özet ve kullanıcı
//! satırları, akış tekrarı, bozuk JSON, `<synthetic>` yanıt, sıfır kullanım,
//! okunamayan zaman, yarım kalmış son satır ve `+03:00` ofsetli zaman.
//! `demo-session-a.jsonl` bilerek satır sonu olmadan biter (yarım satır testi);
//! düzenleyicinin sona satır sonu eklememesine dikkat edin.

use std::io::Write;
use std::path::{Path, PathBuf};

use cova_core::ai::time::parse_rfc3339;
use cova_platform::ai::cli_watcher::CliWatcher;

const H: u64 = 3_600_000;

fn ms(s: &str) -> u64 {
    parse_rfc3339(s).unwrap_or_else(|| unreachable!("geçersiz test zamanı: {s}"))
}

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/claude")
}

/// Fixture'ı geçici bir klasöre kopyalar (dosya zamanları taze olsun, ekleme yapılabilsin).
fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap_or_else(|e| unreachable!("{e}"));
    for entry in std::fs::read_dir(from).unwrap_or_else(|e| unreachable!("{e}")) {
        let entry = entry.unwrap_or_else(|e| unreachable!("{e}"));
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap_or_else(|e| unreachable!("{e}"));
        }
    }
}

fn temp_claude() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap_or_else(|e| unreachable!("{e}"));
    copy_tree(&fixture_root(), dir.path());
    dir
}

#[test]
fn fixture_tree_yields_the_active_five_hour_block() {
    let dir = temp_claude();
    let mut w = CliWatcher::new(dir.path().to_path_buf());
    let now = ms("2026-12-15T12:00:00Z");
    let snap = w.poll(now);

    assert_eq!(snap.files, 2, "README.txt sayılmamalı");
    let s = snap
        .session
        .unwrap_or_else(|| unreachable!("etkin blok bekleniyordu"));
    // 02:10'daki kayıt önceki bloktadır (02:00–07:00). Etkin blok 09:00'da başlar.
    assert_eq!(s.block_started_at_ms, ms("2026-12-15T09:00:00Z"));
    assert_eq!(s.resets_at_ms, ms("2026-12-15T14:00:00Z"));
    // 14:05+03:00 = 11:05Z.
    assert_eq!(s.last_activity_ms, ms("2026-12-15T11:05:00Z"));
    assert_eq!(
        s.messages, 3,
        "tekrar, synthetic ve sıfır kullanım sayılmaz"
    );
    assert_eq!(s.tokens.input, 1200 + 800 + 300);
    assert_eq!(s.tokens.output, 340 + 1500 + 700);
    assert_eq!(s.tokens.cache_creation, 5000 + 100);
    assert_eq!(s.tokens.cache_read, 20000 + 4000);
    assert_eq!(s.model.as_deref(), Some("claude-demo-model-mini"));
    assert_eq!(s.resets_at_ms - now, 2 * H, "geri sayım 2 saat");

    let st = snap.stats;
    assert_eq!(st.entries, 4);
    assert_eq!(st.duplicates, 1);
    assert!(st.invalid >= 2, "bozuk JSON ve okunamayan zaman: {st:?}");
    assert!(st.ignored >= 4, "özet, kullanıcı, synthetic, sıfır: {st:?}");
    assert!(snap.last_write_ms.is_some());
}

#[test]
fn no_active_block_after_reset() {
    let dir = temp_claude();
    let mut w = CliWatcher::new(dir.path().to_path_buf());
    let snap = w.poll(ms("2026-12-15T14:00:00Z"));
    assert!(snap.session.is_none(), "14:00'te blok kapanmış olmalı");
}

#[test]
fn appended_lines_are_read_incrementally_and_half_lines_wait() {
    let dir = temp_claude();
    let mut w = CliWatcher::new(dir.path().to_path_buf());
    let now = ms("2026-12-15T12:00:00Z");
    let before = w.poll(now).session.map_or(0, |s| s.messages);

    let file = dir
        .path()
        .join("projects/C--Users-demo-cova-app/5f2c1a90-demo-session-a.jsonl");
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(&file)
        .unwrap_or_else(|e| unreachable!("{e}"));
    // Yarım kalan satırı tamamla, ardından yarım bir satır daha başlat.
    write!(
        f,
        "\"output_tokens\":20}}}}}}\n{{\"type\":\"assistant\",\"timestamp\":\"2026-12-15T11:50:00Z\""
    )
    .unwrap_or_else(|e| unreachable!("{e}"));
    drop(f);

    let snap = w.poll(now);
    let s = snap.session.unwrap_or_else(|| unreachable!());
    assert_eq!(s.messages, before + 1, "tamamlanan satır bir kez sayılır");
    assert_eq!(s.last_activity_ms, ms("2026-12-15T11:05:00Z"));
}

#[test]
fn missing_projects_folder_is_not_an_error() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| unreachable!("{e}"));
    let mut w = CliWatcher::new(dir.path().join("does-not-exist"));
    let snap = w.poll(ms("2026-12-15T12:00:00Z"));
    assert!(snap.session.is_none());
    assert_eq!(snap.files, 0);
}
