//! Sistem tepsisi menüsü (ARCHITECTURE.md §10). Her öğe gerçek bir işlem yapar.

use cova_core::license::theme_allowed;
use cova_core::model::{HudMode, MockScenario};
use cova_core::settings::{Language, Settings, ThemeId};
use cova_platform::MuteScope;
use serde_json::json;
use tauri::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::i18n::t;
use crate::state::AppState;

const TRAY_ID: &str = "main";

pub fn scenario_key(s: MockScenario) -> &'static str {
    match s {
        MockScenario::Calm => "calm",
        MockScenario::Busy => "busy",
        MockScenario::Meeting => "meeting",
        MockScenario::LimitWarning => "limit_warning",
        MockScenario::ScreenshotDemo => "screenshot_demo",
    }
}

fn build_menu(
    app: &AppHandle,
    s: &Settings,
    visible: bool,
    mic_muted: Option<bool>,
) -> tauri::Result<Menu<Wry>> {
    let lang = s.general.language;
    let tr = |k: &str| t(lang, k);

    let toggle = MenuItem::with_id(
        app,
        "toggle",
        tr(if visible { "tray.hide" } else { "tray.show" }),
        true,
        None::<&str>,
    )?;

    // Pro temalar Free sürümde pasif ve "(Pro)" ekiyle görünür.
    let ent = app
        .try_state::<AppState>()
        .map(|st| st.license.lock().clone())
        .unwrap_or_else(cova_core::license::Entitlements::free);
    let theme = Submenu::with_id(app, "theme", tr("tray.theme"), true)?;
    for id in ThemeId::ALL {
        let allowed = theme_allowed(id, &ent);
        let mut label = tr(&format!("theme.{}", id.key()));
        if !allowed {
            label.push_str(" (Pro)");
        }
        let item = CheckMenuItem::with_id(
            app,
            format!("theme:{}", id.key()),
            label,
            allowed,
            s.appearance.theme == id,
            None::<&str>,
        )?;
        theme.append(&item)?;
    }

    let language = Submenu::with_id(app, "language", tr("tray.language"), true)?;
    for (l, key) in [(Language::Tr, "tr"), (Language::En, "en")] {
        let item = CheckMenuItem::with_id(
            app,
            format!("lang:{key}"),
            tr(&format!("language.{key}")),
            true,
            lang == l,
            None::<&str>,
        )?;
        language.append(&item)?;
    }

    let scenario = Submenu::with_id(app, "scenario", tr("tray.scenario"), true)?;
    for sc in MockScenario::ALL {
        let key = scenario_key(sc);
        let item = CheckMenuItem::with_id(
            app,
            format!("scenario:{key}"),
            tr(&format!("scenario.{key}")),
            true,
            s.developer.mock_scenario == sc,
            None::<&str>,
        )?;
        scenario.append(&item)?;
    }

    let hud = Submenu::with_id(app, "hud", tr("tray.hud"), true)?;
    for mode in HudMode::ALL {
        let item = CheckMenuItem::with_id(
            app,
            format!("hud:{}", mode.key()),
            tr(&format!("hudMode.{}", mode.key())),
            true,
            s.system.hud_mode == mode,
            None::<&str>,
        )?;
        hud.append(&item)?;
    }

    // Mikrofon yoksa veya durumu okunamıyorsa öğe pasif görünür.
    let mic = CheckMenuItem::with_id(
        app,
        "mic_mute",
        tr("tray.micMute"),
        mic_muted.is_some(),
        mic_muted.unwrap_or(false),
        None::<&str>,
    )?;

    let reduced = CheckMenuItem::with_id(
        app,
        "reduced_motion",
        tr("tray.reducedMotion"),
        true,
        s.general.reduced_motion,
        None::<&str>,
    )?;
    let focus = MenuItem::with_id(app, "focus", tr("tray.focus"), true, None::<&str>)?;
    let ai_stats = MenuItem::with_id(app, "ai_stats", tr("tray.aiStats"), true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", tr("tray.settings"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", tr("tray.quit"), true, None::<&str>)?;

    Menu::with_items(
        app,
        &[
            &toggle,
            &mic,
            &PredefinedMenuItem::separator(app)?,
            &theme,
            &language,
            &hud,
            &scenario,
            &reduced,
            &PredefinedMenuItem::separator(app)?,
            &focus,
            &ai_stats,
            &settings,
            &quit,
        ],
    )
}

pub fn create(app: &AppHandle, s: &Settings, visible: bool) -> tauri::Result<()> {
    let menu = build_menu(app, s, visible, mic_muted(app))?;
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip(t(s.general.language, "tray.tooltip"))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::toggle_island(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn mic_muted(app: &AppHandle) -> Option<bool> {
    app.try_state::<AppState>()
        .and_then(|s| s.runtime.snapshot().mic.map(|m| m.muted))
}

fn toggle_mic(app: &AppHandle) {
    let Some(muted) = mic_muted(app) else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Some(state) = app.try_state::<AppState>() else {
            return;
        };
        if let Err(e) = state
            .services
            .mic
            .set_muted(!muted, MuteScope::DefaultDevice)
            .await
        {
            tracing::warn!("mikrofon susturulamadı: {e}");
        }
        // Başarısız olsa da onay işareti gerçek durumu göstersin.
        refresh(&app);
    });
}

/// Ayar veya görünürlük değiştiğinde menüyü yeniden kurar (onay işaretleri ve dil).
pub fn refresh(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let s = state.settings();
    let result = build_menu(app, &s, state.is_visible(), mic_muted(app)).and_then(|menu| {
        tray.set_menu(Some(menu))?;
        tray.set_tooltip(Some(t(s.general.language, "tray.tooltip")))
    });
    if let Err(e) = result {
        tracing::warn!("tepsi menüsü güncellenemedi: {e}");
    }
}

fn on_menu(app: &AppHandle, event: MenuEvent) {
    let id = event.id().as_ref();
    let patch = if let Some(key) = id.strip_prefix("theme:") {
        Some(json!({ "appearance": { "theme": key } }))
    } else if let Some(key) = id.strip_prefix("lang:") {
        Some(json!({ "general": { "language": key } }))
    } else if let Some(key) = id.strip_prefix("hud:") {
        Some(json!({ "system": { "hudMode": key } }))
    } else if let Some(key) = id.strip_prefix("scenario:") {
        Some(json!({ "developer": { "mockScenario": key } }))
    } else if id == "reduced_motion" {
        app.try_state::<AppState>().map(
            |s| json!({ "general": { "reducedMotion": !s.settings().general.reduced_motion } }),
        )
    } else {
        None
    };
    match (id, patch) {
        (_, Some(patch)) => {
            if let Err(e) = crate::update_settings(app, &patch) {
                tracing::warn!("tepsiden ayar değiştirilemedi: {e}");
                // Onay işaretlerinin gerçek durumu göstermesi için menü yeniden kurulur.
                refresh(app);
            }
        }
        ("toggle", None) => crate::toggle_island(app),
        ("mic_mute", None) => toggle_mic(app),
        ("settings", None) => {
            if let Err(e) = crate::settings_window::open(app, None) {
                tracing::warn!("ayarlar penceresi açılamadı: {e}");
            }
        }
        ("focus", None) => {
            if let Err(e) = crate::focus_window::open(app) {
                tracing::warn!("odak penceresi açılamadı: {e}");
            }
        }
        ("ai_stats", None) => {
            if let Err(e) = crate::ai_stats_window::open(app) {
                tracing::warn!("AI paneli açılamadı: {e}");
            }
        }
        ("quit", None) => app.exit(0),
        _ => {}
    }
}
