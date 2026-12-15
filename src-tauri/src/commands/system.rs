use cova_core::model::HudKind;
use cova_platform::{MuteScope, PlatformError};
use tauri::State;

use crate::error::CmdResult;
use crate::state::AppState;

fn finite(x: f32, what: &str) -> Result<f32, PlatformError> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err(PlatformError::InvalidArgument(format!("{what} sayı değil")))
    }
}

#[tauri::command]
pub async fn audio_set_volume(state: State<'_, AppState>, level: f32) -> CmdResult<()> {
    let level = finite(level, "ses seviyesi")?.clamp(0.0, 1.0);
    state.runtime.mark_local(HudKind::Volume);
    state.services.audio.set_master_volume(level).await?;
    Ok(())
}

#[tauri::command]
pub async fn audio_set_muted(state: State<'_, AppState>, muted: bool) -> CmdResult<()> {
    state.services.audio.set_master_muted(muted).await?;
    Ok(())
}

#[tauri::command]
pub async fn audio_set_output(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.services.audio.set_default_output(&id).await?;
    Ok(())
}

#[tauri::command]
pub async fn mic_set_muted(state: State<'_, AppState>, muted: bool) -> CmdResult<()> {
    state
        .services
        .mic
        .set_muted(muted, MuteScope::DefaultDevice)
        .await?;
    Ok(())
}

/// Fare tekerleği veya kısayol: ses seviyesini `delta` kadar değiştirir (−1…1).
#[tauri::command]
pub async fn audio_adjust_volume(state: State<'_, AppState>, delta: f32) -> CmdResult<()> {
    let delta = finite(delta, "değişim")?.clamp(-1.0, 1.0);
    let current = state.services.audio.master_volume().await?;
    state.runtime.mark_local(HudKind::Volume);
    state
        .services
        .audio
        .set_master_volume((current.level + delta).clamp(0.0, 1.0))
        .await?;
    Ok(())
}

/// Adanın bulunduğu monitörün parlaklık kimliği.
fn brightness_target(state: &AppState) -> Result<String, PlatformError> {
    state
        .runtime
        .snapshot()
        .brightness
        .map(|b| b.monitor)
        .ok_or(PlatformError::Unsupported(
            "bu monitörde parlaklık ayarı yok",
        ))
}

#[tauri::command]
pub async fn brightness_set(state: State<'_, AppState>, level: f32) -> CmdResult<()> {
    let level = finite(level, "parlaklık")?.clamp(0.0, 1.0);
    let target = brightness_target(&state)?;
    state.runtime.mark_local(HudKind::Brightness);
    state
        .services
        .display
        .set_brightness(&target, level)
        .await?;
    Ok(())
}

/// Parlaklığı `delta` kadar değiştirir (−1…1).
#[tauri::command]
pub async fn brightness_adjust(state: State<'_, AppState>, delta: f32) -> CmdResult<()> {
    let delta = finite(delta, "değişim")?.clamp(-1.0, 1.0);
    let target = brightness_target(&state)?;
    let current = state
        .services
        .display
        .brightness(&target)
        .await?
        .ok_or(PlatformError::Unsupported("parlaklık okunamadı"))?;
    state.runtime.mark_local(HudKind::Brightness);
    state
        .services
        .display
        .set_brightness(&target, (current + delta).clamp(0.0, 1.0))
        .await?;
    Ok(())
}
