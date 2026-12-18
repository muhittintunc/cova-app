//! Uygulamalar sekmesi: açık uygulama pencereleri arasında adadan geçiş.
//!
//! İki komut da `async`tır: pencere sayımı ve ön plana getirme ana iş
//! parçacığını bekletmesin (donma düzeltmesiyle aynı ilke).

use serde::Serialize;
use tauri::State;

use crate::error::{CmdResult, CommandError};
use crate::state::AppState;

/// Arayüze giden pencere bilgisi. `id` pencere tanıtıcısıdır (HWND değeri);
/// Windows'ta 32 bit sınırında kaldığından JavaScript sayısına güvenle sığar.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppWindowView {
    pub id: i64,
    pub title: String,
    pub exe: String,
}

/// Geçiş yapılabilir pencereler, en son kullanılan önce.
#[tauri::command]
pub async fn apps_list(state: State<'_, AppState>) -> CmdResult<Vec<AppWindowView>> {
    Ok(state
        .services
        .window
        .app_windows()
        .into_iter()
        .map(|w| AppWindowView {
            id: w.window.0 as i64,
            title: w.title,
            exe: w.exe,
        })
        .collect())
}

/// Seçilen pencereyi öne getirir (simge durumundaysa geri yükler). Yalnızca o an
/// listede olan bir pencere kabul edilir; rastgele tanıtıcılar reddedilir.
#[tauri::command]
pub async fn apps_activate(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    let shell = &state.services.window;
    let target = shell
        .app_windows()
        .into_iter()
        .find(|w| w.window.0 as i64 == id)
        .ok_or_else(|| CommandError::Invalid("pencere artık açık değil".into()))?;
    shell.activate(target.window)?;
    Ok(())
}
