use cova_core::model::{AppInfo, MockScenario};
use cova_core::settings::Settings;
use cova_platform::{PlatformMode, Support};
use serde_json::json;
use tauri::{AppHandle, State};

use crate::error::CmdResult;
use crate::state::AppState;
use crate::tray::scenario_key;

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        demo_data: state.services.mode == PlatformMode::Mock,
        native_telemetry: state.services.native_telemetry,
        output_switching: state.services.audio.set_default_support() != Support::Unsupported,
        dev_unlock_available: cfg!(not(feature = "hide-dev-unlock")),
        os: format!(
            "{} ({})",
            std::env::consts::OS,
            match state.services.mode {
                PlatformMode::Native => "native",
                PlatformMode::Mock => "mock",
            }
        ),
    }
}

/// Demo senaryosunu değiştirir ve ayara kaydeder.
#[tauri::command]
pub fn dev_set_mock_scenario(app: AppHandle, scenario: MockScenario) -> CmdResult<Settings> {
    crate::update_settings(
        &app,
        &json!({ "developer": { "mockScenario": scenario_key(scenario) } }),
    )
}
