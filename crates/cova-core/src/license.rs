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
    /// Aşama 2: rafta 3'ten fazla öğe.
    UnlimitedShelf,
    /// Aşama 2: panoda 5'ten fazla öğe.
    UnlimitedClipboard,
}

impl Feature {
    pub const ALL: [Feature; 8] = [
        Feature::AiBridge,
        Feature::AiAdminApi,
        Feature::DropShelf,
        Feature::ClipboardHistory,
        Feature::ExtraThemes,
        Feature::MultiMonitorPick,
        Feature::UnlimitedShelf,
        Feature::UnlimitedClipboard,
    ];

    /// Aşama 2: Free sürümde de (sınırlı) açık olanlar.
    pub const FREE: [Feature; 2] = [Feature::DropShelf, Feature::ClipboardHistory];
}

/// Aşama 2: Free sürümde rafın taşıyabileceği öğe sayısı.
pub const FREE_SHELF_LIMIT: usize = 3;
/// Aşama 2: Free sürümde panonun tutabileceği öğe sayısı (sabitliler dahil).
pub const FREE_CLIPBOARD_LIMIT: usize = 5;
/// Pro'da sabitlenmemiş pano geçmişinin bellek sınırı. Sabitliler sınırsızdır.
pub const PRO_CLIPBOARD_HISTORY: usize = 200;
/// İlk açılışta başlayan ücretsiz Pro denemesinin süresi.
pub const TRIAL_DAYS: u64 = 7;
pub const TRIAL_SECS: u64 = TRIAL_DAYS * 24 * 60 * 60;

/// Pano sınırları.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipLimits {
    /// Sabitlenmemiş öğe sınırı.
    pub history: usize,
    /// Sabitliler dahil toplam sınır; `None` = yok.
    pub total: Option<usize>,
}

impl Default for ClipLimits {
    /// Lisans uygulanmadan önceki (Faz 4) davranış.
    fn default() -> Self {
        Self {
            history: crate::clipboard::CLIP_HISTORY_LIMIT,
            total: None,
        }
    }
}

impl ClipLimits {
    /// Toplam sınır varsa en az bir son kopya için yer kalsın diye sabit sınırı
    /// toplamdan bir eksiktir.
    #[must_use]
    pub fn max_pins(&self) -> Option<usize> {
        self.total.map(|t| t.saturating_sub(1))
    }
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
    /// Aşama 2: 7 günlük ücretsiz deneme.
    Trial,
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
    /// Free: raf ve pano sınırlı olarak açık.
    #[must_use]
    pub fn free() -> Self {
        Self {
            features: Feature::FREE.to_vec(),
            ..Self::default()
        }
    }

    /// Raf kapasitesi; `None` = sınırsız.
    #[must_use]
    pub fn shelf_capacity(&self) -> Option<usize> {
        (!self.has(Feature::UnlimitedShelf)).then_some(FREE_SHELF_LIMIT)
    }

    #[must_use]
    pub fn clip_limits(&self) -> ClipLimits {
        if self.has(Feature::UnlimitedClipboard) {
            ClipLimits {
                history: PRO_CLIPBOARD_HISTORY,
                total: None,
            }
        } else {
            ClipLimits {
                history: FREE_CLIPBOARD_LIMIT,
                total: Some(FREE_CLIPBOARD_LIMIT),
            }
        }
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
    /// Aşama 2: denemenin bitişi (Unix saniyesi); deneme hiç başlamadıysa `None`.
    #[ts(type = "number | null")]
    pub trial_ends_at: Option<u64>,
    /// Denemeden kalan tam gün sayısı (yukarı yuvarlanır); bittiyse 0.
    pub trial_days_left: Option<u32>,
    pub free_shelf_limit: u32,
    pub free_clipboard_limit: u32,
    /// Adım 3/3: bu derlemede satın alınan lisans (Polar) etkinleştirilebilir mi.
    pub purchase_configured: bool,
    /// Bu bilgisayarda etkin satın alınmış lisansın durumu.
    pub purchase: Option<crate::polar::PurchaseView>,
    /// `COVA_PURCHASE_URL` derlemede verildi mi ("Pro'ya Geç" satın alma sayfasını açar).
    pub purchase_link: bool,
    /// `COVA_SUPPORT_URL` derlemede verildi mi.
    pub support_link: bool,
}

/// Denemenin bitişi.
#[must_use]
pub const fn trial_ends_at(started_at: u64) -> u64 {
    started_at.saturating_add(TRIAL_SECS)
}

/// Denemeden kalan gün (yukarı yuvarlanmış). Deneme bittiyse 0.
#[must_use]
pub fn trial_days_left(started_at: u64, now_s: u64) -> u32 {
    let left = trial_ends_at(started_at).saturating_sub(now_s);
    u32::try_from(left.div_ceil(24 * 60 * 60)).unwrap_or(u32::MAX)
}

/// Deneme başlangıcı: ayar dosyasındaki ve kasadaki değerlerden erken olanı.
/// Biri silinse de deneme yeniden başlamaz. İkisi de yoksa şimdi başlar.
#[must_use]
pub fn trial_start(settings: Option<u64>, vault: Option<u64>, now_s: u64) -> u64 {
    match (settings, vault) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => now_s,
    }
    // Saat geri alınmışsa gelecekteki bir başlangıç denemeyi uzatmasın.
    .min(now_s)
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

/// Satın alınmış (Polar) lisanstan gelen yetki. `valid_until` anahtarın kendi
/// bitişidir; çevrimdışı tolerans ayrıca `polar::PolarRecord::entitles` ile denetlenir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PurchaseClaims {
    pub valid_until: Option<u64>,
}

/// Yetkiyi hesaplar. Öncelik: Dev Unlock > satın alınmış lisans > geçerli
/// geliştirici anahtarı > süren deneme > ücretsiz.
#[must_use]
pub fn resolve(
    dev_unlock_allowed: bool,
    dev_unlock: bool,
    purchased: Option<PurchaseClaims>,
    key: Option<&DevKeyClaims>,
    trial: Option<TrialClock>,
) -> Entitlements {
    if dev_unlock_allowed && dev_unlock {
        return Entitlements::pro(LicenseSource::DevUnlock, None, None);
    }
    if let Some(p) = purchased {
        return Entitlements::pro(LicenseSource::Purchased, None, p.valid_until);
    }
    if let Some(c) = key {
        return Entitlements::pro(LicenseSource::DevKey, Some(c.holder.clone()), c.expires_at);
    }
    if let Some(t) = trial {
        let ends = trial_ends_at(t.started_at);
        if t.now_s < ends {
            return Entitlements::pro(LicenseSource::Trial, None, Some(ends));
        }
    }
    Entitlements::free()
}

/// Deneme hesabı için başlangıç ve şimdiki zaman (Unix saniyesi).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrialClock {
    pub started_at: u64,
    pub now_s: u64,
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
    fn purchased_licence_beats_trial_and_dev_key_but_not_dev_unlock() {
        let p = Some(PurchaseClaims {
            valid_until: Some(9),
        });
        let c = DevKeyClaims {
            holder: "x".into(),
            expires_at: None,
        };
        let e = resolve(
            false,
            false,
            p,
            Some(&c),
            Some(TrialClock {
                started_at: 1,
                now_s: 2,
            }),
        );
        assert_eq!(e.source, LicenseSource::Purchased);
        assert_eq!(e.valid_until, Some(9));
        assert_eq!(e.tier, Tier::Pro);
        assert_eq!(
            resolve(true, true, p, None, None).source,
            LicenseSource::DevUnlock
        );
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
            resolve(true, true, None, Some(&c), None).source,
            LicenseSource::DevUnlock
        );
        assert_eq!(
            resolve(false, true, None, Some(&c), None).source,
            LicenseSource::DevKey
        );
        assert_eq!(resolve(false, true, None, None, None), Entitlements::free());
        let pro = resolve(true, true, None, None, None);
        assert!(Feature::ALL.iter().all(|f| pro.has(*f)));
        let free = Entitlements::free();
        assert!(free.has(Feature::DropShelf) && free.has(Feature::ClipboardHistory));
        assert!(!free.has(Feature::UnlimitedShelf) && !free.has(Feature::UnlimitedClipboard));
        assert_eq!(free.shelf_capacity(), Some(FREE_SHELF_LIMIT));
        assert_eq!(free.clip_limits().total, Some(FREE_CLIPBOARD_LIMIT));
        assert_eq!(pro.shelf_capacity(), None);
        assert_eq!(pro.clip_limits().total, None);
    }

    #[test]
    fn trial_is_pro_for_seven_days() {
        let day = 24 * 60 * 60;
        let t = |now_s| {
            Some(TrialClock {
                started_at: 1_000,
                now_s,
            })
        };
        let e = resolve(false, false, None, None, t(1_000 + day));
        assert_eq!(e.source, LicenseSource::Trial);
        assert_eq!(e.valid_until, Some(1_000 + TRIAL_SECS));
        assert!(Feature::ALL.iter().all(|f| e.has(*f)));
        assert_eq!(
            resolve(false, false, None, None, t(1_000 + TRIAL_SECS)),
            Entitlements::free()
        );
        // Anahtar ve Dev Unlock denemenin önündedir.
        let c = DevKeyClaims {
            holder: "h".into(),
            expires_at: None,
        };
        assert_eq!(
            resolve(false, false, None, Some(&c), t(1_000)).source,
            LicenseSource::DevKey
        );
        assert_eq!(
            resolve(true, true, None, None, t(1_000)).source,
            LicenseSource::DevUnlock
        );
    }

    #[test]
    fn trial_days_round_up_and_start_cannot_move_forward() {
        let day = 24 * 60 * 60;
        assert_eq!(trial_days_left(0, 0), 7);
        assert_eq!(trial_days_left(0, 1), 7);
        assert_eq!(trial_days_left(0, 6 * day + 1), 1);
        assert_eq!(trial_days_left(0, 7 * day), 0);
        assert_eq!(trial_days_left(0, 99 * day), 0);
        assert_eq!(trial_start(Some(50), Some(40), 100), 40);
        assert_eq!(trial_start(None, Some(40), 100), 40);
        assert_eq!(trial_start(Some(50), None, 100), 50);
        assert_eq!(trial_start(None, None, 100), 100);
        // Gelecekteki bir başlangıç (saat geri alındı) şimdiye çekilir.
        assert_eq!(trial_start(Some(500), None, 100), 100);
    }

    #[test]
    fn themes_gate() {
        let free = Entitlements::free();
        assert!(theme_allowed(ThemeId::ObsidianDark, &free));
        assert!(!theme_allowed(ThemeId::FrostedGlass, &free));
        assert!(theme_allowed(
            ThemeId::FrostedGlass,
            &resolve(true, true, None, None, None)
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
        assert!(!s.bridge.enabled && !s.ai.admin_api_enabled);
        for f in [
            Feature::ExtraThemes,
            Feature::MultiMonitorPick,
            Feature::AiBridge,
            Feature::AiAdminApi,
        ] {
            assert!(hit.contains(&f), "{f:?}");
        }
        // Aşama 2: raf ve pano Free'de sınırlı olarak açık kalır.
        assert!(s.clipboard.enabled);
        assert!(!hit.contains(&Feature::ClipboardHistory) && !hit.contains(&Feature::DropShelf));
        // İkinci çağrı bir şey değiştirmez.
        assert!(enforce(&mut s, &Entitlements::free()).is_empty());
    }

    #[test]
    fn enforce_keeps_everything_for_pro() {
        let mut s = Settings::default();
        s.appearance.theme = ThemeId::FrostedGlass;
        s.bridge.enabled = true;
        let before = s.clone();
        assert!(enforce(&mut s, &resolve(true, true, None, None, None)).is_empty());
        assert_eq!(s, before);
    }

    /// Yetkisi olmayan bir derleme pano/rafı kapatır; yetki gelince yalnızca
    /// bunlar geri gelir. (Aşama 2'den beri Free'de ikisi de açık.)
    #[test]
    fn auto_locked_defaults_come_back_with_pro() {
        let none = Entitlements::default();
        let mut s = Settings::default();
        let hit = enforce(&mut s, &none);
        assert!(remember_auto_locked(&mut s, &hit));
        assert!(!s.clipboard.enabled);
        assert_eq!(
            s.license.auto_locked,
            vec![Feature::DropShelf, Feature::ClipboardHistory]
        );
        assert!(!remember_auto_locked(&mut s, &hit), "tekrar eklenmez");
        // Yetki yokken geri açılmaz.
        assert!(!restore_auto_locked(&mut s, &none));
        let pro = resolve(true, true, None, None, None);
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
        assert!(!restore_auto_locked(
            &mut s,
            &resolve(true, true, None, None, None)
        ));
        assert!(!s.clipboard.enabled);
        // Köprü gibi port açan özellikler hiçbir zaman otomatik geri açılmaz.
        let mut s = Settings::default();
        s.bridge.enabled = true;
        let hit = enforce(&mut s, &Entitlements::default());
        remember_auto_locked(&mut s, &hit);
        assert!(!s.license.auto_locked.contains(&Feature::AiBridge));
    }

    #[test]
    fn hint_shows_last_four() {
        assert_eq!(key_hint("COVA-DEV-abcdef"), "…cdef");
    }
}
