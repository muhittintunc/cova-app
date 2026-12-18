//! Claude Code oturum dosyalarının (`projects/<proje>/<oturum>.jsonl`) toleranslı
//! ayrıştırıcısı (ARCHITECTURE.md §8.A).
//!
//! Her satır bağımsız bir JSON nesnesidir. Yalnızca `message.usage` taşıyan asistan
//! satırları sayılır; bozuk, yarım veya tanınmayan satırlar atlanır ve sayılır, hiçbir
//! satır ayrıştırıcıyı durdurmaz. Claude Code aynı yanıtı birden çok satıra (ve
//! devam ettirilen oturumlarda birden çok dosyaya) yazabildiği için `message.id` +
//! `requestId` ile tekilleştirme yapılır.
//!
//! Aşama 2: satırlar ayrıca oturum durumu için olay olarak okunur
//! ([`super::status`]) ve kullanım kaydına satırın `cwd` alanından proje adı eklenir.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use serde_json::Value;

use super::status::{EventKind, SessionEvent};
use super::time::parse_rfc3339;
use crate::model::{EpochMs, TokenCounts};

/// Bir satırdan çıkan kullanım kaydı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageEntry {
    pub ts_ms: EpochMs,
    pub session_id: Option<String>,
    pub model: Option<String>,
    /// Satırın `cwd` alanının son parçası (proje klasörünün adı).
    pub project: Option<String>,
    pub tokens: TokenCounts,
}

/// Bir satırın ayrıştırma sonucu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineResult {
    pub usage: Option<UsageEntry>,
    pub event: Option<SessionEvent>,
}

/// Ayrıştırma sayaçları (tanılama ve testler için).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ParseStats {
    /// Boş olmayan satırlar.
    pub lines: u64,
    /// Kullanım kaydına dönüşen satırlar.
    pub entries: u64,
    /// Geçerli JSON ama kullanım taşımayan satırlar (kullanıcı mesajı, özet vb.).
    pub ignored: u64,
    /// JSON olmayan, yarım ya da zaman damgası okunamayan satırlar.
    pub invalid: u64,
    /// Daha önce görülmüş yanıtın tekrarı.
    pub duplicates: u64,
}

/// Durumlu ayrıştırıcı: tekilleştirme anahtarlarını dosyalar arasında hatırlar.
#[derive(Debug, Default)]
pub struct JsonlParser {
    /// Anahtarın özeti → kaydın zamanı (eski anahtarları budamak için). 92
    /// günlük geçmişte bellek az kalsın diye metin değil 64 bit özet tutulur.
    seen: HashMap<u64, EpochMs>,
    pub stats: ParseStats,
}

fn u64_at(v: &Value, key: &str) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or(0)
}

fn str_at<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

/// `C:\Users\a\cova-app` veya `/home/a/cova-app` → `cova-app`.
#[must_use]
pub fn project_name(cwd: &str) -> Option<String> {
    cwd.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn key_hash(mid: &str, rid: &str) -> u64 {
    let mut h = DefaultHasher::new();
    mid.hash(&mut h);
    rid.hash(&mut h);
    h.finish()
}

fn content_has(message: &Value, block_type: &str) -> bool {
    message
        .get("content")
        .and_then(Value::as_array)
        .is_some_and(|blocks| {
            blocks
                .iter()
                .any(|b| b.get("type").and_then(Value::as_str) == Some(block_type))
        })
}

/// Satırın oturum durumu için anlamı (varsa).
fn event_kind(v: &Value) -> Option<EventKind> {
    let message = v.get("message")?;
    match str_at(v, "type")? {
        "user" => {
            if content_has(message, "tool_result") {
                Some(EventKind::ToolResult)
            } else if v.get("isMeta").and_then(Value::as_bool) == Some(true) {
                None
            } else {
                Some(EventKind::UserPrompt)
            }
        }
        "assistant" => {
            if str_at(message, "model") == Some("<synthetic>") {
                return None;
            }
            if content_has(message, "tool_use")
                || str_at(message, "stop_reason") == Some("tool_use")
            {
                Some(EventKind::AssistantToolUse)
            } else {
                Some(EventKind::AssistantText)
            }
        }
        _ => None,
    }
}

impl JsonlParser {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Tek satırı işler. Sayılacak bir kullanım varsa döndürür.
    pub fn feed_line(&mut self, line: &str) -> Option<UsageEntry> {
        self.feed(line).usage
    }

    /// Tek satırı işler: kullanım kaydı ve oturum olayı.
    pub fn feed(&mut self, line: &str) -> LineResult {
        let line = line.trim();
        if line.is_empty() {
            return LineResult::default();
        }
        self.stats.lines += 1;
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            self.stats.invalid += 1;
            return LineResult::default();
        };
        let ts = str_at(&v, "timestamp").and_then(parse_rfc3339);
        let project = str_at(&v, "cwd").and_then(project_name);
        let event = match (event_kind(&v), ts) {
            (Some(kind), Some(ts_ms)) => Some(SessionEvent {
                ts_ms,
                kind,
                session_id: str_at(&v, "sessionId").map(str::to_owned),
                project: project.clone(),
            }),
            _ => None,
        };
        let usage = self.usage_of(&v, ts, project);
        LineResult { usage, event }
    }

    fn usage_of(
        &mut self,
        v: &Value,
        ts: Option<EpochMs>,
        project: Option<String>,
    ) -> Option<UsageEntry> {
        let Some(message) = v.get("message").filter(|m| m.is_object()) else {
            self.stats.ignored += 1;
            return None;
        };
        let Some(usage) = message.get("usage").filter(|u| u.is_object()) else {
            self.stats.ignored += 1;
            return None;
        };
        let model = str_at(message, "model").map(str::to_owned);
        // Claude Code'un yerel olarak ürettiği sahte yanıtlar API kullanımı değildir.
        if model.as_deref() == Some("<synthetic>") {
            self.stats.ignored += 1;
            return None;
        }
        let Some(ts_ms) = ts else {
            self.stats.invalid += 1;
            return None;
        };
        let tokens = TokenCounts {
            input: u64_at(usage, "input_tokens"),
            output: u64_at(usage, "output_tokens"),
            cache_creation: u64_at(usage, "cache_creation_input_tokens"),
            cache_read: u64_at(usage, "cache_read_input_tokens"),
        };
        if tokens.total() == 0 {
            self.stats.ignored += 1;
            return None;
        }
        if let (Some(mid), Some(rid)) = (str_at(message, "id"), str_at(v, "requestId")) {
            let key = key_hash(mid, rid);
            if self.seen.contains_key(&key) {
                self.stats.duplicates += 1;
                return None;
            }
            self.seen.insert(key, ts_ms);
        }
        self.stats.entries += 1;
        Some(UsageEntry {
            ts_ms,
            session_id: str_at(v, "sessionId").map(str::to_owned),
            model,
            project,
            tokens,
        })
    }

    /// Bir metin parçasındaki tüm satırları işler.
    pub fn feed_text(&mut self, text: &str) -> Vec<UsageEntry> {
        text.lines().filter_map(|l| self.feed_line(l)).collect()
    }

    /// `before_ms`'ten eski tekilleştirme anahtarlarını unutur (bellek sınırı).
    pub fn prune_before(&mut self, before_ms: EpochMs) {
        self.seen.retain(|_, ts| *ts >= before_ms);
    }

    #[must_use]
    pub fn remembered_keys(&self) -> usize {
        self.seen.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(id: &str, req: &str, ts: &str, input: u64, output: u64) -> String {
        format!(
            r#"{{"type":"assistant","timestamp":"{ts}","sessionId":"s1","requestId":"{req}","message":{{"id":"{id}","model":"claude-demo-model","usage":{{"input_tokens":{input},"output_tokens":{output},"cache_creation_input_tokens":10,"cache_read_input_tokens":100}}}}}}"#
        )
    }

    #[test]
    fn parses_assistant_usage() {
        let mut p = JsonlParser::new();
        let e = p
            .feed_line(&line("m1", "r1", "2026-12-15T10:00:00Z", 5, 7))
            .unwrap_or_else(|| unreachable!());
        assert_eq!(e.tokens.input, 5);
        assert_eq!(e.tokens.output, 7);
        assert_eq!(e.tokens.cache_creation, 10);
        assert_eq!(e.tokens.cache_read, 100);
        assert_eq!(e.model.as_deref(), Some("claude-demo-model"));
        assert_eq!(e.session_id.as_deref(), Some("s1"));
    }

    #[test]
    fn tolerates_garbage_and_counts_it() {
        let mut p = JsonlParser::new();
        let text = format!(
            "not json\n{{\"type\":\"user\",\"message\":{{\"role\":\"user\"}}}}\n\n{{\"half\":\n{}\n{{\"message\":{{\"usage\":{{\"input_tokens\":1}}}}}}\n",
            line("m1", "r1", "2026-12-15T10:00:00Z", 1, 1)
        );
        let out = p.feed_text(&text);
        assert_eq!(out.len(), 1);
        assert_eq!(p.stats.lines, 5);
        assert_eq!(p.stats.invalid, 3, "not json, half line, missing timestamp");
        assert_eq!(p.stats.ignored, 1);
    }

    #[test]
    fn deduplicates_by_message_and_request() {
        let mut p = JsonlParser::new();
        let a = line("m1", "r1", "2026-12-15T10:00:00Z", 1, 1);
        let b = line("m2", "r2", "2026-12-15T10:01:00Z", 1, 1);
        assert_eq!(p.feed_text(&format!("{a}\n{a}\n{b}\n")).len(), 2);
        assert_eq!(p.stats.duplicates, 1);
        // Başka bir dosyada aynı yanıt yine sayılmaz.
        assert!(p.feed_line(&a).is_none());
    }

    #[test]
    fn skips_synthetic_and_empty_usage() {
        let mut p = JsonlParser::new();
        let synthetic = r#"{"timestamp":"2026-12-15T10:00:00Z","message":{"model":"<synthetic>","usage":{"input_tokens":0,"output_tokens":0}}}"#;
        assert!(p.feed_line(synthetic).is_none());
        let zero = r#"{"timestamp":"2026-12-15T10:00:00Z","message":{"model":"x","usage":{"input_tokens":0}}}"#;
        assert!(p.feed_line(zero).is_none());
        assert_eq!(p.stats.ignored, 2);
    }

    #[test]
    fn project_comes_from_cwd() {
        assert_eq!(
            project_name("/home/a/cova-app/").as_deref(),
            Some("cova-app")
        );
        assert_eq!(
            project_name("C:\\Users\\a\\cova-app").as_deref(),
            Some("cova-app")
        );
        assert_eq!(project_name("/"), None);
        let mut p = JsonlParser::new();
        let l = r#"{"type":"assistant","cwd":"/w/site","timestamp":"2026-12-15T10:00:00Z","message":{"model":"m","usage":{"input_tokens":3}}}"#;
        assert_eq!(p.feed_line(l).unwrap().project.as_deref(), Some("site"));
    }

    #[test]
    fn events_are_read_for_session_status() {
        let mut p = JsonlParser::new();
        let ts = "2026-12-15T10:00:00Z";
        let kind = |p: &mut JsonlParser, l: String| p.feed(&l).event.map(|e| e.kind);
        assert_eq!(
            kind(
                &mut p,
                format!(
                    r#"{{"type":"user","timestamp":"{ts}","message":{{"role":"user","content":"selam"}}}}"#
                )
            ),
            Some(EventKind::UserPrompt)
        );
        assert_eq!(
            kind(
                &mut p,
                format!(
                    r#"{{"type":"user","timestamp":"{ts}","message":{{"role":"user","content":[{{"type":"tool_result","content":"ok"}}]}}}}"#
                )
            ),
            Some(EventKind::ToolResult)
        );
        assert_eq!(
            kind(
                &mut p,
                format!(
                    r#"{{"type":"assistant","timestamp":"{ts}","message":{{"model":"m","content":[{{"type":"tool_use","name":"Bash"}}],"stop_reason":null}}}}"#
                )
            ),
            Some(EventKind::AssistantToolUse)
        );
        assert_eq!(
            kind(
                &mut p,
                format!(
                    r#"{{"type":"assistant","timestamp":"{ts}","message":{{"model":"m","content":[{{"type":"text","text":"bitti"}}],"stop_reason":"end_turn"}}}}"#
                )
            ),
            Some(EventKind::AssistantText)
        );
        assert_eq!(
            kind(
                &mut p,
                format!(r#"{{"type":"summary","timestamp":"{ts}","summary":"x"}}"#)
            ),
            None
        );
        assert_eq!(
            kind(
                &mut p,
                format!(
                    r#"{{"type":"user","isMeta":true,"timestamp":"{ts}","message":{{"content":"x"}}}}"#
                )
            ),
            None
        );
    }

    #[test]
    fn prune_forgets_old_keys() {
        let mut p = JsonlParser::new();
        p.feed_line(&line("m1", "r1", "1970-01-01T00:00:01Z", 1, 1));
        p.feed_line(&line("m2", "r2", "1970-01-01T00:00:09Z", 1, 1));
        p.prune_before(5_000);
        assert_eq!(p.remembered_keys(), 1);
    }
}
