//! Odak geçmişi (Odak Stüdyosu, 16 Aralık 2026).
//!
//! Tamamlanan her odak bloğu bitiş anı, süresi ve görev etiketiyle kaydedilir.
//! Dosya `focus-history.json` olarak ayar klasöründe durur ve atomik yazılır.
//! Günlük/haftalık toplamlar kullanıcının yerel saatine göre arayüzde hesaplanır;
//! burada yalnızca kayıt, budama ve hataya dayanıklı okuma vardır.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Geçmişte tutulan en eski kayıt (gün). Haftalık görünüm için fazlasıyla yeter.
pub const KEEP_DAYS: u64 = 60;
/// Dosyanın sınırsız büyümemesi için en fazla kayıt.
pub const MAX_SESSIONS: usize = 2_000;
/// Görev etiketinin en fazla karakteri (ayar şemasıyla aynı).
pub const MAX_LABEL_CHARS: usize = 80;

const DAY_S: u64 = 24 * 60 * 60;

/// Tamamlanmış bir odak bloğu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FocusSession {
    /// Bitiş anı (Unix saniye, UTC).
    #[ts(type = "number")]
    pub ended_unix_s: u64,
    /// Bloğun süresi (dakika).
    pub minutes: u16,
    /// "Bu oturum" etiketi; boş olabilir.
    #[serde(default)]
    pub label: String,
}

/// Görev etiketini tek satıra indirir, kırpar ve sınırlar.
#[must_use]
pub fn clean_label(raw: &str) -> String {
    let one_line: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    one_line.trim().chars().take(MAX_LABEL_CHARS).collect()
}

/// Milisaniyeyi en yakın dakikaya çevirir (en az 1).
#[must_use]
pub fn minutes_of(duration_ms: u64) -> u16 {
    let m = duration_ms.saturating_add(30_000) / 60_000;
    u16::try_from(m.max(1)).unwrap_or(u16::MAX)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusLog {
    sessions: Vec<FocusSession>,
}

impl FocusLog {
    /// Dosya içeriğini okur. Bozuk dosya boş geçmiş sayılır; tek tek bozuk
    /// kayıtlar atlanır ki bir satır yüzünden tüm geçmiş kaybolmasın.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Self {
        let Ok(serde_json::Value::Object(root)) = serde_json::from_slice(bytes) else {
            return Self::default();
        };
        let sessions = root
            .get("sessions")
            .and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|v| serde_json::from_value::<FocusSession>(v.clone()).ok())
                    .collect()
            })
            .unwrap_or_default();
        Self { sessions }
    }

    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        serde_json::to_vec_pretty(self).unwrap_or_default()
    }

    #[must_use]
    pub fn sessions(&self) -> &[FocusSession] {
        &self.sessions
    }

    /// Yeni bir blok ekler, eskileri budar.
    pub fn record(&mut self, mut session: FocusSession, now_unix_s: u64) {
        session.label = clean_label(&session.label);
        self.sessions.push(session);
        self.prune(now_unix_s);
    }

    /// `KEEP_DAYS`'ten eski kayıtları ve sınırı aşanları atar, sırayı korur.
    pub fn prune(&mut self, now_unix_s: u64) {
        let oldest = now_unix_s.saturating_sub(KEEP_DAYS * DAY_S);
        self.sessions.retain(|s| s.ended_unix_s >= oldest);
        self.sessions.sort_by_key(|s| s.ended_unix_s);
        if self.sessions.len() > MAX_SESSIONS {
            let extra = self.sessions.len() - MAX_SESSIONS;
            self.sessions.drain(..extra);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(ended: u64, minutes: u16, label: &str) -> FocusSession {
        FocusSession {
            ended_unix_s: ended,
            minutes,
            label: label.into(),
        }
    }

    #[test]
    fn records_prunes_and_round_trips() {
        let now = 100 * DAY_S;
        let mut log = FocusLog::default();
        log.record(s(now - 61 * DAY_S, 25, "eski"), now);
        log.record(s(now - 60, 50, "  Rapor\nyazımı  "), now);
        log.record(s(now - 3_600, 25, ""), now);
        assert_eq!(log.sessions().len(), 2, "60 günden eski kayıt atılır");
        assert_eq!(log.sessions()[0].label, "", "sıralı");
        assert_eq!(log.sessions()[1].label, "Rapor yazımı");
        let back = FocusLog::parse(&log.to_json());
        assert_eq!(back, log);
    }

    #[test]
    fn corrupt_files_and_entries_are_tolerated() {
        assert_eq!(FocusLog::parse(b"not json"), FocusLog::default());
        let log = FocusLog::parse(
            br#"{"sessions":[{"endedUnixS":5,"minutes":25},{"bad":1},{"endedUnixS":9,"minutes":50,"label":"x"}]}"#,
        );
        assert_eq!(log.sessions().len(), 2);
        assert_eq!(log.sessions()[0].label, "");
    }

    #[test]
    fn caps_the_number_of_sessions() {
        let mut log = FocusLog::default();
        for i in 0..(MAX_SESSIONS as u64 + 5) {
            log.record(s(1_000 + i, 25, ""), 1_000 + i);
        }
        assert_eq!(log.sessions().len(), MAX_SESSIONS);
        assert_eq!(log.sessions()[0].ended_unix_s, 1_005, "en eskiler atılır");
    }

    #[test]
    fn labels_and_minutes_are_normalized() {
        let long = "a".repeat(200);
        assert_eq!(clean_label(&long).chars().count(), MAX_LABEL_CHARS);
        assert_eq!(clean_label("\tİş\r\n"), "İş");
        assert_eq!(minutes_of(25 * 60_000), 25);
        assert_eq!(minutes_of(1), 1);
        assert_eq!(minutes_of(89_000), 1);
        assert_eq!(minutes_of(91_000), 2);
    }
}
