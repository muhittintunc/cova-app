//! 5 saatlik kullanım blokları (ARCHITECTURE.md §8.A).
//!
//! Claude aboneliklerinde oturum limiti, ilk mesajla başlayan 5 saatlik pencerelerle
//! sayılır. Yerel kayıtlardan bu pencere şöyle tahmin edilir (ccusage ile aynı yöntem):
//! kayıtlar zamana göre sıralanır; bir blok ilk kaydın saat başına yuvarlanmış anında
//! başlar ve 5 saat sürer; blok bittikten sonra gelen ilk kayıt yeni bir blok açar.
//! Bu, sunucunun gerçek penceresinin bir tahminidir; kesin değer tarayıcı köprüsünden gelir.

use super::CLAUDE_PROVIDER;
use super::jsonl::UsageEntry;
use super::time::floor_to_hour;
use crate::model::{
    AiUsage, CliSession, Confidence, DataSource, EpochMs, TokenCounts, UsageWindowKind,
};

/// Blok süresi.
pub const BLOCK_MS: u64 = 5 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub start_ms: EpochMs,
    pub end_ms: EpochMs,
    pub last_ms: EpochMs,
    pub tokens: TokenCounts,
    pub messages: u32,
    pub model: Option<String>,
}

impl Block {
    fn open(e: &UsageEntry) -> Self {
        let start_ms = floor_to_hour(e.ts_ms);
        Self {
            start_ms,
            end_ms: start_ms + BLOCK_MS,
            last_ms: e.ts_ms,
            tokens: e.tokens,
            messages: 1,
            model: e.model.clone(),
        }
    }

    fn push(&mut self, e: &UsageEntry) {
        self.last_ms = self.last_ms.max(e.ts_ms);
        self.tokens.add(&e.tokens);
        self.messages = self.messages.saturating_add(1);
        if e.model.is_some() {
            self.model.clone_from(&e.model);
        }
    }

    /// `now_ms` anında hâlâ açık mı.
    #[must_use]
    pub fn is_active(&self, now_ms: EpochMs) -> bool {
        now_ms < self.end_ms
    }
}

/// Kayıtları bloklara ayırır. Girdi sırası önemli değildir.
#[must_use]
pub fn build_blocks(entries: &[UsageEntry]) -> Vec<Block> {
    let mut sorted: Vec<&UsageEntry> = entries.iter().collect();
    sorted.sort_by_key(|e| e.ts_ms);
    let mut blocks: Vec<Block> = Vec::new();
    for e in sorted {
        match blocks.last_mut() {
            Some(b) if e.ts_ms < b.end_ms => b.push(e),
            _ => blocks.push(Block::open(e)),
        }
    }
    blocks
}

/// Etkin bloğun özeti; açık blok yoksa `None`.
#[must_use]
pub fn active_session(entries: &[UsageEntry], now_ms: EpochMs) -> Option<CliSession> {
    build_blocks(entries)
        .into_iter()
        .rev()
        .find(|b| b.is_active(now_ms) && b.start_ms <= now_ms)
        .map(|b| CliSession {
            block_started_at_ms: b.start_ms,
            resets_at_ms: b.end_ms,
            last_activity_ms: b.last_ms,
            tokens: b.tokens,
            messages: b.messages,
            model: b.model,
        })
}

/// Oturumu birleştiriciye gidecek tahmini okumaya çevirir. Yüzde burada
/// hesaplanmaz; bütçe tanımlıysa birleştirici ekler.
#[must_use]
pub fn session_usage(session: &CliSession, observed_at_ms: EpochMs) -> AiUsage {
    let mut u = AiUsage::new(
        CLAUDE_PROVIDER,
        UsageWindowKind::Session5h,
        DataSource::LocalCli,
        Confidence::Estimated,
        observed_at_ms,
    );
    u.tokens = Some(session.tokens);
    u.resets_at_ms = Some(session.resets_at_ms);
    u
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: u64 = 3_600_000;

    fn entry(ts: u64, input: u64) -> UsageEntry {
        UsageEntry {
            ts_ms: ts,
            session_id: None,
            model: Some("m".into()),
            project: None,
            tokens: TokenCounts {
                input,
                output: 1,
                cache_creation: 0,
                cache_read: 0,
            },
        }
    }

    #[test]
    fn block_starts_on_the_hour_and_lasts_five_hours() {
        let base = 100 * H;
        let blocks = build_blocks(&[entry(base + 25 * 60_000, 10), entry(base + 4 * H, 5)]);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].start_ms, base);
        assert_eq!(blocks[0].end_ms, base + 5 * H);
        assert_eq!(blocks[0].tokens.input, 15);
        assert_eq!(blocks[0].messages, 2);
    }

    #[test]
    fn entry_after_block_end_opens_new_block() {
        let base = 100 * H;
        let blocks = build_blocks(&[
            entry(base + 6 * H, 1),
            entry(base, 1),
            entry(base + 4 * H, 1),
        ]);
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[1].start_ms, base + 6 * H);
    }

    #[test]
    fn active_session_reports_reset_time() {
        let base = 100 * H;
        let entries = [entry(base + 30 * 60_000, 10), entry(base + 2 * H, 20)];
        let s = active_session(&entries, base + 3 * H).unwrap_or_else(|| unreachable!());
        assert_eq!(s.resets_at_ms, base + 5 * H);
        assert_eq!(s.last_activity_ms, base + 2 * H);
        assert_eq!(s.tokens.input, 30);
        assert!(active_session(&entries, base + 5 * H).is_none());
        assert!(active_session(&[], base).is_none());
    }

    #[test]
    fn session_usage_is_estimated_local_cli() {
        let s = active_session(&[entry(0, 1)], 1).unwrap_or_else(|| unreachable!());
        let u = session_usage(&s, 1);
        assert_eq!(u.source, DataSource::LocalCli);
        assert_eq!(u.confidence, Confidence::Estimated);
        assert_eq!(u.used_pct, None);
        assert_eq!(u.resets_at_ms, Some(BLOCK_MS));
    }
}
