//! COM yardımcıları.
//!
//! Cova süreç başında bir kez `CoIncrementMTAUsage` çağırır. Böylece tokio iş
//! parçacıkları dahil, COM'u açıkça başlatmamış her iş parçacığı örtük olarak MTA'ya
//! katılır ve Core Audio / WMI arayüzleri her yerden güvenle çağrılabilir.

use std::sync::OnceLock;

use windows::Win32::System::Com::CoIncrementMTAUsage;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::core::PWSTR;

use crate::error::PlatformError;

static MTA: OnceLock<Result<(), String>> = OnceLock::new();

/// Süreç genelinde MTA'yı açık tutar. Birden çok kez çağrılabilir.
pub fn ensure_mta() -> Result<(), PlatformError> {
    MTA.get_or_init(|| {
        // SAFETY: Parametresiz bir COM çağrısıdır. Dönen çerez, MTA'nın süreç boyunca
        // açık kalması için bilerek bırakılır (CoDecrementMTAUsage hiç çağrılmaz).
        unsafe { CoIncrementMTAUsage() }
            .map(|_cookie| ())
            .map_err(|e| e.to_string())
    })
    .clone()
    .map_err(PlatformError::Os)
}

/// `windows` hatasını platform hatasına çevirir.
pub fn os(e: windows::core::Error) -> PlatformError {
    PlatformError::Os(e.message())
}

/// COM'un ayırdığı geniş metni (`CoTaskMemAlloc`) okur ve serbest bırakır.
///
/// # Safety
/// `p`, COM'un ayırdığı ve sahipliği çağırana geçmiş, sıfır sonlu bir UTF-16 metin
/// olmalıdır (ör. `IMMDevice::GetId`, `PropVariantToStringAlloc`). Bu çağrıdan sonra
/// kullanılmamalıdır.
pub unsafe fn take_pwstr(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: Çağıran `p`'nin geçerli, sıfır sonlu bir metin olduğunu garanti eder.
    let s = unsafe { p.to_string() }.unwrap_or_default();
    // SAFETY: Bellek COM'a aittir ve bir kez serbest bırakılır.
    unsafe { CoTaskMemFree(Some(p.0 as *const core::ffi::c_void)) };
    s
}
