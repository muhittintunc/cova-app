//! Claude Code kullanım geçmişi (Aşama 2, AI Kullanım Paneli).
//!
//! Oturum dosyalarından okunan her kayıt, saat başına (UTC) + proje + model
//! anahtarlı bir kovaya eklenir. Günlük, haftalık ve aylık özetler arayüzde
//! kullanıcının yerel saatine göre bu kovalardan toplanır; böylece saat dilimi
//! kararı tek yerde (arayüzde) kalır. Geçmiş [`HISTORY_LOOKBACK_MS`] ile sınırlıdır.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::jsonl::UsageEntry;
use super::pricing::cost_micros;
use super::time::floor_to_hour;
use crate::model::{EpochMs, TokenCounts};

/// Geçmişin kapsadığı süre: 92 gün (üç takvim ayını kapsar).
pub const HISTORY_LOOKBACK_MS: EpochMs = 92 * 24 * 60 * 60 * 1000;

/// Adı okunamayan proje/model için kullanılan ad (arayüz çevirir).
pub const UNKNOWN: &str = "?";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Acc {
    tokens: TokenCounts,
    messages: u32,
}

/// Saatlik kova (arayüze giden biçim).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryBucket {
    /// Saatin başlangıcı (UTC, ms).
    #[ts(type = "number")]
    pub hour_ms: EpochMs,
    pub project: String,
    pub model: String,
    pub tokens: TokenCounts,
    pub messages: u32,
    /// Tahmini API liste fiyatı, mikro dolar; model tanınmıyorsa `None`.
    #[ts(type = "number | null")]
    pub cost_usd_micros: Option<u64>,
}

/// `ai_usage_history` komutunun yanıtı.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UsageHistoryView {
    pub buckets: Vec<HistoryBucket>,
    /// En eski kovanın başlangıcı (kapsanan dönem).
    #[ts(type = "number")]
    pub since_ms: EpochMs,
    #[ts(type = "number")]
    pub generated_at_ms: EpochMs,
    /// Taranan oturum dosyası sayısı.
    pub files: u32,
}

/// Saatlik kovalar.
#[derive(Debug, Clone, Default)]
pub struct UsageHistory {
    buckets: BTreeMap<(EpochMs, String, String), Acc>,
}

impl UsageHistory {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, e: &UsageEntry) {
        let key = (
            floor_to_hour(e.ts_ms),
            e.project.clone().unwrap_or_else(|| UNKNOWN.to_owned()),
            e.model.clone().unwrap_or_else(|| UNKNOWN.to_owned()),
        );
        let acc = self.buckets.entry(key).or_default();
        acc.tokens.input = acc.tokens.input.saturating_add(e.tokens.input);
        acc.tokens.output = acc.tokens.output.saturating_add(e.tokens.output);
        acc.tokens.cache_creation = acc
            .tokens
            .cache_creation
            .saturating_add(e.tokens.cache_creation);
        acc.tokens.cache_read = acc.tokens.cache_read.saturating_add(e.tokens.cache_read);
        acc.messages = acc.messages.saturating_add(1);
    }

    /// `before_ms`'ten eski saatleri siler.
    pub fn prune_before(&mut self, before_ms: EpochMs) {
        let cut = floor_to_hour(before_ms);
        self.buckets.retain(|(h, _, _), _| *h >= cut);
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.buckets.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buckets.is_empty()
    }

    /// Arayüze gidecek görünüm.
    #[must_use]
    pub fn view(&self, now_ms: EpochMs, files: u32) -> UsageHistoryView {
        let buckets: Vec<HistoryBucket> = self
            .buckets
            .iter()
            .map(|((hour_ms, project, model), acc)| HistoryBucket {
                hour_ms: *hour_ms,
                project: project.clone(),
                model: model.clone(),
                tokens: acc.tokens,
                messages: acc.messages,
                cost_usd_micros: cost_micros(model, &acc.tokens),
            })
            .collect();
        UsageHistoryView {
            since_ms: buckets.first().map_or(now_ms, |b| b.hour_ms),
            buckets,
            generated_at_ms: now_ms,
            files,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: EpochMs = 3_600_000;

    fn e(ts: EpochMs, project: Option<&str>, model: &str, input: u64) -> UsageEntry {
        UsageEntry {
            ts_ms: ts,
            session_id: None,
            model: Some(model.into()),
            project: project.map(str::to_owned),
            tokens: TokenCounts {
                input,
                output: 10,
                cache_creation: 0,
                cache_read: 0,
            },
        }
    }

    #[test]
    fn groups_by_hour_project_and_model() {
        let mut h = UsageHistory::new();
        h.add(&e(10 * H + 5, Some("a"), "claude-opus-5-5", 100));
        h.add(&e(10 * H + 900_000, Some("a"), "claude-opus-5-5", 200));
        h.add(&e(10 * H + 1, Some("b"), "claude-opus-5-5", 1));
        h.add(&e(11 * H, Some("a"), "claude-sonnet-5-5", 1));
        h.add(&e(11 * H, None, "x", 1));
        let v = h.view(12 * H, 3);
        assert_eq!(v.buckets.len(), 4);
        let first = &v.buckets[0];
        assert_eq!(first.hour_ms, 10 * H);
        assert_eq!(first.project, "a");
        assert_eq!(first.tokens.input, 300);
        assert_eq!(first.messages, 2);
        assert!(first.cost_usd_micros.is_some());
        let unknown = v.buckets.iter().find(|b| b.project == UNKNOWN).unwrap();
        assert_eq!(unknown.cost_usd_micros, None, "tanınmayan model");
        assert_eq!(v.since_ms, 10 * H);
        assert_eq!(v.files, 3);
    }

    #[test]
    fn prune_drops_old_hours() {
        let mut h = UsageHistory::new();
        h.add(&e(H, Some("a"), "m", 1));
        h.add(&e(5 * H, Some("a"), "m", 1));
        h.prune_before(3 * H + 10);
        assert_eq!(h.len(), 1);
        assert!(!h.is_empty());
        assert_eq!(UsageHistory::new().view(7, 0).since_ms, 7);
    }
}
