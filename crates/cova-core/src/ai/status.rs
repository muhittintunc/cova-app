//! Claude Code oturum durumu (Aşama 2).
//!
//! Claude Code, oturum dosyasına her olayı bir satır olarak yazar. Son olayın
//! türüne ve yaşına bakılarak oturumun evresi **tahmin edilir**:
//!
//! - Kullanıcı mesajı ya da araç sonucu yazıldıysa model çalışıyordur.
//! - Son olay bir araç çağrısıysa ve [`TOOL_GRACE_MS`] içinde sonucu gelmediyse,
//!   Claude Code büyük olasılıkla izin soruyordur (onay bekliyor). Uzun süren bir
//!   komut da bu sınıfa düşer; bu bilinen bir sınırdır (§27).
//! - Son olay metin yanıtıysa ve [`TEXT_GRACE_MS`] boyunca yeni satır gelmediyse
//!   sıra bitmiştir (tamamlandı).
//! - [`STATUS_MAX_AGE_MS`]'ten eski oturumlar gösterilmez.

use crate::model::{CliStatus, EpochMs, SessionPhase};

/// Bu süreden eski son olay için durum gösterilmez.
pub const STATUS_MAX_AGE_MS: EpochMs = 30 * 60 * 1000;
/// Araç çağrısından sonra sonuç bu süre içinde gelmezse onay bekleniyor sayılır.
pub const TOOL_GRACE_MS: EpochMs = 15_000;
/// Metin yanıtından sonra bu süre yeni satır gelmezse sıra bitmiş sayılır.
pub const TEXT_GRACE_MS: EpochMs = 8_000;
/// Kullanıcı mesajından sonra bu süre yanıt gelmezse oturum sessiz kalmış sayılır.
pub const PROMPT_MAX_MS: EpochMs = 10 * 60 * 1000;

/// Bir satırdan çıkarılan olay türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// Kullanıcının yazdığı istem.
    UserPrompt,
    /// Bir aracın sonucu modele döndü.
    ToolResult,
    /// Model bir araç çağırdı.
    AssistantToolUse,
    /// Model metin (veya düşünce) yazdı.
    AssistantText,
}

/// Oturum dosyasındaki son anlamlı olay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionEvent {
    pub ts_ms: EpochMs,
    pub kind: EventKind,
    pub session_id: Option<String>,
    pub project: Option<String>,
}

/// Son olaydan oturum evresi.
#[must_use]
pub fn classify(event: &SessionEvent, now_ms: EpochMs) -> Option<CliStatus> {
    let age = now_ms.saturating_sub(event.ts_ms);
    if age > STATUS_MAX_AGE_MS {
        return None;
    }
    let phase = match event.kind {
        EventKind::UserPrompt | EventKind::ToolResult => {
            if age > PROMPT_MAX_MS {
                return None;
            }
            SessionPhase::Working
        }
        EventKind::AssistantToolUse if age <= TOOL_GRACE_MS => SessionPhase::Working,
        EventKind::AssistantToolUse => SessionPhase::AwaitingApproval,
        EventKind::AssistantText if age <= TEXT_GRACE_MS => SessionPhase::Working,
        EventKind::AssistantText => SessionPhase::Done,
    };
    Some(CliStatus {
        phase,
        project: event.project.clone(),
        since_ms: event.ts_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(kind: EventKind, ts: EpochMs) -> SessionEvent {
        SessionEvent {
            ts_ms: ts,
            kind,
            session_id: Some("s".into()),
            project: Some("cova-app".into()),
        }
    }

    fn phase(kind: EventKind, age: EpochMs) -> Option<SessionPhase> {
        let now = 100 * 60 * 1000;
        classify(&ev(kind, now - age), now).map(|s| s.phase)
    }

    #[test]
    fn phases_follow_last_event_and_age() {
        use EventKind::*;
        use SessionPhase::*;
        assert_eq!(phase(UserPrompt, 1_000), Some(Working));
        assert_eq!(phase(ToolResult, 60_000), Some(Working));
        assert_eq!(phase(UserPrompt, PROMPT_MAX_MS + 1), None);
        assert_eq!(phase(AssistantToolUse, 5_000), Some(Working));
        assert_eq!(phase(AssistantToolUse, 20_000), Some(AwaitingApproval));
        assert_eq!(phase(AssistantText, 2_000), Some(Working));
        assert_eq!(phase(AssistantText, 9_000), Some(Done));
        assert_eq!(phase(AssistantText, STATUS_MAX_AGE_MS + 1), None);
    }

    #[test]
    fn status_carries_project() {
        let s = classify(&ev(EventKind::AssistantText, 0), 60_000).unwrap();
        assert_eq!(s.project.as_deref(), Some("cova-app"));
        assert_eq!(s.since_ms, 0);
    }
}
