//! Windows Credential Manager (`SecretStore`). Admin API anahtarı ve köprü
//! belirtecinin SHA-256 özeti burada, kullanıcı hesabına bağlı olarak durur;
//! ayar dosyasına hiçbir sır yazılmaz (ARCHITECTURE.md §8.A, §9.3).
//!
//! `keyring` crate'i yerine aynı API doğrudan çağrılır: tek bir Windows
//! uygulaması için ek bağımlılık gerekmez (sapma §22'de kayıtlı).

use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::{
    CRED_FLAGS, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
    CredReadW, CredWriteW,
};
use windows::core::{HSTRING, PWSTR};

use crate::error::PlatformError;
use crate::traits::SecretStore;

/// Kimlik bilgisi adlarının ön eki ("Cova/cova.anthropic.admin").
const PREFIX: &str = "Cova/";
/// Credential Manager'ın genel kimlik bilgisi sınırı (5 × 512 bayt).
const MAX_BLOB: usize = 2_560;

#[derive(Debug, Default)]
pub struct CredentialStore;

fn target(key: &str) -> HSTRING {
    HSTRING::from(format!("{PREFIX}{key}"))
}

fn not_found(e: &windows::core::Error) -> bool {
    e.code() == ERROR_NOT_FOUND.to_hresult()
}

fn os(e: windows::core::Error) -> PlatformError {
    // Hata metni Windows'tan gelir; sır içermez.
    PlatformError::Os(format!("Credential Manager: {}", e.message()))
}

impl SecretStore for CredentialStore {
    fn get(&self, key: &str) -> Result<Option<String>, PlatformError> {
        let name = target(key);
        let mut cred: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `cred` geçerli bir çıktı göstericisidir; başarıda Windows'un
        // ayırdığı yapı `CredFree` ile serbest bırakılır.
        match unsafe { CredReadW(&name, CRED_TYPE_GENERIC, None, &mut cred) } {
            Ok(()) => {}
            Err(e) if not_found(&e) => return Ok(None),
            Err(e) => return Err(os(e)),
        }
        if cred.is_null() {
            return Ok(None);
        }
        // SAFETY: `cred` CredReadW'nin döndürdüğü geçerli yapıdır; blob işaretçisi
        // ve boyutu aynı yapıdan gelir ve CredFree'ye kadar geçerlidir.
        let value = unsafe {
            let c = &*cred;
            let bytes = if c.CredentialBlob.is_null() {
                &[][..]
            } else {
                std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize)
            };
            let v = String::from_utf8(bytes.to_vec());
            CredFree(cred.cast());
            v
        };
        value
            .map(Some)
            .map_err(|_| PlatformError::Os("Credential Manager: değer UTF-8 değil".into()))
    }

    fn set(&self, key: &str, value: &str) -> Result<(), PlatformError> {
        if value.len() > MAX_BLOB {
            return Err(PlatformError::Os(
                "Credential Manager: değer çok uzun".into(),
            ));
        }
        let mut name: Vec<u16> = format!("{PREFIX}{key}")
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut user: Vec<u16> = "Cova".encode_utf16().chain(std::iter::once(0)).collect();
        let mut blob = value.as_bytes().to_vec();
        let cred = CREDENTIALW {
            Flags: CRED_FLAGS(0),
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_mut_ptr()),
            CredentialBlobSize: u32::try_from(blob.len()).unwrap_or(0),
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            UserName: PWSTR(user.as_mut_ptr()),
            ..CREDENTIALW::default()
        };
        // SAFETY: tüm işaretçiler bu fonksiyonun yerel arabelleklerine bakar ve
        // çağrı boyunca geçerlidir; Windows değerleri kopyalar.
        let r = unsafe { CredWriteW(&cred, 0) };
        // Bellekteki kopya hemen silinir.
        blob.iter_mut().for_each(|b| *b = 0);
        r.map_err(os)
    }

    fn delete(&self, key: &str) -> Result<(), PlatformError> {
        let name = target(key);
        // SAFETY: `name` çağrı boyunca geçerli, NUL ile biten bir dizgedir.
        match unsafe { CredDeleteW(&name, CRED_TYPE_GENERIC, None) } {
            Ok(()) => Ok(()),
            Err(e) if not_found(&e) => Ok(()),
            Err(e) => Err(os(e)),
        }
    }
}
