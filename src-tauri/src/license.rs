//! Lisans katmanı (ARCHITECTURE.md §12.4).
//!
//! Yetki her zaman Rust'ta hesaplanır ve ayarlara uygulanır; arayüz yalnızca
//! gösterir. Geliştirici anahtarı yalnızca işletim sistemi kasasında saklanır ve
//! ağa gönderilmez. Satın alma (LemonSqueezy) henüz bağlı değildir.

use cova_core::license::{
    self, DevKeyClaims, Entitlements, Feature, LicenseError, LicenseSource, LicenseView,
    TrialClock, key_hint,
};
use cova_core::settings::Settings;
use cova_platform::PlatformServices;
use ed25519_dalek::VerifyingKey;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use crate::error::{CmdResult, CommandError};
use crate::state::AppState;

/// Kasadaki geliştirici anahtarının adı.
pub const SECRET_NAME: &str = "license_key";
/// Aşama 2: deneme başlangıcının kasadaki kopyası. Ayar dosyası silinse de
/// deneme yeniden başlamasın diye ikisinden erken olanı geçerlidir.
pub const TRIAL_SECRET: &str = "trial_started_at";
/// Deneme bitişini yakalamak için yoklama aralığı (uyku/hazırda bekletmeye dayanıklı).
const TRIAL_CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// Tek tık kilit açma bu derlemede var mı.
pub const DEV_UNLOCK_AVAILABLE: bool = cfg!(not(feature = "hide-dev-unlock"));

/// Geliştirici anahtarlarını doğrulayan genel anahtar.
///
/// Derleme sırasında `COVA_DEV_PUBKEY` (32 bayt hex) verilirse o kullanılır.
/// Verilmezse yalnızca hata ayıklama derlemelerinde gömülü test anahtarı devreye
/// girer; sürüm derlemesi o zaman `COVA-DEV-` anahtarlarını kabul etmez.
pub fn dev_verifier() -> Option<VerifyingKey> {
    if let Some(hex) = option_env!("COVA_DEV_PUBKEY") {
        return license::parse_verifying_key(hex);
    }
    #[cfg(debug_assertions)]
    {
        Some(test_signing_key().verifying_key())
    }
    #[cfg(not(debug_assertions))]
    {
        None
    }
}

/// Yalnızca geliştirme derlemeleri için test anahtarı. `scripts/dev-key.mjs` aynı
/// tohumu kullanır. Sürüm derlemesine girmez.
#[cfg(debug_assertions)]
pub const TEST_SEED: [u8; 32] = *b"cova-dev-test-seed-do-not-ship!!";

#[cfg(debug_assertions)]
fn test_signing_key() -> ed25519_dalek::SigningKey {
    ed25519_dalek::SigningKey::from_bytes(&TEST_SEED)
}

fn now_unix_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Lisans doğrulayıcı arayüzü (§12.4). Doğrulama yereldir veya (ileride) ağa gider.
pub trait LicenseVerifier: Send + Sync {
    fn activate(&self, key: &str) -> Result<Entitlements, LicenseError>;
}

/// Yerel geliştirici anahtarı doğrulayıcısı; ağ kullanmaz.
#[derive(Debug, Clone, Copy)]
pub struct DevVerifier;

impl LicenseVerifier for DevVerifier {
    fn activate(&self, key: &str) -> Result<Entitlements, LicenseError> {
        let claims = verify_key(key)?;
        Ok(license::resolve(false, false, Some(&claims), None))
    }
}

/// Satın alınmış lisanslar için yer tutucu. LemonSqueezy hesabı ve ürün kimliği
/// karara bağlanana kadar hiçbir ağ çağrısı yapmaz ve arayüzde görünmez.
#[derive(Debug, Clone, Copy)]
pub struct LemonSqueezyVerifier;

impl LicenseVerifier for LemonSqueezyVerifier {
    fn activate(&self, _key: &str) -> Result<Entitlements, LicenseError> {
        Err(LicenseError::Unsupported)
    }
}

fn verify_key(key: &str) -> Result<DevKeyClaims, LicenseError> {
    if !key.trim().starts_with(license::DEV_KEY_PREFIX) {
        // Satın alınmış anahtarlar `LemonSqueezyVerifier` bağlanınca desteklenecek.
        return Err(LicenseError::Unsupported);
    }
    let vk = dev_verifier().ok_or(LicenseError::NoVerifier)?;
    license::verify_dev_key(key, &vk, now_unix_s())
}

/// İlk açılışta 7 günlük Pro denemesini başlatır; sonraki açılışlarda ayardaki
/// ve kasadaki başlangıcı eşitler. Ayar değiştiyse `true` döner (çağıran kaydeder).
pub fn ensure_trial(services: &PlatformServices, settings: &mut Settings) -> bool {
    let now = now_unix_s();
    let vault = match services.secrets.get(TRIAL_SECRET) {
        Ok(v) => v.and_then(|v| v.trim().parse::<u64>().ok()),
        Err(e) => {
            tracing::warn!("deneme kaydı kasadan okunamadı: {e}");
            None
        }
    };
    let start = license::trial_start(settings.license.trial_started_at, vault, now);
    if vault != Some(start)
        && let Err(e) = services.secrets.set(TRIAL_SECRET, &start.to_string())
    {
        tracing::warn!("deneme kaydı kasaya yazılamadı: {e}");
    }
    if settings.license.trial_started_at == Some(start) {
        return false;
    }
    settings.license.trial_started_at = Some(start);
    true
}

/// Kasadaki anahtar ve ayara göre yetki. İkinci değer, kasadaki anahtar artık
/// geçersizse nedenidir.
pub fn compute(
    services: &PlatformServices,
    settings: &Settings,
) -> (Entitlements, Option<LicenseError>) {
    let stored = match services.secrets.get(SECRET_NAME) {
        Ok(k) => k,
        Err(e) => {
            tracing::warn!("lisans anahtarı kasadan okunamadı: {e}");
            None
        }
    };
    let (claims, err) = match stored.as_deref().map(verify_key) {
        Some(Ok(c)) => (Some(c), None),
        Some(Err(e)) => (None, Some(e)),
        None => (None, None),
    };
    (
        license::resolve(
            DEV_UNLOCK_AVAILABLE,
            settings.license.dev_unlock,
            claims.as_ref(),
            settings
                .license
                .trial_started_at
                .map(|started_at| TrialClock {
                    started_at,
                    now_s: now_unix_s(),
                }),
        ),
        err,
    )
}

pub fn view(app: &AppHandle) -> LicenseView {
    let state = app.state::<AppState>();
    let s = state.settings();
    let (entitlements, err) = compute(&state.services, &s);
    LicenseView {
        owner_badge: !cfg!(debug_assertions)
            && entitlements.source == license::LicenseSource::DevUnlock,
        entitlements,
        dev_unlock_available: DEV_UNLOCK_AVAILABLE,
        dev_key_supported: dev_verifier().is_some(),
        key_hint: s.license.key_hint.clone(),
        key_error: err.map(|e| e.key().to_owned()),
        trial_ends_at: s.license.trial_started_at.map(license::trial_ends_at),
        trial_days_left: s
            .license
            .trial_started_at
            .map(|t| license::trial_days_left(t, now_unix_s())),
        free_shelf_limit: u32::try_from(license::FREE_SHELF_LIMIT).unwrap_or(u32::MAX),
        free_clipboard_limit: u32::try_from(license::FREE_CLIPBOARD_LIMIT).unwrap_or(u32::MAX),
    }
}

/// Deneme bitince yetkiyi Free'ye indirir. Bilgisayar uykudan uyansa da
/// kaçmasın diye bekleme yerine aralıklı yoklama kullanılır.
pub fn spawn_trial_watch(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut tick = tokio::time::interval(TRIAL_CHECK_EVERY);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tick.tick().await;
            let ended = {
                let ent = app.state::<AppState>().license.lock().clone();
                ent.source == LicenseSource::Trial
                    && ent.valid_until.is_some_and(|u| now_unix_s() >= u)
            };
            if ended {
                tracing::info!("Pro denemesi bitti; Free sürüme geçiliyor");
                if let Err(e) = refresh(&app) {
                    tracing::warn!("deneme sonu yenilemesi başarısız: {e}");
                }
            }
        }
    });
}

/// Yetkiyi yeniden hesaplar, ayarlara uygular ve arayüze yayınlar.
pub fn refresh(app: &AppHandle) -> CmdResult<LicenseView> {
    let state = app.state::<AppState>();
    let (ent, _) = compute(&state.services, &state.settings());
    *state.license.lock() = ent.clone();
    // Raf ve pano sınırları (Free 3/5, Pro sınırsız) hemen uygulanır.
    if state.productivity.apply_limits(&ent) {
        crate::productivity::emit_shelf(app);
        crate::productivity::emit_clipboard(app);
    }
    let mut next = state.settings();
    let locked = license::enforce(&mut next, &ent);
    license::remember_auto_locked(&mut next, &locked);
    // Pro açıldıysa Free'de kendiliğinden kapatılan pano/raf geri gelir.
    let restored = license::restore_auto_locked(&mut next, &ent);
    if !locked.is_empty() || restored {
        // Kilitlenen ayarlar normal güncelleme yolundan kapatılır ki çalışma
        // zamanı (köprü, pano, ada konumu) aynı anda uyum sağlasın.
        let patch = serde_json::to_value(&next)
            .map_err(|e| CommandError::Invalid(format!("ayar dönüştürülemedi: {e}")))?;
        crate::update_settings(app, &patch)?;
    }
    let v = view(app);
    if let Err(e) = app.emit("license://changed", &v) {
        tracing::warn!("lisans olayı gönderilemedi: {e}");
    }
    // Tepsideki Pro tema kilitleri yetkiyle birlikte değişir.
    crate::tray::refresh(app);
    Ok(v)
}

/// Bir özellik kilitliyse komutu durdurur.
pub fn require(app: &AppHandle, f: Feature) -> CmdResult<()> {
    if app.state::<AppState>().license.lock().has(f) {
        Ok(())
    } else {
        Err(CommandError::Locked(f))
    }
}

pub fn set_dev_unlock(app: &AppHandle, on: bool) -> CmdResult<LicenseView> {
    if on && !DEV_UNLOCK_AVAILABLE {
        return Err(CommandError::Invalid(
            "bu derlemede geliştirici kilidi kapalı".to_owned(),
        ));
    }
    crate::update_settings(app, &json!({ "license": { "devUnlock": on } }))?;
    refresh(app)
}

fn verifier_for(key: &str) -> &'static dyn LicenseVerifier {
    if key.starts_with(license::DEV_KEY_PREFIX) {
        &DevVerifier
    } else {
        &LemonSqueezyVerifier
    }
}

pub fn activate_key(app: &AppHandle, key: &str) -> CmdResult<LicenseView> {
    let key = key.trim();
    verifier_for(key)
        .activate(key)
        .map_err(|e| CommandError::License(e.key()))?;
    let state = app.state::<AppState>();
    state.services.secrets.set(SECRET_NAME, key)?;
    crate::update_settings(app, &json!({ "license": { "keyHint": key_hint(key) } }))?;
    refresh(app)
}

pub fn clear_key(app: &AppHandle) -> CmdResult<LicenseView> {
    app.state::<AppState>()
        .services
        .secrets
        .delete(SECRET_NAME)?;
    crate::update_settings(app, &json!({ "license": { "keyHint": null } }))?;
    refresh(app)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::Signer;

    #[test]
    fn debug_build_accepts_test_key() {
        let p = license::dev_key_payload("Muhittin", None);
        let sig = test_signing_key().sign(p.as_bytes()).to_bytes();
        let key = license::format_dev_key(&p, &sig);
        let ent = DevVerifier.activate(&key).unwrap();
        assert_eq!(ent.source, license::LicenseSource::DevKey);
        assert_eq!(ent.holder.as_deref(), Some("Muhittin"));
    }

    /// `node scripts/dev-key.mjs sign --test "Script Test"` çıktısı: betik ile
    /// Rust doğrulayıcısı aynı biçimde anlaşıyor.
    #[test]
    fn script_signed_test_key_is_accepted() {
        let key = "COVA-DEV-76317c53637269707420546573747c30.10a7710c37cce100ebe59bb6a71cfdf8daa562f1710d981044d887e6a903c4c6557007c7314fc897fbecfd5fd52c84c6e9533bdda12dadf55da2869d2296d509";
        let ent = DevVerifier.activate(key).unwrap();
        assert_eq!(ent.holder.as_deref(), Some("Script Test"));
        assert_eq!(ent.valid_until, None);
    }

    #[test]
    fn purchased_keys_are_not_supported_yet() {
        assert_eq!(verify_key("ABCD-EFGH-1234"), Err(LicenseError::Unsupported));
    }
}
