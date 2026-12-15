use cova_core::model::MediaCommand;
use tauri::State;

use crate::error::CmdResult;
use crate::state::AppState;

#[tauri::command]
pub async fn media_control(state: State<'_, AppState>, cmd: MediaCommand) -> CmdResult<()> {
    state.services.media.control(cmd).await?;
    Ok(())
}
