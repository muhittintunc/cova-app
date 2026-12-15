//! Köprü mesaj protokolü, sürüm 1 (ARCHITECTURE.md §9.4).
//!
//! Her mesaj bir zarftır: `{"v":1,"type":"…","id":"…","ts":…,"body":{…}}`.
//! Bilinmeyen alanlar yok sayılır; geçersiz mesajlar bağlantıyı kapatmaz,
//! yalnızca reddedilir. Yüzdeler 0–100 aralığına kırpılır.

use serde::Serialize;
use serde_json::{Value, json};

use crate::ai::CLAUDE_PROVIDER;
use crate::ai::time::parse_rfc3339;
use crate::model::{AiUsage, Confidence, DataSource, EpochMs, UsageWindowKind};

pub const PROTOCOL_VERSION: u64 = 1;
const MAX_WINDOWS: usize = 16;
const MAX_LABEL: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolError {
    NotJson,
    BadVersion,
    MissingType,
    BadBody(&'static str),
}

impl ProtocolError {
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotJson => "not_json",
            Self::BadVersion => "bad_version",
            Self::MissingType => "missing_type",
            Self::BadBody(_) => "bad_body",
        }
    }

    #[must_use]
    pub fn message(&self) -> &'static str {
        match self {
            Self::NotJson => "message is not JSON",
            Self::BadVersion => "unsupported protocol version",
            Self::MissingType => "missing type",
            Self::BadBody(m) => m,
        }
    }
}

/// Uzantının bildirdiği bir kullanım penceresi.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowReading {
    pub kind: UsageWindowKind,
    pub label: Option<String>,
    pub used_pct: f32,
    pub resets_at_ms: Option<EpochMs>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageSource {
    /// claude.ai/settings/usage sayfası: kesin.
    UsagePage,
    /// Sohbet sayfasındaki limit uyarısı: yaklaşık.
    ChatBanner,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UsageUpdate {
    pub plan: Option<String>,
    pub windows: Vec<WindowReading>,
    pub source: UsageSource,
    pub selectors_version: Option<String>,
}

/// Uzantıdan gelen mesajlar.
#[derive(Debug, Clone, PartialEq)]
pub enum Inbound {
    Pair {
        code: String,
        ext_version: Option<String>,
    },
    Hello {
        token: String,
        ext_version: Option<String>,
    },
    UsageUpdate(UsageUpdate),
    TabState {
        claude_tab_open: bool,
        focused: bool,
    },
    /// Uzantı sayfada beklenen öğeleri bulamadı.
    SelectorMiss {
        page: MissPage,
        selectors_version: Option<String>,
        progress_found: u32,
        percent_text_found: bool,
    },
    Ping,
    Pong,
    /// Tanınmayan tür: sessizce yok sayılır (ileri uyumluluk).
    Unknown(String),
}

impl Inbound {
    /// Doğrulanmadan önce kabul edilen türler.
    #[must_use]
    pub fn allowed_before_auth(&self) -> bool {
        matches!(self, Self::Pair { .. } | Self::Hello { .. })
    }
}

/// `selector.miss` bildirilebilen sayfalar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissPage {
    UsagePage,
}

impl MissPage {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UsagePage => "usage_page",
        }
    }
}

/// Zarfın kimliği (yanıtları eşlemek için).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Envelope {
    pub id: Option<String>,
}

fn short_str(v: &Value, key: &str, max: usize) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(max).collect())
}

fn parse_reset(v: Option<&Value>) -> Option<EpochMs> {
    match v? {
        Value::String(s) => parse_rfc3339(s),
        Value::Number(n) => n.as_u64(),
        _ => None,
    }
}

fn parse_window(w: &Value) -> Option<WindowReading> {
    let kind = match w.get("kind").and_then(Value::as_str)? {
        "session" => UsageWindowKind::Session5h,
        "weekly" => UsageWindowKind::Weekly,
        "weekly_model" => UsageWindowKind::WeeklyModel,
        _ => return None,
    };
    let pct = w
        .get("used_pct")
        .and_then(Value::as_f64)
        .filter(|p| p.is_finite())?;
    #[allow(clippy::cast_possible_truncation)]
    let used_pct = pct.clamp(0.0, 100.0) as f32;
    let label = short_str(w, "label", MAX_LABEL);
    if kind == UsageWindowKind::WeeklyModel && label.is_none() {
        return None;
    }
    Some(WindowReading {
        kind,
        label,
        used_pct,
        resets_at_ms: parse_reset(w.get("resets_at")),
    })
}

fn parse_selectors_version(body: &Value) -> Option<String> {
    match body.get("selectors_version") {
        Some(Value::String(s)) => Some(s.chars().take(MAX_LABEL).collect()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

fn parse_miss(body: &Value) -> Result<Inbound, ProtocolError> {
    let page = match body.get("page").and_then(Value::as_str) {
        Some("usage_page") => MissPage::UsagePage,
        _ => return Err(ProtocolError::BadBody("selector.miss needs a known page")),
    };
    let progress_found = body
        .get("progress_found")
        .and_then(Value::as_u64)
        .map_or(0, |n| u32::try_from(n.min(1_000)).unwrap_or(0));
    Ok(Inbound::SelectorMiss {
        page,
        selectors_version: parse_selectors_version(body),
        progress_found,
        percent_text_found: body
            .get("percent_text_found")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

fn parse_usage(body: &Value) -> Result<UsageUpdate, ProtocolError> {
    let windows = body
        .get("windows")
        .and_then(Value::as_array)
        .ok_or(ProtocolError::BadBody("usage.update needs windows"))?;
    let windows: Vec<WindowReading> = windows
        .iter()
        .take(MAX_WINDOWS)
        .filter_map(parse_window)
        .collect();
    if windows.is_empty() {
        return Err(ProtocolError::BadBody("usage.update has no valid window"));
    }
    let source = match body.get("source").and_then(Value::as_str) {
        Some("chat_banner") => UsageSource::ChatBanner,
        _ => UsageSource::UsagePage,
    };
    let selectors_version = parse_selectors_version(body);
    Ok(UsageUpdate {
        plan: short_str(body, "plan", MAX_LABEL),
        windows,
        source,
        selectors_version,
    })
}

/// Bir metin çerçevesini çözer. Boyut sınırı taşıyıcıda uygulanır.
pub fn parse_inbound(text: &str) -> Result<(Envelope, Inbound), ProtocolError> {
    let v: Value = serde_json::from_str(text).map_err(|_| ProtocolError::NotJson)?;
    if v.get("v").and_then(Value::as_u64) != Some(PROTOCOL_VERSION) {
        return Err(ProtocolError::BadVersion);
    }
    let ty = v
        .get("type")
        .and_then(Value::as_str)
        .ok_or(ProtocolError::MissingType)?;
    let env = Envelope {
        id: short_str(&v, "id", 64),
    };
    let empty = Value::Object(serde_json::Map::new());
    let body = v.get("body").filter(|b| b.is_object()).unwrap_or(&empty);
    let ext_version = short_str(body, "ext_version", 32);
    let msg = match ty {
        "pair" => Inbound::Pair {
            code: short_str(body, "code", 32).ok_or(ProtocolError::BadBody("pair needs code"))?,
            ext_version,
        },
        "hello" => Inbound::Hello {
            token: short_str(body, "token", 128)
                .ok_or(ProtocolError::BadBody("hello needs token"))?,
            ext_version,
        },
        "usage.update" => Inbound::UsageUpdate(parse_usage(body)?),
        "tab.state" => Inbound::TabState {
            claude_tab_open: body
                .get("claude_tab_open")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            focused: body
                .get("focused")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        },
        "selector.miss" => parse_miss(body)?,
        "ping" => Inbound::Ping,
        "pong" => Inbound::Pong,
        other => Inbound::Unknown(other.chars().take(32).collect()),
    };
    Ok((env, msg))
}

/// Cova'dan uzantıya giden mesajlar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outbound {
    PairOk { token: String },
    HelloOk,
    RefreshRequest,
    Ping,
    Pong,
    Error { code: String, message: String },
}

#[derive(Serialize)]
struct Wire<'a> {
    v: u64,
    #[serde(rename = "type")]
    ty: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<&'a str>,
    ts: EpochMs,
    body: Value,
}

/// Bir yanıtı JSON metnine çevirir. `reply_to`, gelen zarfın kimliğidir.
#[must_use]
pub fn encode(
    msg: &Outbound,
    reply_to: Option<&str>,
    now_ms: EpochMs,
    server_version: &str,
) -> String {
    let (ty, body) = match msg {
        Outbound::PairOk { token } => (
            "pair.ok",
            json!({ "token": token, "server_version": server_version }),
        ),
        Outbound::HelloOk => (
            "hello.ok",
            json!({ "server_version": server_version, "wants": ["usage"] }),
        ),
        Outbound::RefreshRequest => ("refresh.request", json!({})),
        Outbound::Ping => ("ping", json!({})),
        Outbound::Pong => ("pong", json!({})),
        Outbound::Error { code, message } => ("error", json!({ "code": code, "message": message })),
    };
    serde_json::to_string(&Wire {
        v: PROTOCOL_VERSION,
        ty,
        id: reply_to,
        ts: now_ms,
        body,
    })
    .unwrap_or_default()
}

/// Uzantı güncellemesini birleştiriciye gidecek okumalara çevirir.
#[must_use]
pub fn to_usages(update: &UsageUpdate, observed_at_ms: EpochMs) -> Vec<AiUsage> {
    let confidence = match update.source {
        UsageSource::UsagePage => Confidence::Exact,
        UsageSource::ChatBanner => Confidence::Estimated,
    };
    update
        .windows
        .iter()
        .map(|w| {
            let mut u = AiUsage::new(
                CLAUDE_PROVIDER,
                w.kind,
                DataSource::BrowserBridge,
                confidence,
                observed_at_ms,
            );
            u.label.clone_from(&w.label);
            u.used_pct = Some(w.used_pct);
            u.resets_at_ms = w.resets_at_ms;
            u
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pair_and_hello() {
        let (env, m) = parse_inbound(
            r#"{"v":1,"type":"pair","id":"a1","body":{"code":"ABCD2345","ext_version":"0.1.0"}}"#,
        )
        .unwrap_or_else(|e| unreachable!("{e:?}"));
        assert_eq!(env.id.as_deref(), Some("a1"));
        assert!(matches!(m, Inbound::Pair { ref code, .. } if code == "ABCD2345"));
        assert!(m.allowed_before_auth());
        let (_, m) = parse_inbound(r#"{"v":1,"type":"hello","body":{"token":"t"}}"#)
            .unwrap_or_else(|e| unreachable!("{e:?}"));
        assert!(matches!(m, Inbound::Hello { .. }));
    }

    #[test]
    fn parses_usage_update_and_clamps() {
        let text = r#"{"v":1,"type":"usage.update","body":{
            "plan":"Max","source":"usage_page","selectors_version":3,"extra":true,
            "windows":[
              {"kind":"session","used_pct":142.0,"resets_at":"2026-12-15T15:00:00Z"},
              {"kind":"weekly","used_pct":-3},
              {"kind":"weekly_model","label":"Opus","used_pct":41.5,"resets_at":1797330030000},
              {"kind":"weekly_model","used_pct":10},
              {"kind":"monthly","used_pct":10},
              {"kind":"session","used_pct":"12"}
            ]}}"#;
        let (_, m) = parse_inbound(text).unwrap_or_else(|e| unreachable!("{e:?}"));
        let Inbound::UsageUpdate(u) = m else {
            unreachable!()
        };
        assert_eq!(u.plan.as_deref(), Some("Max"));
        assert_eq!(u.selectors_version.as_deref(), Some("3"));
        assert_eq!(
            u.windows.len(),
            3,
            "etiketsiz model, bilinmeyen tür ve metin yüzde atlanır"
        );
        assert_eq!(u.windows[0].used_pct, 100.0);
        assert_eq!(
            u.windows[0].resets_at_ms,
            parse_rfc3339("2026-12-15T15:00:00Z")
        );
        assert_eq!(u.windows[1].used_pct, 0.0);
        assert_eq!(u.windows[2].label.as_deref(), Some("Opus"));

        let usages = to_usages(&u, 42);
        assert!(usages.iter().all(|x| x.source == DataSource::BrowserBridge && x.confidence == Confidence::Exact));
        assert_eq!(usages[2].window, UsageWindowKind::WeeklyModel);
    }

    #[test]
    fn chat_banner_is_estimated() {
        let (_, m) = parse_inbound(r#"{"v":1,"type":"usage.update","body":{"source":"chat_banner","windows":[{"kind":"session","used_pct":90}]}}"#)
            .unwrap_or_else(|e| unreachable!("{e:?}"));
        let Inbound::UsageUpdate(u) = m else {
            unreachable!()
        };
        assert_eq!(to_usages(&u, 0)[0].confidence, Confidence::Estimated);
    }

    #[test]
    fn rejects_bad_messages() {
        assert_eq!(parse_inbound("nope").err(), Some(ProtocolError::NotJson));
        assert_eq!(
            parse_inbound(r#"{"v":2,"type":"ping"}"#).err(),
            Some(ProtocolError::BadVersion)
        );
        assert_eq!(
            parse_inbound(r#"{"v":1}"#).err(),
            Some(ProtocolError::MissingType)
        );
        assert!(matches!(
            parse_inbound(r#"{"v":1,"type":"pair","body":{}}"#),
            Err(ProtocolError::BadBody(_))
        ));
        assert!(matches!(
            parse_inbound(r#"{"v":1,"type":"usage.update","body":{"windows":[]}}"#),
            Err(ProtocolError::BadBody(_))
        ));
        let (_, m) = parse_inbound(r#"{"v":1,"type":"future.thing"}"#)
            .unwrap_or_else(|e| unreachable!("{e:?}"));
        assert_eq!(m, Inbound::Unknown("future.thing".into()));
        assert!(!m.allowed_before_auth());
    }

    #[test]
    fn encodes_replies() {
        let s = encode(&Outbound::HelloOk, Some("x"), 5, "0.1.0");
        let v: Value = serde_json::from_str(&s).unwrap_or_default();
        assert_eq!(v["v"], 1);
        assert_eq!(v["type"], "hello.ok");
        assert_eq!(v["id"], "x");
        assert_eq!(v["body"]["wants"][0], "usage");
        let e = encode(
            &Outbound::Error {
                code: "c".into(),
                message: "m".into(),
            },
            None,
            0,
            "v",
        );
        assert!(!e.contains("\"id\""));
    }

    #[test]
    fn parses_selector_miss_and_bounds_counts() {
        let (_, m) = parse_inbound(
            r#"{"v":1,"type":"selector.miss","body":{"page":"usage_page","selectors_version":"2026.12.1","progress_found":5000,"percent_text_found":true}}"#,
        )
        .unwrap_or_else(|e| unreachable!("{e:?}"));
        assert_eq!(
            m,
            Inbound::SelectorMiss {
                page: MissPage::UsagePage,
                selectors_version: Some("2026.12.1".into()),
                progress_found: 1_000,
                percent_text_found: true,
            }
        );
        assert!(!m.allowed_before_auth());
        assert_eq!(
            parse_inbound(r#"{"v":1,"type":"selector.miss","body":{}}"#).map(|_| ()),
            Err(ProtocolError::BadBody("selector.miss needs a known page"))
        );
    }
}
