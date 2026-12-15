//! Rafa bırakma hedefi (Karar K14).
//!
//! wry'nin WebView2 bırakma hedefi yalnızca `CF_HDROP` kabul eder; tarayıcıdan
//! sürüklenen metin ve bağlantılar reddedilir. Bu yüzden ada penceresinde
//! `dragDropEnabled: false` kullanılır ve hem üst pencereye hem WebView2'nin alt
//! pencerelerine bu modüldeki `IDropTarget` kaydedilir.
//!
//! Okuma sırası: `CF_HDROP` (dosyalar) → `PNG` (görsel) → `UniformResourceLocatorW`
//! (bağlantı) → `CF_UNICODETEXT` (metin; tek satırlık http(s) ise bağlantı sayılır).

use std::sync::OnceLock;

use parking_lot::Mutex;
use tokio::sync::broadcast;
use windows::Win32::Foundation::{HWND, LPARAM, POINTL};
use windows::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, TYMED_HGLOBAL,
};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{
    CF_HDROP, CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget,
    IDropTarget_Impl, OleInitialize, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::EnumChildWindows;
use windows::core::{BOOL, implement, w};

use cova_core::shelf::{DroppedContent, DroppedPath, MAX_SHELF_IMAGE_BYTES, MAX_SHELF_TEXT_BYTES};

use crate::error::PlatformError;
use crate::native_logic::from_wide;
use crate::traits::{ShelfDropEvent, ShelfDropTarget};
use crate::types::RawWindow;

const CHANNEL: usize = 16;
const MAX_DROP_PATHS: u32 = 64;

struct Formats {
    png: u16,
    url: u16,
}

fn formats() -> &'static Formats {
    static F: OnceLock<Formats> = OnceLock::new();
    F.get_or_init(|| {
        // SAFETY: Sabit adlarla biçim kaydı.
        let (png, url) = unsafe {
            (
                RegisterClipboardFormatW(w!("PNG")),
                RegisterClipboardFormatW(w!("UniformResourceLocatorW")),
            )
        };
        Formats {
            png: png as u16,
            url: url as u16,
        }
    })
}

fn format_etc(cf: u16) -> FORMATETC {
    FORMATETC {
        cfFormat: cf,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

fn has(data: &IDataObject, cf: u16) -> bool {
    cf != 0 && unsafe { data.QueryGetData(&format_etc(cf)) }.is_ok()
}

/// HGLOBAL içeriğini `max` bayta kadar kopyalar. Fazlası için `None`.
fn read_global(data: &IDataObject, cf: u16, max: usize) -> Option<Vec<u8>> {
    // SAFETY: Ortam bu fonksiyonda serbest bırakılır; kilitli bellek boyutu kadar okunur.
    unsafe {
        let mut medium: STGMEDIUM = data.GetData(&format_etc(cf)).ok()?;
        let global = medium.u.hGlobal;
        let size = GlobalSize(global);
        let out = if size == 0 || size > max {
            None
        } else {
            let ptr = GlobalLock(global) as *const u8;
            if ptr.is_null() {
                None
            } else {
                let v = std::slice::from_raw_parts(ptr, size).to_vec();
                let _ = GlobalUnlock(global);
                Some(v)
            }
        };
        ReleaseStgMedium(&mut medium);
        out
    }
}

fn wide_bytes_to_string(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    from_wide(&units)
}

fn read_paths(data: &IDataObject) -> Option<Vec<DroppedPath>> {
    // SAFETY: HDROP ortamı okunduktan sonra serbest bırakılır.
    unsafe {
        let mut medium: STGMEDIUM = data.GetData(&format_etc(CF_HDROP.0)).ok()?;
        let hdrop = HDROP(medium.u.hGlobal.0);
        let count = DragQueryFileW(hdrop, u32::MAX, None).min(MAX_DROP_PATHS);
        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            let len = DragQueryFileW(hdrop, i, None) as usize;
            let mut buf = vec![0u16; len + 1];
            DragQueryFileW(hdrop, i, Some(&mut buf));
            let path = from_wide(&buf[..len]);
            let meta = std::fs::metadata(&path).ok();
            out.push(DroppedPath {
                is_dir: meta.as_ref().is_some_and(std::fs::Metadata::is_dir),
                size_bytes: meta.filter(|m| m.is_file()).map(|m| m.len()),
                path,
            });
        }
        ReleaseStgMedium(&mut medium);
        (!out.is_empty()).then_some(out)
    }
}

fn supported(data: &IDataObject) -> bool {
    let f = formats();
    has(data, CF_HDROP.0) || has(data, f.png) || has(data, f.url) || has(data, CF_UNICODETEXT.0)
}

fn read_content(data: &IDataObject) -> Option<DroppedContent> {
    let f = formats();
    if let Some(paths) = read_paths(data) {
        return Some(DroppedContent::Paths(paths));
    }
    if let Some(png) = read_global(data, f.png, MAX_SHELF_IMAGE_BYTES) {
        return Some(DroppedContent::Image { png });
    }
    if let Some(bytes) = read_global(data, f.url, 8 * 1024) {
        let url = wide_bytes_to_string(&bytes);
        if !url.trim().is_empty() {
            return Some(DroppedContent::Url(url));
        }
    }
    // UTF-16 metin; sınırın iki katı + NUL'a kadar okunur, fazlası çekirdekte reddedilir.
    read_global(data, CF_UNICODETEXT.0, MAX_SHELF_TEXT_BYTES * 2 + 2)
        .map(|b| DroppedContent::Text(wide_bytes_to_string(&b)))
}

#[implement(IDropTarget)]
struct ShelfTarget {
    tx: broadcast::Sender<ShelfDropEvent>,
    accepted: Mutex<bool>,
}

impl IDropTarget_Impl for ShelfTarget_Impl {
    fn DragEnter(
        &self,
        pdataobj: windows_core::Ref<'_, IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let ok = pdataobj.as_ref().is_some_and(supported);
        *self.accepted.lock() = ok;
        // SAFETY: OLE geçerli bir çıktı işaretçisi verir.
        unsafe { *pdweffect = if ok { DROPEFFECT_COPY } else { DROPEFFECT_NONE } };
        if ok {
            let _ = self.tx.send(ShelfDropEvent::Enter);
        }
        Ok(())
    }

    fn DragOver(
        &self,
        _keys: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let ok = *self.accepted.lock();
        // SAFETY: OLE geçerli bir çıktı işaretçisi verir.
        unsafe { *pdweffect = if ok { DROPEFFECT_COPY } else { DROPEFFECT_NONE } };
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        if std::mem::take(&mut *self.accepted.lock()) {
            let _ = self.tx.send(ShelfDropEvent::Leave);
        }
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: windows_core::Ref<'_, IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let was = std::mem::take(&mut *self.accepted.lock());
        let content = if was {
            pdataobj.as_ref().and_then(read_content)
        } else {
            None
        };
        // SAFETY: OLE geçerli bir çıktı işaretçisi verir.
        unsafe {
            *pdweffect = if content.is_some() {
                DROPEFFECT_COPY
            } else {
                DROPEFFECT_NONE
            };
        }
        match content {
            Some(c) => {
                let _ = self.tx.send(ShelfDropEvent::Drop(c));
            }
            None if was => {
                let _ = self.tx.send(ShelfDropEvent::Leave);
            }
            None => {}
        }
        Ok(())
    }
}

/// Ada penceresinin OLE bırakma hedefi.
#[derive(Debug)]
pub struct OleShelfDrop {
    tx: broadcast::Sender<ShelfDropEvent>,
    /// Kayıtlı pencereler; aynı pencereye ikinci kez kaydolmamak için.
    registered: Mutex<Vec<isize>>,
}

impl OleShelfDrop {
    pub fn new() -> Self {
        Self {
            tx: broadcast::channel(CHANNEL).0,
            registered: Mutex::new(Vec::new()),
        }
    }
}

impl Default for OleShelfDrop {
    fn default() -> Self {
        Self::new()
    }
}

unsafe extern "system" fn collect_child(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam`, `attach` içindeki yerel `Vec`'e işaret eder ve sayım süresince yaşar.
    let list = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
    list.push(hwnd);
    true.into()
}

impl ShelfDropTarget for OleShelfDrop {
    fn subscribe(&self) -> broadcast::Receiver<ShelfDropEvent> {
        self.tx.subscribe()
    }

    fn attach(&self, window: RawWindow) -> Result<(), PlatformError> {
        let top = HWND(window.0 as *mut core::ffi::c_void);
        if top.0.is_null() {
            return Err(PlatformError::InvalidArgument(
                "boş pencere tanıtıcısı".into(),
            ));
        }
        let mut targets = vec![top];
        // SAFETY: Geri çağırma yalnızca yerel vektöre ekleme yapar. OLE bu iş parçacığında
        // (Tauri'nin UI iş parçacığı) zaten başlatılmış olabilir; S_FALSE zararsızdır.
        unsafe {
            let _ = OleInitialize(None);
            let _ = EnumChildWindows(
                Some(top),
                Some(collect_child),
                LPARAM(std::ptr::from_mut(&mut targets) as isize),
            );
        }
        let target: IDropTarget = ShelfTarget {
            tx: self.tx.clone(),
            accepted: Mutex::new(false),
        }
        .into();
        let mut registered = self.registered.lock();
        let mut count = 0usize;
        for hwnd in targets {
            let key = hwnd.0 as isize;
            if registered.contains(&key) {
                continue;
            }
            // SAFETY: Pencere tanıtıcıları canlı pencerelere aittir; önce varsa WebView2'nin
            // kendi hedefi kaldırılır, sonra bizimki kaydedilir.
            unsafe {
                let _ = RevokeDragDrop(hwnd);
                if RegisterDragDrop(hwnd, &target).is_ok() {
                    registered.push(key);
                    count += 1;
                }
            }
        }
        tracing::info!("raf bırakma hedefi {count} pencereye kaydedildi");
        if registered.is_empty() {
            return Err(PlatformError::Os("RegisterDragDrop başarısız".into()));
        }
        Ok(())
    }
}
