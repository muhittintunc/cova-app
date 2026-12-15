//! Mikrofon/kamera kullanım tespiti (ARCHITECTURE.md §8.D).
//!
//! Windows, bir uygulama mikrofonu veya kamerayı açtığında
//! `HKCU\...\CapabilityAccessManager\ConsentStore\{microphone,webcam}` altında o
//! uygulamanın anahtarına `LastUsedTimeStart` yazar, kapatınca `LastUsedTimeStop`'u
//! doldurur. Başlamış ama bitmemiş her kayıt "şu an kullanımda" demektir. Paketli
//! uygulamalar doğrudan, klasik uygulamalar `NonPackaged` altında tutulur.
//!
//! Bir `cova-privacy` iş parçacığı iki anahtarı `RegNotifyChangeKeyValue` ile izler;
//! değişiklik olunca yeniden tarar. Kaçan bildirimlere karşı 3 sn'de bir de tarar.
//! Bu gösterge ayarlarla kapatılamaz (gizlilik noktaları her zaman görünür).

use std::sync::Arc;

use parking_lot::Mutex;
use tokio::sync::broadcast;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME,
    RRF_RT_QWORD, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForMultipleObjects};
use windows::core::{HSTRING, PCWSTR, PWSTR};

use cova_core::model::PrivacyState;

use crate::error::PlatformError;
use crate::native_logic::{consent_app_name, consent_in_use, from_wide, normalize_app_list};
use crate::traits::PrivacyMonitor;

const CONSENT_STORE: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
const MICROPHONE: &str = "microphone";
const WEBCAM: &str = "webcam";
const NON_PACKAGED: &str = "NonPackaged";
const SAFETY_POLL_MS: u32 = 3_000;
const CHANNEL: usize = 16;

/// Kayıt defteri tabanlı gizlilik izleyicisi.
#[derive(Debug)]
pub struct RegistryPrivacy {
    tx: broadcast::Sender<PrivacyState>,
    current: Arc<Mutex<PrivacyState>>,
}

impl RegistryPrivacy {
    pub fn new() -> Result<Self, PlatformError> {
        if RegKey::open(&format!(r"{CONSENT_STORE}\{MICROPHONE}")).is_none() {
            return Err(PlatformError::Unsupported(
                "bu Windows sürümünde izin deposu yok",
            ));
        }
        let tx = broadcast::channel(CHANNEL).0;
        let current = Arc::new(Mutex::new(scan()));
        let (t, c) = (tx.clone(), Arc::clone(&current));
        std::thread::Builder::new()
            .name("cova-privacy".into())
            .spawn(move || watch(t, c))
            .map_err(|e| PlatformError::Os(e.to_string()))?;
        Ok(Self { tx, current })
    }
}

/// Kapanınca kendini kapatan kayıt defteri anahtarı.
struct RegKey(HKEY);

impl RegKey {
    fn open(path: &str) -> Option<Self> {
        let mut key = HKEY::default();
        let path = HSTRING::from(path);
        // SAFETY: `path` çağrı süresince yaşar; başarılı olursa `key` geçerli bir tanıtıcıdır
        // ve `Drop` ile kapatılır.
        let r = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &path, None, KEY_READ, &mut key) };
        (r == ERROR_SUCCESS).then_some(Self(key))
    }

    fn subkeys(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut buf = [0u16; 512];
        for index in 0.. {
            let mut len = buf.len() as u32;
            // SAFETY: `buf` ve `len` geçerli; Windows en fazla `len` karakter yazar.
            let r = unsafe {
                RegEnumKeyExW(
                    self.0,
                    index,
                    Some(PWSTR(buf.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if r == ERROR_NO_MORE_ITEMS {
                break;
            }
            if r == ERROR_SUCCESS {
                out.push(from_wide(&buf[..len as usize]));
            }
        }
        out
    }

    fn qword(&self, subkey: &str, value: &str) -> u64 {
        let (sub, val) = (HSTRING::from(subkey), HSTRING::from(value));
        let mut data = 0u64;
        let mut size = std::mem::size_of::<u64>() as u32;
        // SAFETY: Hedef 8 baytlık bir u64; `RRF_RT_QWORD` başka türü reddeder.
        let r = unsafe {
            RegGetValueW(
                self.0,
                &sub,
                &val,
                RRF_RT_QWORD,
                None,
                Some((&mut data as *mut u64).cast()),
                Some(&mut size),
            )
        };
        if r == ERROR_SUCCESS { data } else { 0 }
    }

    /// Bu anahtarın altındaki uygulamalardan şu an kullananlar.
    fn apps_in_use(&self) -> Vec<String> {
        self.subkeys()
            .into_iter()
            .filter(|k| k != NON_PACKAGED)
            .filter(|k| {
                consent_in_use(
                    self.qword(k, "LastUsedTimeStart"),
                    self.qword(k, "LastUsedTimeStop"),
                )
            })
            .map(|k| consent_app_name(&k))
            .collect()
    }
}

impl Drop for RegKey {
    fn drop(&mut self) {
        // SAFETY: Tanıtıcı `open` ile açıldı ve yalnızca burada kapatılır.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn scan_capability(capability: &str) -> Vec<String> {
    let base = format!(r"{CONSENT_STORE}\{capability}");
    let mut apps = Vec::new();
    if let Some(k) = RegKey::open(&base) {
        apps.extend(k.apps_in_use());
    }
    if let Some(k) = RegKey::open(&format!(r"{base}\{NON_PACKAGED}")) {
        apps.extend(k.apps_in_use());
    }
    normalize_app_list(apps)
}

fn scan() -> PrivacyState {
    PrivacyState {
        mic_in_use: scan_capability(MICROPHONE),
        camera_in_use: scan_capability(WEBCAM),
    }
}

/// Kapanınca kendini kapatan olay nesnesi.
struct Event(HANDLE);

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: `CreateEventW` ile açıldı, yalnızca burada kapatılır.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn arm(key: &RegKey, event: &Event) -> bool {
    // SAFETY: Anahtar ve olay geçerli; bildirim tek seferliktir ve tetiklenince yeniden kurulur.
    let r = unsafe {
        RegNotifyChangeKeyValue(
            key.0,
            true,
            REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET,
            Some(event.0),
            true,
        )
    };
    r == ERROR_SUCCESS
}

fn watch(tx: broadcast::Sender<PrivacyState>, current: Arc<Mutex<PrivacyState>>) {
    let mut watched: Vec<(RegKey, Event)> = Vec::new();
    for cap in [MICROPHONE, WEBCAM] {
        let Some(key) = RegKey::open(&format!(r"{CONSENT_STORE}\{cap}")) else {
            continue;
        };
        // SAFETY: Otomatik sıfırlanan, isimsiz bir olay nesnesi.
        match unsafe { CreateEventW(None, false, false, PCWSTR::null()) } {
            Ok(h) => {
                let ev = Event(h);
                if arm(&key, &ev) {
                    watched.push((key, ev));
                }
            }
            Err(e) => tracing::warn!("gizlilik olayı oluşturulamadı: {e}"),
        }
    }
    let handles: Vec<HANDLE> = watched.iter().map(|(_, e)| e.0).collect();

    loop {
        if handles.is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(u64::from(SAFETY_POLL_MS)));
        } else {
            // SAFETY: Tüm tanıtıcılar `watched` içinde yaşayan olay nesneleridir.
            let r = unsafe { WaitForMultipleObjects(&handles, false, SAFETY_POLL_MS) };
            let fired = r.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
            if let Some((key, ev)) = watched.get(fired)
                && !arm(key, ev)
            {
                tracing::debug!("gizlilik bildirimi yeniden kurulamadı");
            }
        }
        let next = scan();
        let mut cur = current.lock();
        if *cur != next {
            cur.clone_from(&next);
            drop(cur);
            // Dinleyen yoksa gönderim başarısız olur; bu zararsızdır.
            let _ = tx.send(next);
        }
    }
}

impl PrivacyMonitor for RegistryPrivacy {
    fn subscribe(&self) -> broadcast::Receiver<PrivacyState> {
        self.tx.subscribe()
    }

    fn current(&self) -> PrivacyState {
        self.current.lock().clone()
    }
}
