//! Lisans ve özellik bayrakları (ARCHITECTURE.md §12.4, Karar K10).
//!
//! Bu modül saf mantıktır: hangi özelliğin Pro olduğu, Dev/Owner Unlock ve yerel
//! geliştirici anahtarının (`COVA-DEV-…`) çevrimdışı Ed25519 doğrulaması. Anahtar
//! hiçbir zaman ağa gönderilmez. Satın alınmış lisans (LemonSqueezy) henüz bağlı
//! değildir; arayüzde satın alma düğmesi de yoktur ("görünen her öğe çalışır").

use std::collections::BTreeSet;

use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::ModuleId;
use crate::settings::{MonitorPref, Settings, ThemeId};

/// Kilitlenebilen özellikler. Listede olmayan her şey ücretsizdir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Feature {
    AiBridge,
    AiAdminApi,
    DropShelf,
    ClipboardHistory,
    ExtraThemes,
    MultiMonitorPick,
}

impl Feature {
    pub const ALL: [Feature; 6] = [
        Feature::AiBridge,
        Feature::AiAdminApi,
        Feature::DropShelf,
        Feature::ClipboardHistory,
        Feature::ExtraThemes,
        Feature::MultiMonitorPick,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Tier {
    #[default]
    Free,
    Pro,
}

/// Pro yetkisinin nereden geldiği; arayüz bunu gösterir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LicenseSource {
    #[default]
    Free,
    DevUnlock,
    DevKey,
    Purchased,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Entitlements {
    pub tier: Tier,
    pub source: LicenseSource,
    pub features: Vec<Feature>,
    /// Geliştirici anahtarının sahibi (anahtarın içindeki ad), varsa.
    pub holder: Option<String>,
    /// Unix saniyesi; `None` süresiz demektir.
    #[ts(type = "number | null")]
    pub valid_until: Option<u64>,
}

impl Entitlements {
    #[must_use]
    pub fn free() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn pro(source: LicenseSource, holder: Option<String>, valid_until: Option<u64>) -> Self {
        Self {
            tier: Tier::Pro,
            source,
            features: Feature::ALL.to_vec(),
            holder,
            valid_until,
        }
    }

    #[must_use]
    pub fn has(&self, f: Feature) -> bool {
        self.features.contains(&f)
    }

    #[must_use]
    pub fn feature_set(&self) -> BTreeSet<Feature> {
        self.features.iter().copied().collect()
    }
}

/// Ayarlar > Lisans ekranının okuduğu durum.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LicenseView {
    pub entitlements: Entitlements,
    /// Tek tık kilit açma bu derlemede var mı (`hide-dev-unlock` yoksa).
    pub dev_unlock_available: bool,
    /// Bu derleme `COVA-DEV-` anahtarlarını doğrulayabiliyor mu.
    pub dev_key_supported: bool,
    /// Kasadaki anahtarın son 4 karakteri.
    pub key_hint: Option<String>,
    /// Kasadaki anahtar artık geçersizse nedeni (`license.error.<key>`).
    pub key_error: Option<String>,
    /// Sürüm derlemesinde Dev Unlock açık: arayüz "Owner/Dev" rozeti gösterir.
    pub owner_badge: bool,
}

/// Ücretsiz sürümdeki iki tema (K10).
pub const FREE_THEMES: [ThemeId; 2] = [ThemeId::ObsidianDark, ThemeId::PureOled];

#[must_use]
pub fn theme_allowed(theme: ThemeId, ent: &Entitlements) -> bool {
    FREE_THEMES.contains(&theme) || ent.has(Feature::ExtraThemes)
}

pub const DEV_KEY_PREFIX: &str = "COVA-DEV-";
const PAYLOAD_VERSION: &str = "v1";
const MAX_KEY_LEN: usize = 1024;
const MAX_HOLDER_LEN: usize = 64;

/// Geliştirici anahtarından okunan bilgiler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevKeyClaims {
    pub holder: String,
    /// Unix saniyesi; `None` süresiz.
    pub expires_at: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LicenseError {
    #[error("anahtar biçimi tanınmadı")]
    Malformed,
    #[error("anahtarın imzası geçersiz")]
    BadSignature,
    #[error("anahtarın süresi dolmuş")]
    Expired,
    #[error("bu derlemede geliştirici anahtarı doğrulanamaz (COVA_DEV_PUBKEY verilmedi)")]
    NoVerifier,
    #[error("bu lisans türü henüz desteklenmiyor")]
    Unsupported,
}

impl LicenseError {
    /// i18n anahtarı (`license.error.<key>`).
    #[must_use]
    pub const fn key(&self) -> &'static str {
        match self {
            LicenseError::Malformed => "malformed",
            LicenseError::BadSignature => "bad_signature",
            LicenseError::Expired => "expired",
            LicenseError::NoVerifier => "no_verifier",
            LicenseError::Unsupported => "unsupported",
        }
    }
}

/// İmzalanan metin: `v1|<sahip>|<bitiş unix saniyesi veya 0>`.
#[must_use]
pub fn dev_key_payload(holder: &str, expires_at: Option<u64>) -> String {
    format!("{PAYLOAD_VERSION}|{holder}|{}", expires_at.unwrap_or(0))
}

/// Anahtar biçimi: `COVA-DEV-<yük hex>.<imza hex>`.
#[must_use]
pub fn format_dev_key(payload: &str, signature: &[u8; 64]) -> String {
    format!(
        "{DEV_KEY_PREFIX}{}.{}",
        to_hex(payload.as_bytes()),
        to_hex(signature)
    )
}

/// Anahtarı ayrıştırır ve verilen genel anahtarla doğrular.
pub fn verify_dev_key(
    key: &str,
    verifier: &VerifyingKey,
    now_unix_s: u64,
) -> Result<DevKeyClaims, LicenseError> {
    let key = key.trim();
    if key.len() > MAX_KEY_LEN {
        return Err(LicenseError::Malformed);
    }
    let body = key
        .strip_prefix(DEV_KEY_PREFIX)
        .ok_or(LicenseError::Unsupported)?;
    let (payload_hex, sig_hex) = body.split_once('.').ok_or(LicenseError::Malformed)?;
    let payload = from_hex(payload_hex).ok_or(LicenseError::Malformed)?;
    let sig: [u8; 64] = from_hex(sig_hex)
        .and_then(|v| v.try_into().ok())
        .ok_or(LicenseError::Malformed)?;
    verifier
        .verify_strict(&payload, &Signature::from_bytes(&sig))
        .map_err(|_| LicenseError::BadSignature)?;

    let text = String::from_utf8(payload).map_err(|_| LicenseError::Malformed)?;
    let mut parts = text.splitn(3, '|');
    let (Some(ver), Some(holder), Some(exp)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(LicenseError::Malformed);
    };
    if ver != PAYLOAD_VERSION || holder.trim().is_empty() || holder.chars().count() > MAX_HOLDER_LEN
    {
        return Err(LicenseError::Malformed);
    }
    let exp: u64 = exp.parse().map_err(|_| LicenseError::Malformed)?;
    let expires_at = (exp != 0).then_some(exp);
    if expires_at.is_some_and(|e| e <= now_unix_s) {
        return Err(LicenseError::Expired);
    }
    Ok(DevKeyClaims {
        holder: holder.trim().to_owned(),
        expires_at,
    })
}

/// Hex olarak verilmiş 32 baytlık genel anahtarı okur.
#[must_use]
pub fn parse_verifying_key(hex: &str) -> Option<VerifyingKey> {
    let bytes: [u8; 32] = from_hex(hex.trim())?.try_into().ok()?;
    VerifyingKey::from_bytes(&bytes).ok()
}

/// Yetkiyi hesaplar. Öncelik: Dev Unlock > geçerli geliştirici anahtarı > ücretsiz.
#[must_use]
pub fn resolve(
    dev_unlock_allowed: bool,
    dev_unlock: bool,
    key: Option<&DevKeyClaims>,
) -> Entitlements {
    if dev_unlock_allowed && dev_unlock {
        return Entitlements::pro(LicenseSource::DevUnlock, None, None);
    }
    if let Some(c) = key {
        return Entitlements::pro(LicenseSource::DevKey, Some(c.holder.clone()), c.expires_at);
    }
    Entitlements::free()
}

/// Ayarları yetkiye uydurur: kilitli bir özelliği açan her alanı kapatır.
/// Dönen liste, kapatılmak zorunda kalınan özelliklerdir (boşsa ayar zaten uygun).
///
/// Bu Rust tarafındaki asıl kapıdır; arayüzdeki "Pro" rozeti yalnızca bilgidir.
pub fn enforce(s: &mut Settings, ent: &Entitlements) -> Vec<Feature> {
    let mut hit = Vec::new();
    let mut lock = |f: Feature, hit_now: bool| {
        if hit_now && !hit.contains(&f) {
            hit.push(f);
        }
    };
    if !theme_allowed(s.appearance.theme, ent) {
        s.appearance.theme = FREE_THEMES[0];
        lock(Feature::ExtraThemes, true);
    }
    if !ent.has(Feature::MultiMonitorPick) && s.general.monitor != MonitorPref::Primary {
        s.general.monitor = MonitorPref::Primary;
        lock(Feature::MultiMonitorPick, true);
    }
    if !ent.has(Feature::AiBridge) && s.bridge.enabled {
        s.bridge.enabled = false;
        lock(Feature::AiBridge, true);
    }
    if !ent.has(Feature::AiAdminApi) && s.ai.admin_api_enabled {
        s.ai.admin_api_enabled = false;
        lock(Feature::AiAdminApi, true);
    }
    if !ent.has(Feature::ClipboardHistory) && s.clipboard.enabled {
        s.clipboard.enabled = false;
        lock(Feature::ClipboardHistory, true);
    }
    for m in &mut s.modules {
        let f = match m.id {
            ModuleId::Shelf => Feature::DropShelf,
            ModuleId::Clipboard => Feature::ClipboardHistory,
            _ => continue,
        };
        if m.enabled && !ent.has(f) {
            m.enabled = false;
            lock(f, true);
        }
    }
    hit
}

/// Varsayılanı açık olan ve yetki yüzünden kendiliğinden kapatılabilen özellikler.
/// Bunlar `license.autoLocked` içinde hatırlanır ve Pro açılınca geri açılır.
pub const RESTORABLE: [Feature; 2] = [Feature::DropShelf, Feature::ClipboardHistory];

/// `enforce`'un kapattıklarından geri açılabilecek olanları `license.autoLocked`
/// listesine ekler. Değişiklik olduysa `true` döner.
pub fn remember_auto_locked(s: &mut Settings, hit: &[Feature]) -> bool {
    let mut changed = false;
    for f in hit {
        if RESTORABLE.contains(f) && !s.license.auto_locked.contains(f) {
            s.license.auto_locked.push(*f);
            changed = true;
        }
    }
    s.license.auto_locked.sort();
    changed
}

/// Yetki artık izin veriyorsa otomatik kilitlenen özellikleri varsayılan hâline
/// (açık) döndürür ve listeden siler. Değişiklik olduysa `true` döner.
pub fn restore_auto_locked(s: &mut Settings, ent: &Entitlements) -> bool {
    let before = s.license.auto_locked.len();
    let restore: Vec<Feature> = s
        .license
        .auto_locked
        .iter()
        .copied()
        .filter(|f| ent.has(*f))
        .collect();
    for f in &restore {
        match f {
            Feature::ClipboardHistory => {
                s.clipboard.enabled = true;
                set_module(s, ModuleId::Clipboard, true);
            }
            Feature::DropShelf => set_module(s, ModuleId::Shelf, true),
            _ => {}
        }
    }
    s.license.auto_locked.retain(|f| !restore.contains(f));
    s.license.auto_locked.len() != before
}

fn set_module(s: &mut Settings, id: ModuleId, enabled: bool) {
    for m in &mut s.modules {
        if m.id == id {
            m.enabled = enabled;
        }
    }
}

/// Bir anahtarın arayüzde gösterilecek kısa ipucu (son 4 karakter).
#[must_use]
pub fn key_hint(key: &str) -> String {
    let k = key.trim();
    let tail: String = k
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("…{tail}")
}

fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

fn from_hex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.is_ascii() {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    const SEED: [u8; 32] = [7; 32];

    fn sign(payload: &str) -> String {
        let sk = SigningKey::from_bytes(&SEED);
        format_dev_key(payload, &sk.sign(payload.as_bytes()).to_bytes())
    }

    fn vk() -> VerifyingKey {
        SigningKey::from_bytes(&SEED).verifying_key()
    }

    #[test]
    fn valid_key_without_expiry() {
        let key = sign(&dev_key_payload("Muhittin", None));
        let c = verify_dev_key(&key, &vk(), 1_000).unwrap();
        assert_eq!(c.holder, "Muhittin");
        assert_eq!(c.expires_at, None);
    }

    #[test]
    fn expired_key_is_rejected() {
        let key = sign(&dev_key_payload("x", Some(500)));
        assert_eq!(verify_dev_key(&key, &vk(), 500), Err(LicenseError::Expired));
        assert!(verify_dev_key(&key, &vk(), 499).is_ok());
    }

    #[test]
    fn tampered_payload_fails_signature() {
        let key = sign(&dev_key_payload("a", None));
        let forged = key.replacen(&to_hex(b"v1|a|0"), &to_hex(b"v1|b|0"), 1);
        assert_eq!(
            verify_dev_key(&forged, &vk(), 0),
            Err(LicenseError::BadSignature)
        );
    }

    #[test]
    fn other_signer_fails() {
        let other = SigningKey::from_bytes(&[9; 32]);
        let p = dev_key_payload("a", None);
        let key = format_dev_key(&p, &other.sign(p.as_bytes()).to_bytes());
        assert_eq!(
            verify_dev_key(&key, &vk(), 0),
            Err(LicenseError::BadSignature)
        );
    }

    #[test]
    fn malformed_inputs() {
        for k in ["COVA-DEV-", "COVA-DEV-zz.00", "COVA-DEV-00", "COVA-DEV-0.0"] {
            assert_eq!(
                verify_dev_key(k, &vk(), 0),
                Err(LicenseError::Malformed),
                "{k}"
            );
        }
        assert_eq!(
            verify_dev_key("ABCD-1234", &vk(), 0),
            Err(LicenseError::Unsupported)
        );
        let long = format!("COVA-DEV-{}", "0".repeat(2000));
        assert_eq!(
            verify_dev_key(&long, &vk(), 0),
            Err(LicenseError::Malformed)
        );
    }

    #[test]
    fn signed_but_bad_payload_is_malformed() {
        assert_eq!(
            verify_dev_key(&sign("v2|a|0"), &vk(), 0),
            Err(LicenseError::Malformed)
        );
        assert_eq!(
            verify_dev_key(&sign("v1| |0"), &vk(), 0),
            Err(LicenseError::Malformed)
        );
        assert_eq!(
            verify_dev_key(&sign("v1|a|x"), &vk(), 0),
            Err(LicenseError::Malformed)
        );
    }

    #[test]
    fn resolve_priority() {
        let c = DevKeyClaims {
            holder: "h".into(),
            expires_at: Some(9),
        };
        assert_eq!(
            resolve(true, true, Some(&c)).source,
            LicenseSource::DevUnlock
        );
        assert_eq!(resolve(false, true, Some(&c)).source, LicenseSource::DevKey);
        assert_eq!(resolve(false, true, None), Entitlements::free());
        let pro = resolve(true, true, None);
        assert!(Feature::ALL.iter().all(|f| pro.has(*f)));
        assert!(!Entitlements::free().has(Feature::DropShelf));
    }

    #[test]
    fn themes_gate() {
        let free = Entitlements::free();
        assert!(theme_allowed(ThemeId::ObsidianDark, &free));
        assert!(!theme_allowed(ThemeId::FrostedGlass, &free));
        assert!(theme_allowed(
            ThemeId::FrostedGlass,
            &resolve(true, true, None)
        ));
    }

    #[test]
    fn verifying_key_hex_roundtrip() {
        let hex = to_hex(vk().as_bytes());
        assert_eq!(parse_verifying_key(&hex), Some(vk()));
        assert_eq!(parse_verifying_key("abc"), None);
    }

    #[test]
    fn enforce_turns_off_pro_settings() {
        let mut s = Settings::default();
        s.appearance.theme = ThemeId::FrostedGlass;
        s.general.monitor = MonitorPref::UnderCursor;
        s.bridge.enabled = true;
        s.ai.admin_api_enabled = true;
        s.clipboard.enabled = true;
        let hit = enforce(&mut s, &Entitlements::free());
        assert_eq!(s.appearance.theme, ThemeId::ObsidianDark);
        assert_eq!(s.general.monitor, MonitorPref::Primary);
        assert!(!s.bridge.enabled && !s.ai.admin_api_enabled && !s.clipboard.enabled);
        for f in [
            Feature::ExtraThemes,
            Feature::MultiMonitorPick,
            Feature::AiBridge,
            Feature::AiAdminApi,
            Feature::ClipboardHistory,
        ] {
            assert!(hit.contains(&f), "{f:?}");
        }
        assert!(
            s.modules
                .iter()
                .all(|m| !(m.enabled && matches!(m.id, ModuleId::Shelf | ModuleId::Clipboard)))
        );
        // İkinci çağrı bir şey değiştirmez.
        assert!(enforce(&mut s, &Entitlements::free()).is_empty());
    }

    #[test]
    fn enforce_keeps_everything_for_pro() {
        let mut s = Settings::default();
        s.appearance.theme = ThemeId::FrostedGlass;
        s.bridge.enabled = true;
        let before = s.clone();
        assert!(enforce(&mut s, &resolve(true, true, None)).is_empty());
        assert_eq!(s, before);
    }

    /// Free ilk açılış pano/rafı kapatır; Pro açılınca yalnızca bunlar geri gelir.
    #[test]
    fn auto_locked_defaults_come_back_with_pro() {
        let mut s = Settings::default();
        let hit = enforce(&mut s, &Entitlements::free());
        assert!(remember_auto_locked(&mut s, &hit));
        assert!(!s.clipboard.enabled);
        assert_eq!(
            s.license.auto_locked,
            vec![Feature::DropShelf, Feature::ClipboardHistory]
        );
        assert!(!remember_auto_locked(&mut s, &hit), "tekrar eklenmez");
        // Free'de geri açılmaz.
        assert!(!restore_auto_locked(&mut s, &Entitlements::free()));
        let pro = resolve(true, true, None);
        assert!(restore_auto_locked(&mut s, &pro));
        assert!(s.clipboard.enabled);
        assert!(s.license.auto_locked.is_empty());
        assert!(
            s.modules
                .iter()
                .filter(|m| matches!(m.id, ModuleId::Shelf | ModuleId::Clipboard))
                .all(|m| m.enabled)
        );
        assert!(enforce(&mut s, &pro).is_empty());
    }

    #[test]
    fn user_disabled_pro_features_stay_off() {
        let mut s = Settings::default();
        s.clipboard.enabled = false; // kullanıcı Pro'dayken kendisi kapattı
        assert!(!restore_auto_locked(&mut s, &resolve(true, true, None)));
        assert!(!s.clipboard.enabled);
        // Köprü gibi port açan özellikler hiçbir zaman otomatik geri açılmaz.
        let mut s = Settings::default();
        s.bridge.enabled = true;
        let hit = enforce(&mut s, &Entitlements::free());
        remember_auto_locked(&mut s, &hit);
        assert!(!s.license.auto_locked.contains(&Feature::AiBridge));
    }

    #[test]
    fn hint_shows_last_four() {
        assert_eq!(key_hint("COVA-DEV-abcdef"), "…cdef");
    }
}
