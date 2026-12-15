#![allow(non_snake_case)] // COM yöntem adları Windows SDK ile aynı olmalıdır.
//! Varsayılan ses çıkış cihazını değiştirme (Karar K13).
//!
//! Windows bunun için belgelenmiş bir API sunmaz. Ses ayarları penceresinin kullandığı
//! `IPolicyConfig` arayüzü (CLSID `CPolicyConfigClient`) Windows 7'den beri aynı
//! düzendedir ve EarTrumpet, SoundSwitch gibi yaygın araçlar da bunu kullanır. Belgesiz
//! olduğu için destek `Support::Partial` olarak bildirilir: nesne oluşturulamazsa
//! özellik `Unsupported` olur ve arayüz cihaz seçicisini salt okunur gösterir.

use windows::Win32::Media::Audio::{ERole, eCommunications, eConsole, eMultimedia};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, PCWSTR, interface};

use super::com::os;
use crate::error::PlatformError;

/// `CPolicyConfigClient`.
const CLSID_POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// `IPolicyConfig` (Windows 7+). Yalnızca `SetDefaultEndpoint` çağrılır; diğer
/// yöntemler vtable sırasını korumak için doğru parametre sayısıyla bildirilir.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn GetMixFormat(&self, device: PCWSTR, format: *mut *mut core::ffi::c_void) -> HRESULT;
    fn GetDeviceFormat(
        &self,
        device: PCWSTR,
        default: i32,
        format: *mut *mut core::ffi::c_void,
    ) -> HRESULT;
    fn ResetDeviceFormat(&self, device: PCWSTR) -> HRESULT;
    fn SetDeviceFormat(
        &self,
        device: PCWSTR,
        endpoint_format: *mut core::ffi::c_void,
        mix_format: *mut core::ffi::c_void,
    ) -> HRESULT;
    fn GetProcessingPeriod(
        &self,
        device: PCWSTR,
        default: i32,
        default_period: *mut i64,
        min_period: *mut i64,
    ) -> HRESULT;
    fn SetProcessingPeriod(&self, device: PCWSTR, period: *mut i64) -> HRESULT;
    fn GetShareMode(&self, device: PCWSTR, mode: *mut core::ffi::c_void) -> HRESULT;
    fn SetShareMode(&self, device: PCWSTR, mode: *mut core::ffi::c_void) -> HRESULT;
    fn GetPropertyValue(
        &self,
        device: PCWSTR,
        fx_store: i32,
        key: *const core::ffi::c_void,
        value: *mut core::ffi::c_void,
    ) -> HRESULT;
    fn SetPropertyValue(
        &self,
        device: PCWSTR,
        fx_store: i32,
        key: *const core::ffi::c_void,
        value: *mut core::ffi::c_void,
    ) -> HRESULT;
    fn SetDefaultEndpoint(&self, device: PCWSTR, role: ERole) -> HRESULT;
    fn SetEndpointVisibility(&self, device: PCWSTR, visible: i32) -> HRESULT;
}

fn create() -> windows::core::Result<IPolicyConfig> {
    // SAFETY: Standart COM nesne oluşturma; MTA `ensure_mta` ile açıktır.
    unsafe { CoCreateInstance(&CLSID_POLICY_CONFIG_CLIENT, None, CLSCTX_ALL) }
}

/// Bu sistemde `IPolicyConfig` kullanılabiliyor mu (açılışta bir kez sınanır).
pub fn available() -> bool {
    match create() {
        Ok(_) => true,
        Err(e) => {
            tracing::info!("IPolicyConfig kullanılamıyor, çıkış seçimi salt okunur: {e}");
            false
        }
    }
}

/// `device_id` (`IMMDevice::GetId` biçimi) cihazını üç rolün hepsinde varsayılan yapar.
pub fn set_default_endpoint(device_id: &str) -> Result<(), PlatformError> {
    let config = create().map_err(|_| {
        PlatformError::Unsupported("varsayılan cihaz değiştirme bu Windows sürümünde yok")
    })?;
    let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
    for role in [eConsole, eMultimedia, eCommunications] {
        // SAFETY: `wide` sıfır sonludur ve çağrı süresince yaşar; arayüz geçerlidir.
        unsafe { config.SetDefaultEndpoint(PCWSTR(wide.as_ptr()), role) }
            .ok()
            .map_err(os)?;
    }
    Ok(())
}
