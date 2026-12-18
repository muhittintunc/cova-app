//! Cova masaüstü kabuğu (Tauri v2). İş mantığı `cova-core`, işletim sistemi erişimi
//! `cova-platform` içindedir; bu crate yalnızca bunları pencereye, tepsiye ve
//! arayüze bağlar (ARCHITECTURE.md §4).

mod ai_stats_window;
mod autostart;
mod bridge;
mod commands;
mod diagnostics;
mod error;
mod focus_window;
mod i18n;
mod license;
mod links;
mod productivity;
mod settings_io;
mod settings_window;
mod shortcuts;
mod sink;
mod state;
mod tray;
mod updater;
mod window;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cova_core::island::PointerTracker;
use cova_core::settings::{Settings, SettingsStore, apply_patch};
use cova_platform::runtime::{self, RuntimeConfig};
use cova_platform::{PlatformMode, PlatformServices, RawWindow};
use parking_lot::Mutex;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, RunEvent};

use crate::error::CmdResult;
use crate::settings_io::SettingsSaver;
use crate::state::AppState;

/// Ayar değişikliğinin tek giriş noktası (arayüz, tepsi, geliştirici komutları).
pub(crate) fn update_settings(app: &AppHandle, patch: &Value) -> CmdResult<Settings> {
    apply_settings(app, patch, true).map(|(s, _)| s)
}

/// `strict` açıkken kilitli bir özelliği açmaya çalışan yama reddedilir (§12.4).
/// Kapalıyken (ayar yedeği içe aktarma) kilitli değerler Free karşılığına çekilir
/// ve hangi özelliklerin etkilendiği döner.
pub(crate) fn apply_settings(
    app: &AppHandle,
    patch: &Value,
    strict: bool,
) -> CmdResult<(Settings, Vec<cova_core::license::Feature>)> {
    let state = app.state::<AppState>();
    let ent = state.license.lock().clone();
    let (old, new, locked) = {
        let mut guard = state.settings.lock();
        let mut next = apply_patch(&guard, patch)?;
        let locked = cova_core::license::enforce(&mut next, &ent);
        if strict && let Some(f) = locked.first() {
            return Err(error::CommandError::Locked(*f));
        }
        let old = std::mem::replace(&mut *guard, next.clone());
        (old, next, locked)
    };
    if old == new {
        return Ok((new, locked));
    }
    state.saver.schedule(new.clone());
    state.runtime.configure(RuntimeConfig::from_settings(&new));
    state.pointer.lock().set_dwell_ms(new.shelf.dwell_ms);
    if old.bridge.enabled != new.bridge.enabled {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { bridge::apply(&app).await });
    }

    if old.developer.mock_scenario != new.developer.mock_scenario {
        state
            .services
            .dev()
            .set_scenario(new.developer.mock_scenario);
        state.runtime.scenario_changed(new.developer.mock_scenario);
    }
    if (old.general.monitor != new.general.monitor
        || old.general.top_margin_px != new.general.top_margin_px
        || old.general.width_scale != new.general.width_scale
        || old.general.dock_edge != new.general.dock_edge
        || old.general.horizontal_offset != new.general.horizontal_offset)
        && let Err(e) = window::place(app, &new)
    {
        tracing::warn!("ada yeniden konumlanamadı: {e}");
    }
    productivity::settings_changed(app, &old, &new);
    if old.general.autostart != new.general.autostart {
        autostart::apply(app, new.general.autostart);
    }
    if let Err(e) = app.emit("settings://changed", &new) {
        tracing::warn!("ayar olayı gönderilemedi: {e}");
    }
    tray::refresh(app);
    Ok((new, locked))
}

pub(crate) fn set_island_visible(app: &AppHandle, visible: bool) {
    let Some(win) = window::island(app) else {
        return;
    };
    let result = if visible {
        let s = app.state::<AppState>().settings();
        window::place(app, &s).and_then(|()| win.show())
    } else {
        win.hide()
    };
    match result {
        Ok(()) => {
            app.state::<AppState>()
                .island_visible
                .store(visible, Ordering::Relaxed);
            tray::refresh(app);
        }
        Err(e) => tracing::warn!("ada görünürlüğü değiştirilemedi: {e}"),
    }
}

/// Bir pencereyi (Ayarlar, Odak Stüdyosu, AI paneli) ana iş parçacığının dışından açar.
///
/// Windows'ta `WebviewWindowBuilder::build`, senkron bir komuttan ya da olay
/// işleyicisinden (tepsi menüsü, global kısayol) çağrılırsa WebView2 oluşturulurken
/// iç içe bir mesaj döngüsü pompalanır; o sırada başka bir pencerenin yok edilme
/// mesajı işlenirse kilit aynı iş parçacığında ikinci kez istenir ve uygulama
/// tamamen donar (wry#583; sahada görülen "yanıt vermiyor" hatası). Async görevden
/// çağrılınca oluşturma ana iş parçacığına güvenle iletilir.
pub(crate) fn open_window_async<F>(app: &AppHandle, what: &'static str, open: F)
where
    F: FnOnce(&AppHandle) -> CmdResult<()> + Send + 'static,
{
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = open(&app) {
            tracing::warn!("{what} açılamadı: {e}");
        }
    });
}

pub(crate) fn toggle_island(app: &AppHandle) {
    let visible = app.state::<AppState>().is_visible();
    set_island_visible(app, !visible);
}

fn init_tracing() {
    use tracing_subscriber::prelude::*;

    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    // Adım 1/3: günlükler maskelenerek günlük dönen dosyalara da yazılır.
    let dir = diagnostics::log_dir();
    let removed = diagnostics::prune(&dir, cova_core::diag::utc_day(diagnostics::now_secs()));
    let file = diagnostics::RollingLog::open(dir).ok();
    let file_layer = file.as_ref().map(|log| {
        tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_writer(diagnostics::LogSink(std::sync::Arc::clone(log)))
    });
    // Testlerde veya ikinci çağrıda zaten kurulu olabilir; sorun değildir.
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer())
        .with(file_layer)
        .try_init();
    if file.is_none() {
        tracing::warn!("günlük klasörü açılamadı; günlükler yalnızca konsola yazılıyor");
    }
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        old_logs_removed = removed,
        "Cova başlıyor"
    );
    // Beklenmeyen çökmeler de günlüğe düşsün; mesaj yazıcıda maskelenir.
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("beklenmeyen hata: {info}");
        previous(info);
    }));
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let config_dir = app.path().app_config_dir()?;
    let store = SettingsStore::new(config_dir.join("settings.json"));
    let settings = settings_io::load(&store);

    let mode = PlatformMode::from_env();
    let seed = cova_platform::mock::now_ms();
    let services = PlatformServices::build(mode, settings.developer.mock_scenario, seed);
    // Yetki, ayarlar çalışma zamanına verilmeden önce uygulanır (§12.4).
    let mut settings = settings;
    // Aşama 2: ilk açılışta 7 günlük Pro denemesi başlar.
    let trial_changed = license::ensure_trial(&services, &mut settings);
    let (entitlements, key_err) = license::compute(&services, &settings);
    if let Some(e) = key_err {
        tracing::warn!("kasadaki lisans anahtarı geçersiz: {e}");
    }
    let locked = cova_core::license::enforce(&mut settings, &entitlements);
    // Free'de kendiliğinden kapatılan pano/raf hatırlanır; Pro'da geri açılır.
    cova_core::license::remember_auto_locked(&mut settings, &locked);
    let restored = cova_core::license::restore_auto_locked(&mut settings, &entitlements);
    if !locked.is_empty() || restored || trial_changed {
        tracing::info!(?locked, restored, "ayarlar yetkiye uyduruldu");
        if let Err(e) = store.save(&settings) {
            tracing::warn!("ayarlar kaydedilemedi: {e}");
        }
    }
    tracing::info!(
        ?mode,
        native_telemetry = services.native_telemetry,
        "platform hazır"
    );

    let suppressed = Arc::new(AtomicBool::new(false));
    let (runtime_handle, runtime_fut) = runtime::start(
        &services,
        RuntimeConfig::from_settings(&settings),
        Arc::new(sink::TauriSink::new(
            handle.clone(),
            Arc::clone(&suppressed),
        )),
    );
    tauri::async_runtime::spawn(Arc::clone(&services.mock).run());
    if let Some(claude) = services.claude.clone() {
        tauri::async_runtime::spawn(claude.run());
    }
    tauri::async_runtime::spawn(runtime_fut);

    let browser_bridge = cova_bridge::Bridge::new(
        Arc::new(bridge::SecretVault(Arc::clone(&services.secrets))),
        env!("CARGO_PKG_VERSION"),
        settings.bridge.extension_id.clone(),
    );
    bridge::spawn_forwarder(handle.clone(), &browser_bridge);

    // Bırakma bölgesi ilk yerleşimde (`window::place`) kenara göre güncellenir.
    let pointer = Arc::new(Mutex::new(PointerTracker::new(
        cova_core::dock::drop_zone(
            settings.general.dock_edge,
            window::WINDOW_WIDTH / 2.0,
            window::WINDOW_WIDTH,
            window::WINDOW_HEIGHT,
        ),
        settings.shelf.dwell_ms,
    )));
    let shutting_down = Arc::new(AtomicBool::new(false));
    let productivity = Arc::new(productivity::Productivity::new(
        &handle, &services, &settings,
    ));
    productivity.apply_limits(&entitlements);

    app.manage(AppState {
        services: services.clone(),
        bridge: browser_bridge,
        runtime: runtime_handle,
        settings: Mutex::new(settings.clone()),
        saver: SettingsSaver::spawn(store.clone()),
        store,
        pointer: Arc::clone(&pointer),
        dock: Mutex::new(window::DockState::default()),
        island_visible: AtomicBool::new(false),
        shutting_down: Arc::clone(&shutting_down),
        productivity,
        license: Mutex::new(entitlements),
    });
    license::spawn_trial_watch(&handle);

    #[cfg(target_os = "windows")]
    if let Some(win) = window::island(&handle) {
        let hwnd = win.hwnd()?;
        services
            .window
            .make_tool_window(RawWindow(hwnd.0 as isize))?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        // Linux'ta araç penceresi davranışını `skipTaskbar` sağlar.
        services.window.make_tool_window(RawWindow(0))?;
    }

    tray::create(&handle, &settings, true)?;
    set_island_visible(&handle, true);
    // Pencere tıklamaları geçirerek başlar; imleç adaya gelince döngü açar.
    // Linux'ta (tao/GTK) yerel pencere ancak gösterildikten sonra oluştuğu için
    // bu çağrı `show()` sonrasına konur; Windows'ta sıra fark etmez.
    if handle.state::<AppState>().is_visible()
        && let Some(win) = window::island(&handle)
    {
        win.set_ignore_cursor_events(true)?;
    }

    // Raf, pano, Pomodoro ve Hızlı Not (Faz 4). Bırakma hedefi pencere görünür
    // olduktan sonra bağlanır.
    productivity::start(&handle);
    shortcuts::apply(&handle, &settings);

    // Faz 5: otomatik başlatma kaydını ayara uydur, ilk açılışta sihirbazı aç,
    // haftalık güncelleme denetimi (yalnızca yapılandırılmış derlemelerde).
    autostart::apply(&handle, settings.general.autostart);
    if !settings.onboarding.completed
        && let Err(e) = settings_window::open(&handle, Some("onboarding"))
    {
        tracing::warn!("ilk açılış sihirbazı açılamadı: {e}");
    }
    updater::schedule(&handle);

    window::watch_display_changes(&handle, Arc::clone(&shutting_down));
    if settings.bridge.enabled {
        let app = handle.clone();
        tauri::async_runtime::spawn(async move { bridge::apply(&app).await });
    }

    let visible_handle = handle.clone();
    window::spawn_pointer_loop(
        handle,
        pointer,
        Arc::clone(&services.window),
        move || visible_handle.state::<AppState>().is_visible(),
        suppressed,
        shutting_down,
    );
    Ok(())
}

/// Uygulamayı başlatır.
pub fn run() {
    init_tracing();
    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // İkinci kez açılırsa yeni süreç kapanır, mevcut ada görünür yapılır.
            set_island_visible(app, true);
        }))
        .plugin(shortcuts::plugin())
        .plugin(autostart::plugin())
        .plugin(settings_window::window_state_plugin());
    if let Some(p) = updater::plugin() {
        builder = builder.plugin(p);
    }
    let app = builder
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            commands::settings::settings_export,
            commands::settings::settings_import,
            shortcuts::shortcuts_status,
            commands::ai::ai_refresh,
            commands::ai::ai_claude_dir_info,
            commands::ai::ai_validate_claude_dir,
            commands::ai::ai_admin_key_stored,
            commands::ai::ai_set_admin_key,
            commands::ai::ai_clear_admin_key,
            commands::ai::ai_usage_history,
            commands::ai::ai_open_stats_window,
            commands::ai::ai_open_usage_page,
            commands::bridge::bridge_status,
            commands::bridge::bridge_set_enabled,
            commands::bridge::bridge_start_pairing,
            commands::bridge::bridge_cancel_pairing,
            commands::bridge::bridge_unpair,
            commands::app::app_info,
            commands::diag::diag_export_bundle,
            commands::diag::diag_open_feedback,
            commands::app::dev_set_mock_scenario,
            commands::studio::settings_open_window,
            commands::studio::focus_open_window,
            commands::studio::onboarding_finish,
            commands::studio::app_set_autostart,
            commands::studio::app_autostart_state,
            commands::studio::app_monitors,
            commands::studio::update_status,
            commands::studio::update_check,
            commands::studio::update_install,
            commands::license::license_state,
            commands::license::license_set_dev_unlock,
            commands::license::license_activate,
            commands::license::license_clear_key,
            commands::license::license_deactivate_device,
            commands::license::license_revalidate,
            commands::license::license_open_purchase,
            commands::island::island_get_snapshot,
            commands::island::island_set_hit_region,
            commands::island::island_hide,
            commands::island::island_get_placement,
            commands::island::island_drag_start,
            commands::island::island_drag_move,
            commands::island::island_drag_end,
            commands::media::media_control,
            commands::settings::settings_get,
            commands::settings::settings_update,
            commands::system::audio_set_volume,
            commands::system::audio_set_muted,
            commands::system::audio_set_output,
            commands::system::mic_set_muted,
            commands::system::audio_adjust_volume,
            commands::system::brightness_set,
            commands::system::brightness_adjust,
            productivity::shelf_list,
            productivity::shelf_remove,
            productivity::shelf_clear,
            productivity::shelf_add_text,
            productivity::shelf_copy,
            productivity::shelf_start_drag_out,
            productivity::focus_state,
            productivity::focus_command,
            productivity::focus_history,
            productivity::focus_open_dnd_settings,
            productivity::clipboard_list,
            productivity::clipboard_pin,
            productivity::clipboard_remove,
            productivity::clipboard_clear,
            productivity::clipboard_copy,
            productivity::clipboard_paste,
            productivity::clipboard_copy_transformed,
            productivity::clipboard_search_focus,
            productivity::clipboard_search_blur,
            commands::apps::apps_list,
            commands::apps::apps_activate,
            productivity::assistant_input_focus,
            productivity::assistant_input_blur,
            productivity::scratchpad_load,
            productivity::scratchpad_save,
            productivity::scratchpad_open,
            productivity::scratchpad_close,
        ])
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(e) => {
            tracing::error!("Cova başlatılamadı: {e}");
            std::process::exit(1);
        }
    };

    app.run(|handle, event| {
        if let RunEvent::Exit = event
            && let Some(state) = handle.try_state::<AppState>()
        {
            state.shutting_down.store(true, Ordering::Relaxed);
            // Geçici raf parçaları silinir, bekleyen not yazılır.
            state.productivity.shutdown();
            // Bekleyen gecikmeli kayıt olsa bile son hâl senkron yazılır.
            if let Err(e) = state.store.save(&state.settings()) {
                tracing::error!("çıkışta ayarlar kaydedilemedi: {e}");
            }
        }
    });
}
