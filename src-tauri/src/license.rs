//! Lisans katmanı (ARCHITECTURE.md §12.4).
//!
//! Yetki her zaman Rust'ta hesaplanır ve ayarlara uygulanır; arayüz yalnızca
//! gösterir. Geliştirici anahtarı yalnızca işletim sistemi kasasında saklanır ve
//! ağa gönderilmez. Satın alınan lisans Polar ile etkinleştirilir (§30.3); anahtar
//! yalnızca kasada durur ve yalnızca Polar'ın lisans uçlarına gönderilir.

use cova_core::license::{
    self, DevKeyClaims, Entitlements, Feature, LicenseError, LicenseSource, LicenseView,
    PurchaseClaims, TrialClock, key_hint,
};
use cova_core::polar::{self, PolarError, PolarRecord, PurchaseView};
use cova_core::settings::Settings;
use cova_platform::PlatformServices;
use cova_platform::polar::PolarClient;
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
/// Adım 3/3: bu bilgisayarın Polar etkinleştirme kaydı (anahtarsız JSON).
pub const POLAR_SECRET: &str = "polar_license";
/// Deneme bitişini yakalamak için yoklama aralığı (uyku/hazırda bekletmeye dayanıklı).
const TRIAL_CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// Tek tık kilit açma bu derlemede var mı (§30.1).
///
/// Varsayılan özellikler `hide-dev-unlock` içerir, yani sürüm derlemesi onu
/// gizler. Hata ayıklama derlemesi ve `dev-unlock` özelliğiyle derlenen kişisel
/// test paketi onu gösterir.
pub const DEV_UNLOCK_AVAILABLE: bool = cfg!(debug_assertions)
    || cfg!(feature = "dev-unlock")
    || cfg!(not(feature = "hide-dev-unlock"));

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

/// Yerel geliştirici anahtarı doğrulayıcısı; ağ kullanmaz.
#[derive(Debug, Clone, Copy)]
pub struct DevVerifier;

impl DevVerifier {
    pub fn activate(self, key: &str) -> Result<Entitlements, LicenseError> {
        let claims = verify_key(key)?;
        Ok(license::resolve(false, false, None, Some(&claims), None))
    }
}

fn is_dev_key(key: &str) -> bool {
    key.trim().starts_with(license::DEV_KEY_PREFIX)
}

fn verify_key(key: &str) -> Result<DevKeyClaims, LicenseError> {
    if !is_dev_key(key) {
        // Satın alınmış anahtarlar Polar yolundan geçer (`activate_purchased`).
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

fn polar_record(services: &PlatformServices) -> Option<PolarRecord> {
    match services.secrets.get(POLAR_SECRET) {
        Ok(v) => v.as_deref().and_then(PolarRecord::from_json),
        Err(e) => {
            tracing::warn!("lisans kaydı kasadan okunamadı: {e}");
            None
        }
    }
}

fn stored_key(services: &PlatformServices) -> Option<String> {
    match services.secrets.get(SECRET_NAME) {
        Ok(k) => k,
        Err(e) => {
            tracing::warn!("lisans anahtarı kasadan okunamadı: {e}");
            None
        }
    }
}

/// Kasadaki anahtar, Polar kaydı ve ayara göre yetki. İkinci değer, kasadaki
/// anahtar artık Pro vermiyorsa nedenidir (`license.error.<key>`).
pub fn compute(
    services: &PlatformServices,
    settings: &Settings,
) -> (Entitlements, Option<&'static str>) {
    let now = now_unix_s();
    let stored = stored_key(services);
    let mut claims = None;
    let mut purchased = None;
    let mut err = None;
    match stored.as_deref() {
        Some(k) if is_dev_key(k) => match verify_key(k) {
            Ok(c) => claims = Some(c),
            Err(e) => err = Some(e.key()),
        },
        Some(_) => match polar_record(services) {
            Some(r) => match r.entitles(now) {
                Some(_) => {
                    purchased = Some(PurchaseClaims {
                        valid_until: r.expires_at,
                    });
                }
                None if r.expires_at.is_some_and(|e| now >= e) => err = Some("expired"),
                None => err = Some("offline_expired"),
            },
            None => err = Some("purchase_inactive"),
        },
        None => {}
    }
    (
        license::resolve(
            DEV_UNLOCK_AVAILABLE,
            settings.license.dev_unlock,
            purchased,
            claims.as_ref(),
            settings
                .license
                .trial_started_at
                .map(|started_at| TrialClock {
                    started_at,
                    now_s: now,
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
        key_error: err.map(str::to_owned),
        trial_ends_at: s.license.trial_started_at.map(license::trial_ends_at),
        trial_days_left: s
            .license
            .trial_started_at
            .map(|t| license::trial_days_left(t, now_unix_s())),
        free_shelf_limit: u32::try_from(license::FREE_SHELF_LIMIT).unwrap_or(u32::MAX),
        free_clipboard_limit: u32::try_from(license::FREE_CLIPBOARD_LIMIT).unwrap_or(u32::MAX),
        purchase_configured: crate::links::polar_config().is_some(),
        purchase: stored_key(&state.services)
            .filter(|k| !is_dev_key(k))
            .and_then(|_| polar_record(&state.services))
            .map(|r| PurchaseView::from(&r)),
        purchase_link: crate::links::purchase_url().is_some(),
        support_link: crate::links::support_url().is_some(),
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
            // Satın alınan lisans günde bir kez sessizce yeniden doğrulanır.
            revalidate(&app, false).await;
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

fn polar_client() -> Result<PolarClient, PolarError> {
    let cfg = crate::links::polar_config().ok_or(PolarError::NotConfigured)?;
    PolarClient::new(cfg)
}

fn save_record(services: &PlatformServices, r: &PolarRecord) -> CmdResult<()> {
    services.secrets.set(POLAR_SECRET, &r.to_json())?;
    Ok(())
}

/// Anahtarı etkinleştirir: geliştirici anahtarı yerelde, satın alınan anahtar
/// Polar'da bu bilgisayar için yeni bir etkinleştirme olarak.
pub async fn activate_key(app: &AppHandle, key: &str) -> CmdResult<LicenseView> {
    let key = key.trim().to_owned();
    if is_dev_key(&key) {
        DevVerifier
            .activate(&key)
            .map_err(|e| CommandError::License(e.key()))?;
        let state = app.state::<AppState>();
        state.services.secrets.set(SECRET_NAME, &key)?;
        // Önceki satın alınmış etkinleştirme kaydı bu anahtarla geçersizdir.
        let _ = state.services.secrets.delete(POLAR_SECRET);
        crate::update_settings(app, &json!({ "license": { "keyHint": key_hint(&key) } }))?;
        return refresh(app);
    }
    if !polar::looks_like_purchased_key(&key) {
        return Err(CommandError::License(LicenseError::Malformed.key()));
    }
    let client = polar_client().map_err(|e| CommandError::License(e.key()))?;
    let services = app.state::<AppState>().services.clone();
    // Bu bilgisayarda başka bir anahtarın etkinleştirmesi varsa önce onu kaldır
    // ki eski lisansın cihaz hakkı boşa gitmesin. Başarısızlık engel değildir.
    if let (Some(old), Some(rec)) = (stored_key(&services), polar_record(&services))
        && !is_dev_key(&old)
        && old != key
        && let Err(e) = client.deactivate(&old, &rec.activation_id).await
    {
        tracing::warn!("önceki lisans etkinleştirmesi kaldırılamadı: {}", e.key());
    }
    let label = polar::activation_label(std::env::var("COMPUTERNAME").ok().as_deref());
    let activated = client
        .activate(&key, &label)
        .await
        .map_err(|e| CommandError::License(e.key()))?;
    let record = PolarRecord::from_activation(&activated, now_unix_s());
    services.secrets.set(SECRET_NAME, &key)?;
    save_record(&services, &record)?;
    tracing::info!(limit = ?record.limit_activations, "lisans bu bilgisayarda etkinleştirildi");
    crate::update_settings(app, &json!({ "license": { "keyHint": key_hint(&key) } }))?;
    refresh(app)
}

/// "Bu bilgisayardan lisansı kaldır": Polar'daki etkinleştirmeyi siler ve cihaz
/// hakkını boşaltır. İnternet yoksa hiçbir şey silinmez ve hata döner.
pub async fn deactivate_this_device(app: &AppHandle) -> CmdResult<LicenseView> {
    let services = app.state::<AppState>().services.clone();
    let key = stored_key(&services)
        .filter(|k| !is_dev_key(k))
        .ok_or(CommandError::License("purchase_inactive"))?;
    if let Some(rec) = polar_record(&services) {
        polar_client()
            .map_err(|e| CommandError::License(e.key()))?
            .deactivate(&key, &rec.activation_id)
            .await
            .map_err(|e| CommandError::License(e.key()))?;
    }
    services.secrets.delete(POLAR_SECRET)?;
    services.secrets.delete(SECRET_NAME)?;
    tracing::info!("lisans bu bilgisayardan kaldırıldı");
    crate::update_settings(app, &json!({ "license": { "keyHint": null } }))?;
    refresh(app)
}

/// Satın alınan lisansı Polar'da yeniden doğrular. `force` değilse yalnızca
/// zamanı geldiyse. Geçici ağ hatası kaydı bozmaz (çevrimdışı tolerans sürer);
/// Polar lisansın geçersiz olduğunu söylerse kayıt silinir ve Free'ye inilir.
pub async fn revalidate(app: &AppHandle, force: bool) -> Option<PolarError> {
    let services = app.state::<AppState>().services.clone();
    let key = stored_key(&services).filter(|k| !is_dev_key(k))?;
    let mut rec = polar_record(&services)?;
    let now = now_unix_s();
    if !force && !rec.due(now) {
        return None;
    }
    let result = match polar_client() {
        Ok(c) => c.validate(&key, &rec.activation_id).await,
        Err(e) => Err(e),
    };
    let err = match result {
        Ok(v) => {
            rec.apply_validation(&v, now);
            if let Err(e) = save_record(&services, &rec) {
                tracing::warn!("lisans kaydı yazılamadı: {e}");
            }
            None
        }
        Err(e) if e.is_definitive() => {
            tracing::warn!("lisans artık geçerli değil: {}", e.key());
            let _ = services.secrets.delete(POLAR_SECRET);
            Some(e)
        }
        Err(e) => {
            tracing::info!(
                "lisans doğrulanamadı, çevrimdışı tolerans sürüyor: {}",
                e.key()
            );
            Some(e)
        }
    };
    if let Err(e) = refresh(app) {
        tracing::warn!("lisans yenilemesi başarısız: {e}");
    }
    err
}

pub fn clear_key(app: &AppHandle) -> CmdResult<LicenseView> {
    let services = &app.state::<AppState>().services;
    services.secrets.delete(SECRET_NAME)?;
    services.secrets.delete(POLAR_SECRET)?;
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

    /// Satın alınan anahtar yerel geliştirici doğrulayıcısından geçmez; Polar'a gider.
    #[test]
    fn purchased_keys_take_the_polar_path() {
        assert!(!is_dev_key("ABCD-EFGH-1234"));
        assert_eq!(verify_key("ABCD-EFGH-1234"), Err(LicenseError::Unsupported));
        assert!(polar::looks_like_purchased_key("ABCD-EFGH-1234"));
    }

    /// Bu derlemede Polar kimliği verilmediyse etkinleştirme açıkça "yapılandırılmamış" der.
    #[test]
    fn unconfigured_build_reports_not_configured() {
        if crate::links::polar_config().is_none() {
            assert!(matches!(polar_client(), Err(PolarError::NotConfigured)));
        }
    }
}
