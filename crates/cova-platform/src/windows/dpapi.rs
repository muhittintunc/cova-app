//! Kullanıcıya bağlı şifreleme: Windows DPAPI (Karar K9).
//!
//! Sabitli pano öğeleri `CryptProtectData` ile, oturum açan Windows kullanıcısına
//! bağlı olarak şifrelenir. Uygulamaya özgü ek entropi, başka bir programın aynı
//! kullanıcı adına bu dosyayı sıradan bir DPAPI çağrısıyla açmasını zorlaştırır
//! (tam koruma değildir; aynı kullanıcı oturumundaki kötü amaçlı yazılıma karşı
//! DPAPI'nin kendisi de koruma vermez).

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::core::w;

use crate::error::PlatformError;
use crate::traits::ProtectedData;

const ENTROPY: &[u8] = b"app.cova.desktop/clipboard-pins/v1";

fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr().cast_mut(),
    }
}

/// Çıktı tamponunu kopyalar ve `LocalFree` ile serbest bırakır.
unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    if out.pbData.is_null() {
        return Vec::new();
    }
    // SAFETY: DPAPI `cbData` uzunluğunda geçerli bir tampon döndürdü.
    unsafe {
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
        v
    }
}

#[derive(Debug, Default)]
pub struct Dpapi;

impl ProtectedData for Dpapi {
    fn protect(&self, plain: &[u8]) -> Result<Vec<u8>, PlatformError> {
        let input = blob(plain);
        let entropy = blob(ENTROPY);
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: Girdi blobları bu çağrı boyunca yaşayan dilimlere işaret eder; DPAPI
        // yalnızca okur. Çıktı `take` ile serbest bırakılır.
        unsafe {
            CryptProtectData(
                &input,
                w!("Cova"),
                Some(&entropy),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
            .map_err(|e| PlatformError::Os(format!("DPAPI şifreleme: {e}")))?;
            Ok(take(out))
        }
    }

    fn unprotect(&self, cipher: &[u8]) -> Result<Vec<u8>, PlatformError> {
        let input = blob(cipher);
        let entropy = blob(ENTROPY);
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: `protect` ile aynı.
        unsafe {
            CryptUnprotectData(
                &input,
                None,
                Some(&entropy),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
            .map_err(|e| PlatformError::Os(format!("DPAPI çözme: {e}")))?;
            Ok(take(out))
        }
    }
}
