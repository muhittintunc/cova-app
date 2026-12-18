//! Polar lisans anahtarları (ARCHITECTURE.md §30.3).
//!
//! Satın alınan Pro lisansı Polar'ın müşteri portalı uçlarıyla etkinleştirilir,
//! doğrulanır ve bu bilgisayardan kaldırılır. Bu uçlar gizli anahtar istemez;
//! masaüstü uygulamasında güvenle kullanılabilir. Burada yalnızca saf mantık
//! vardır (istek gövdeleri, yanıt ayrıştırma, çevrimdışı tolerans); HTTP
//! `cova_platform::polar` içindedir.
//!
//! Lisans anahtarı hiçbir hata metnine, günlüğe veya `Debug` çıktısına girmez.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

/// Polar üretim API'si.
pub const API_BASE: &str = "https://api.polar.sh";
/// Polar deneme (sandbox) API'si; `COVA_POLAR_SANDBOX=1` ile seçilir.
pub const SANDBOX_API_BASE: &str = "https://sandbox-api.polar.sh";
pub const ACTIVATE_PATH: &str = "/v1/customer-portal/license-keys/activate";
pub const VALIDATE_PATH: &str = "/v1/customer-portal/license-keys/validate";
pub const DEACTIVATE_PATH: &str = "/v1/customer-portal/license-keys/deactivate";

/// Son başarılı doğrulamadan sonra internet olmadan Pro'nun açık kaldığı süre.
pub const OFFLINE_GRACE_SECS: u64 = 14 * 24 * 60 * 60;
/// Lisansın arka planda yeniden doğrulanma aralığı.
pub const REVALIDATE_EVERY_SECS: u64 = 24 * 60 * 60;
/// Polar ürününde ayarlanması önerilen cihaz sınırı (bilgi amaçlı varsayılan).
pub const DEFAULT_DEVICE_LIMIT: u32 = 3;
/// Etkinleştirme etiketinin en fazla uzunluğu.
const LABEL_MAX: usize = 60;

/// Derleme sırasında verilen Polar yapılandırması.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolarConfig {
    pub organization_id: String,
    /// Verilirse yalnızca bu ürün avantajının (benefit) anahtarları kabul edilir.
    pub benefit_id: Option<String>,
    pub sandbox: bool,
}

/// `8-4-4-4-12` biçiminde onaltılık bir UUID mi.
#[must_use]
pub fn is_uuid(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    parts.len() == 5
        && parts
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(p, n)| p.len() == n && p.chars().all(|c| c.is_ascii_hexdigit()))
}

fn non_empty(s: Option<&str>) -> Option<&str> {
    s.map(str::trim).filter(|s| !s.is_empty())
}

impl PolarConfig {
    /// Derleme değişkenlerinden yapılandırma. Kuruluş kimliği yoksa veya
    /// geçersizse `None`: satın alınan lisans bu derlemede etkinleştirilemez.
    #[must_use]
    pub fn from_env(
        org: Option<&str>,
        benefit: Option<&str>,
        sandbox: Option<&str>,
    ) -> Option<Self> {
        let org = non_empty(org).filter(|o| is_uuid(o))?;
        let benefit_id = match non_empty(benefit) {
            Some(b) if is_uuid(b) => Some(b.to_ascii_lowercase()),
            Some(_) => return None,
            None => None,
        };
        Some(Self {
            organization_id: org.to_ascii_lowercase(),
            benefit_id,
            sandbox: matches!(non_empty(sandbox), Some("1" | "true" | "yes")),
        })
    }

    #[must_use]
    pub fn base(&self) -> &'static str {
        if self.sandbox {
            SANDBOX_API_BASE
        } else {
            API_BASE
        }
    }
}

/// Bir anahtarın satın alınmış lisans biçimine benzeyip benzemediği. Geliştirici
/// anahtarları ayrı yoldan doğrulanır.
#[must_use]
pub fn looks_like_purchased_key(key: &str) -> bool {
    let k = key.trim();
    !k.is_empty()
        && k.len() <= 128
        && !k.starts_with(crate::license::DEV_KEY_PREFIX)
        && k.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Etkinleştirmenin müşteri portalında görünen etiketi: `Cova · <bilgisayar>`.
#[must_use]
pub fn activation_label(computer: Option<&str>) -> String {
    let name: String = non_empty(computer)
        .unwrap_or("Windows")
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    let mut label = format!("Cova · {name}");
    if label.chars().count() > LABEL_MAX {
        label = label.chars().take(LABEL_MAX).collect();
    }
    label
}

#[must_use]
pub fn activate_body(key: &str, cfg: &PolarConfig, label: &str) -> String {
    json!({
        "key": key.trim(),
        "organization_id": cfg.organization_id,
        "label": label,
        "meta": { "app": "cova" },
    })
    .to_string()
}

#[must_use]
pub fn validate_body(key: &str, cfg: &PolarConfig, activation_id: &str) -> String {
    let mut v = json!({
        "key": key.trim(),
        "organization_id": cfg.organization_id,
        "activation_id": activation_id,
    });
    if let (Some(b), Some(map)) = (&cfg.benefit_id, v.as_object_mut()) {
        map.insert("benefit_id".to_owned(), Value::String(b.clone()));
    }
    v.to_string()
}

#[must_use]
pub fn deactivate_body(key: &str, cfg: &PolarConfig, activation_id: &str) -> String {
    json!({
        "key": key.trim(),
        "organization_id": cfg.organization_id,
        "activation_id": activation_id,
    })
    .to_string()
}

/// Kullanıcıya gösterilebilir hata; anahtar içermez. `key()` arayüzdeki
/// `license.error.<key>` metnini seçer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PolarError {
    #[error("bu derlemede satın alınan lisans yapılandırılmadı")]
    NotConfigured,
    #[error("lisans anahtarı bulunamadı ya da artık geçerli değil")]
    NotFound,
    #[error("lisans cihaz sınırına ulaştı")]
    ActivationLimit,
    #[error("lisans iptal edilmiş, süresi dolmuş veya devre dışı")]
    NotPermitted,
    #[error("anahtar bu ürüne ait değil")]
    WrongProduct,
    #[error("lisans sunucusuna ulaşılamadı")]
    Network,
    #[error("lisans sunucusu çok fazla istek aldı, biraz sonra yeniden deneyin")]
    RateLimited,
    #[error("lisans sunucusu hata verdi ({0})")]
    Server(u16),
    #[error("lisans yanıtı okunamadı")]
    Parse,
}

impl PolarError {
    #[must_use]
    pub const fn key(&self) -> &'static str {
        match self {
            PolarError::NotConfigured => "not_configured",
            PolarError::NotFound => "not_found",
            PolarError::ActivationLimit => "activation_limit",
            PolarError::NotPermitted => "not_permitted",
            PolarError::WrongProduct => "wrong_product",
            PolarError::Network => "network",
            PolarError::RateLimited => "rate_limited",
            PolarError::Server(_) => "server",
            PolarError::Parse => "parse",
        }
    }

    /// Lisansın gerçekten geçersiz olduğunu mu (yoksa geçici bir sorunu mu) söylüyor.
    #[must_use]
    pub const fn is_definitive(&self) -> bool {
        matches!(
            self,
            PolarError::NotFound | PolarError::NotPermitted | PolarError::WrongProduct
        )
    }
}

/// Başarısız HTTP durumunu hataya çevirir. 403 gövdesi cihaz sınırını söylüyorsa
/// ayrı bir hata döner; gövde başka hiçbir yere taşınmaz.
#[must_use]
pub fn status_error(status: u16, body: &str) -> PolarError {
    match status {
        403 => {
            let detail = serde_json::from_str::<Value>(body)
                .ok()
                .and_then(|v| {
                    v.get("detail")
                        .and_then(Value::as_str)
                        .map(str::to_lowercase)
                })
                .unwrap_or_default();
            if detail.contains("limit") {
                PolarError::ActivationLimit
            } else {
                PolarError::NotPermitted
            }
        }
        404 => PolarError::NotFound,
        429 => PolarError::RateLimited,
        _ => PolarError::Server(status),
    }
}

fn parse_time_s(v: Option<&Value>) -> Option<u64> {
    v.and_then(Value::as_str)
        .and_then(crate::ai::time::parse_rfc3339)
        .map(|ms| ms / 1000)
}

fn limit(v: Option<&Value>) -> Option<u32> {
    v.and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
}

fn check_grant(key: &Value, cfg: &PolarConfig) -> Result<(), PolarError> {
    if key
        .get("organization_id")
        .and_then(Value::as_str)
        .is_some_and(|o| !o.eq_ignore_ascii_case(&cfg.organization_id))
    {
        return Err(PolarError::WrongProduct);
    }
    if let Some(b) = &cfg.benefit_id
        && !key
            .get("benefit_id")
            .and_then(Value::as_str)
            .is_some_and(|got| got.eq_ignore_ascii_case(b))
    {
        return Err(PolarError::WrongProduct);
    }
    if key.get("status").and_then(Value::as_str) != Some("granted") {
        return Err(PolarError::NotPermitted);
    }
    Ok(())
}

/// Etkinleştirme yanıtı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activated {
    pub activation_id: String,
    pub limit_activations: Option<u32>,
    pub expires_at: Option<u64>,
}

/// `activate` 200 gövdesini okur ve ürünü denetler.
pub fn parse_activated(body: &str, cfg: &PolarConfig) -> Result<Activated, PolarError> {
    let v: Value = serde_json::from_str(body).map_err(|_| PolarError::Parse)?;
    let id = v.get("id").and_then(Value::as_str).filter(|s| is_uuid(s));
    let key = v.get("license_key").ok_or(PolarError::Parse)?;
    check_grant(key, cfg)?;
    Ok(Activated {
        activation_id: id.ok_or(PolarError::Parse)?.to_owned(),
        limit_activations: limit(key.get("limit_activations")),
        expires_at: parse_time_s(key.get("expires_at")),
    })
}

/// Doğrulama yanıtı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Validated {
    pub limit_activations: Option<u32>,
    pub expires_at: Option<u64>,
}

/// `validate` 200 gövdesini okur; etkinleştirme bu bilgisayarınki olmalıdır.
pub fn parse_validated(
    body: &str,
    cfg: &PolarConfig,
    activation_id: &str,
) -> Result<Validated, PolarError> {
    let v: Value = serde_json::from_str(body).map_err(|_| PolarError::Parse)?;
    check_grant(&v, cfg)?;
    let same = v
        .get("activation")
        .and_then(|a| a.get("id"))
        .and_then(Value::as_str)
        .is_some_and(|id| id.eq_ignore_ascii_case(activation_id));
    if !same {
        return Err(PolarError::NotFound);
    }
    Ok(Validated {
        limit_activations: limit(v.get("limit_activations")),
        expires_at: parse_time_s(v.get("expires_at")),
    })
}

/// Kasada (anahtarın yanında) saklanan etkinleştirme kaydı. Anahtarın kendisi
/// burada yoktur.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PolarRecord {
    pub activation_id: String,
    pub limit_activations: Option<u32>,
    pub expires_at: Option<u64>,
    /// Son başarılı doğrulama (Unix saniyesi).
    pub validated_at: u64,
}

impl std::fmt::Debug for PolarRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PolarRecord")
            .field("activation_id", &"***")
            .field("limit_activations", &self.limit_activations)
            .field("expires_at", &self.expires_at)
            .field("validated_at", &self.validated_at)
            .finish()
    }
}

impl PolarRecord {
    #[must_use]
    pub fn from_activation(a: &Activated, now_s: u64) -> Self {
        Self {
            activation_id: a.activation_id.clone(),
            limit_activations: a.limit_activations,
            expires_at: a.expires_at,
            validated_at: now_s,
        }
    }

    /// Başarılı bir yeniden doğrulamayı işler.
    pub fn apply_validation(&mut self, v: &Validated, now_s: u64) {
        self.limit_activations = v.limit_activations;
        self.expires_at = v.expires_at;
        self.validated_at = now_s;
    }

    /// İnternet olmadan Pro'nun açık kalacağı son an.
    #[must_use]
    pub const fn grace_until(&self) -> u64 {
        self.validated_at.saturating_add(OFFLINE_GRACE_SECS)
    }

    /// Kayda göre şu an Pro verilir mi; verilirse geçerlilik sonu
    /// (anahtarın bitişi ile çevrimdışı toleransın erken olanı).
    #[must_use]
    pub fn entitles(&self, now_s: u64) -> Option<u64> {
        let end = self
            .expires_at
            .map_or(self.grace_until(), |e| e.min(self.grace_until()));
        (now_s < end).then_some(end)
    }

    /// Yeniden doğrulama zamanı geldi mi.
    #[must_use]
    pub const fn due(&self, now_s: u64) -> bool {
        now_s >= self.validated_at.saturating_add(REVALIDATE_EVERY_SECS)
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    #[must_use]
    pub fn from_json(s: &str) -> Option<Self> {
        serde_json::from_str(s).ok()
    }
}

/// Ayarlar > Lisans'ta satın alınan lisansın durumu.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PurchaseView {
    /// Lisans başına izin verilen cihaz sayısı (Polar ürününden); bilinmiyorsa `null`.
    pub device_limit: Option<u32>,
    #[ts(type = "number")]
    pub validated_at: u64,
    /// İnternet olmadan Pro'nun açık kalacağı son an.
    #[ts(type = "number")]
    pub offline_until: u64,
    #[ts(type = "number | null")]
    pub expires_at: Option<u64>,
}

impl From<&PolarRecord> for PurchaseView {
    fn from(r: &PolarRecord) -> Self {
        Self {
            device_limit: r.limit_activations,
            validated_at: r.validated_at,
            offline_until: r.grace_until(),
            expires_at: r.expires_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORG: &str = "1dbfc517-0bbf-4301-9ba8-555ca42b9737";
    const BENEFIT: &str = "e2a1b2c3-0000-4000-8000-0000000000aa";
    const ACT: &str = "6a1c3ff2-1111-4222-8333-944455556666";

    fn cfg(benefit: bool) -> PolarConfig {
        PolarConfig::from_env(Some(ORG), benefit.then_some(BENEFIT), None).unwrap()
    }

    fn grant(extra: &str) -> String {
        format!(
            r#"{{"organization_id":"{ORG}","benefit_id":"{BENEFIT}","status":"granted","limit_activations":3,"usage":0,"expires_at":null{extra}}}"#
        )
    }

    #[test]
    fn config_needs_a_real_organization_id() {
        assert_eq!(PolarConfig::from_env(None, None, None), None);
        assert_eq!(PolarConfig::from_env(Some("  "), None, None), None);
        assert_eq!(PolarConfig::from_env(Some("my-org"), None, None), None);
        assert_eq!(PolarConfig::from_env(Some(ORG), Some("bad"), None), None);
        let c = PolarConfig::from_env(Some(ORG), Some(""), Some("1")).unwrap();
        assert!(c.sandbox && c.benefit_id.is_none());
        assert_eq!(c.base(), SANDBOX_API_BASE);
        assert_eq!(cfg(true).base(), API_BASE);
    }

    #[test]
    fn purchased_keys_are_told_apart_from_dev_keys() {
        assert!(looks_like_purchased_key("COVA-4F2A-99B1-C0DE"));
        assert!(!looks_like_purchased_key("COVA-DEV-00.11"));
        assert!(!looks_like_purchased_key(""));
        assert!(!looks_like_purchased_key("a b"));
    }

    #[test]
    fn label_is_short_and_clean() {
        assert_eq!(activation_label(None), "Cova · Windows");
        assert_eq!(activation_label(Some("MASA\u{7}USTU")), "Cova · MASAUSTU");
        assert_eq!(activation_label(Some(&"x".repeat(200))).chars().count(), 60);
    }

    #[test]
    fn bodies_carry_org_activation_and_benefit() {
        let v: Value =
            serde_json::from_str(&activate_body(" K-1 ", &cfg(true), "Cova · PC")).unwrap();
        assert_eq!(v["key"], "K-1");
        assert_eq!(v["organization_id"], ORG);
        assert_eq!(v["label"], "Cova · PC");
        let v: Value = serde_json::from_str(&validate_body("K-1", &cfg(true), ACT)).unwrap();
        assert_eq!(v["activation_id"], ACT);
        assert_eq!(v["benefit_id"], BENEFIT);
        let v: Value = serde_json::from_str(&validate_body("K-1", &cfg(false), ACT)).unwrap();
        assert!(v.get("benefit_id").is_none());
        let v: Value = serde_json::from_str(&deactivate_body("K-1", &cfg(false), ACT)).unwrap();
        assert_eq!(v["activation_id"], ACT);
    }

    #[test]
    fn activation_is_parsed_and_product_checked() {
        let body = format!(r#"{{"id":"{ACT}","license_key":{}}}"#, grant(""));
        let a = parse_activated(&body, &cfg(true)).unwrap();
        assert_eq!(a.activation_id, ACT);
        assert_eq!(a.limit_activations, Some(3));
        assert_eq!(a.expires_at, None);

        let other = body.replace(BENEFIT, "e2a1b2c3-0000-4000-8000-0000000000bb");
        assert_eq!(
            parse_activated(&other, &cfg(true)),
            Err(PolarError::WrongProduct)
        );
        // Ürün kısıtı yoksa başka avantaj da kabul edilir, ama kuruluş aynı olmalı.
        assert!(parse_activated(&other, &cfg(false)).is_ok());
        let org = body.replace(ORG, "00000000-0000-4000-8000-000000000000");
        assert_eq!(
            parse_activated(&org, &cfg(false)),
            Err(PolarError::WrongProduct)
        );
        assert_eq!(parse_activated("{", &cfg(false)), Err(PolarError::Parse));
    }

    #[test]
    fn validation_must_match_this_activation() {
        let body = grant(&format!(
            r#","expires_at":"2027-12-18T00:00:00Z","activation":{{"id":"{ACT}"}}"#
        ))
        .replacen(r#""expires_at":null,"#, "", 1);
        let v = parse_validated(&body, &cfg(true), ACT).unwrap();
        assert_eq!(v.expires_at, Some(1_829_088_000));
        assert_eq!(
            parse_validated(&body, &cfg(true), "6a1c3ff2-1111-4222-8333-000000000000"),
            Err(PolarError::NotFound)
        );
        let revoked = body.replace("granted", "revoked");
        assert_eq!(
            parse_validated(&revoked, &cfg(true), ACT),
            Err(PolarError::NotPermitted)
        );
    }

    #[test]
    fn http_statuses_become_safe_errors() {
        assert_eq!(
            status_error(
                403,
                r#"{"error":"NotPermitted","detail":"License key activation limit reached"}"#
            ),
            PolarError::ActivationLimit
        );
        assert_eq!(status_error(403, "not json"), PolarError::NotPermitted);
        assert_eq!(status_error(404, ""), PolarError::NotFound);
        assert_eq!(status_error(429, ""), PolarError::RateLimited);
        assert_eq!(status_error(502, ""), PolarError::Server(502));
        assert!(PolarError::NotFound.is_definitive());
        assert!(!PolarError::Network.is_definitive());
    }

    #[test]
    fn offline_grace_and_expiry_limit_pro() {
        let now = 1_797_000_000;
        let mut r = PolarRecord {
            activation_id: ACT.to_owned(),
            limit_activations: Some(3),
            expires_at: None,
            validated_at: now,
        };
        assert_eq!(r.entitles(now + 10), Some(now + OFFLINE_GRACE_SECS));
        assert_eq!(r.entitles(now + OFFLINE_GRACE_SECS), None);
        assert!(!r.due(now + 60));
        assert!(r.due(now + REVALIDATE_EVERY_SECS));
        r.expires_at = Some(now + 100);
        assert_eq!(r.entitles(now + 50), Some(now + 100));
        assert_eq!(r.entitles(now + 100), None);
        r.apply_validation(
            &Validated {
                limit_activations: Some(5),
                expires_at: None,
            },
            now + 200,
        );
        assert_eq!(r.entitles(now + 300), Some(now + 200 + OFFLINE_GRACE_SECS));
        let back = PolarRecord::from_json(&r.to_json()).unwrap();
        assert_eq!(back, r);
        assert!(!format!("{r:?}").contains(ACT));
        let view = PurchaseView::from(&r);
        assert_eq!(view.device_limit, Some(5));
    }
}
