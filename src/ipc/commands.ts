/** Rust komutlarının tipli sarmalayıcıları. Adlar `src-tauri/src/commands` ile aynıdır. */
import type { AppInfo } from "./bindings/AppInfo";
import type { BridgeStatus } from "./bindings/BridgeStatus";
import type { ClaudeDirInfo } from "./bindings/ClaudeDirInfo";
import type { ClipboardView } from "./bindings/ClipboardView";
import type { FocusCommand } from "./bindings/FocusCommand";
import type { FocusSession } from "./bindings/FocusSession";
import type { FocusState } from "./bindings/FocusState";
import type { IslandSnapshot } from "./bindings/IslandSnapshot";
import type { IslandPlacement } from "./bindings/IslandPlacement";
import type { LicenseView } from "./bindings/LicenseView";
import type { LogicalRect } from "./bindings/LogicalRect";
import type { MediaCommand } from "./bindings/MediaCommand";
import type { MockScenario } from "./bindings/MockScenario";
import type { PairingInfo } from "./bindings/PairingInfo";
import type { Settings } from "./bindings/Settings";
import type { Feature } from "./bindings/Feature";
import type { ShelfItem } from "./bindings/ShelfItem";
import type { ShortcutStatus } from "./bindings/ShortcutStatus";
import type { TextTransform } from "./bindings/TextTransform";
import type { UpdateStatus } from "./bindings/UpdateStatus";
import type { UsageHistoryView } from "./bindings/UsageHistoryView";
import { transport } from "./transport";

/** Ayar yaması: her alan isteğe bağlı (RFC 7396 birleştirme yaması). */
export type SettingsPatch = DeepPartial<Settings>;
/** `app_monitors` yanıtı (src-tauri/src/commands/studio.rs). */
export interface MonitorInfo {
  name: string;
  primary: boolean;
  width: number;
  height: number;
}

/**
 * Ayarlar Stüdyosu rotaları (src-tauri/src/settings_window.rs ile aynı). Odak
 * ayrı bir penceredir (`#/focus`, `commands.openFocus`).
 */
export type StudioRoute =
  | "general"
  | "appearance"
  | "modules"
  | "ai"
  | "shelf"
  | "system"
  | "fullscreen"
  | "clipboard"
  | "notes"
  | "shortcuts"
  | "license"
  | "about"
  | "onboarding";

type DeepPartial<T> = {
  [K in keyof T]?: T[K] extends (infer U)[]
    ? U[]
    : T[K] extends object
      ? DeepPartial<T[K]>
      : T[K];
};

const call = <T>(cmd: string, args?: Record<string, unknown>) =>
  transport().invoke<T>(cmd, args);

/** `settings_import` sonucu: uygulanan ayarlar ve Free'ye çekilen Pro özellikleri. */
export interface SettingsImportResult {
  settings: Settings;
  lockedFeatures: Feature[];
}

/** `apps_list` öğesi (`src-tauri/src/commands/apps.rs::AppWindowView`). */
export interface AppWindowView {
  /** Pencere tanıtıcısı; `apps_activate`'e geri verilir. */
  id: number;
  title: string;
  /** `chrome.exe` gibi; okunamazsa boş. */
  exe: string;
}

export const commands = {
  appInfo: () => call<AppInfo>("app_info"),
  // Uygulamalar sekmesi: açık pencereler arasında geçiş
  appsList: () => call<AppWindowView[]>("apps_list"),
  appsActivate: (id: number) => call<null>("apps_activate", { id }),
  snapshot: () => call<IslandSnapshot>("island_get_snapshot"),
  setHitRegion: (rect: LogicalRect) =>
    call<null>("island_set_hit_region", { rect }),
  hideIsland: () => call<null>("island_hide"),
  getPlacement: () => call<IslandPlacement>("island_get_placement"),
  /** Yatay sürükleme: imleci Rust okur; arayüz yalnızca başlatır ve bitirir. */
  dragStart: () => call<null>("island_drag_start"),
  dragMove: () => call<null>("island_drag_move"),
  dragEnd: () => call<null>("island_drag_end"),
  media: (cmd: MediaCommand) => call<null>("media_control", { cmd }),
  setVolume: (level: number) => call<null>("audio_set_volume", { level }),
  adjustVolume: (delta: number) => call<null>("audio_adjust_volume", { delta }),
  setBrightness: (level: number) => call<null>("brightness_set", { level }),
  adjustBrightness: (delta: number) =>
    call<null>("brightness_adjust", { delta }),
  setVolumeMuted: (muted: boolean) => call<null>("audio_set_muted", { muted }),
  setOutput: (id: string) => call<null>("audio_set_output", { id }),
  setMicMuted: (muted: boolean) => call<null>("mic_set_muted", { muted }),
  getSettings: () => call<Settings>("settings_get"),
  updateSettings: (patch: SettingsPatch) =>
    call<Settings>("settings_update", { patch }),
  setScenario: (scenario: MockScenario) =>
    call<Settings>("dev_set_mock_scenario", { scenario }),

  // Faz 3: Claude kullanımı (§8.A)
  aiRefresh: () => call<null>("ai_refresh"),
  claudeDirInfo: () => call<ClaudeDirInfo | null>("ai_claude_dir_info"),
  validateClaudeDir: (path: string) =>
    call<ClaudeDirInfo>("ai_validate_claude_dir", { path }),
  adminKeyStored: () => call<boolean>("ai_admin_key_stored"),
  setAdminKey: (key: string) => call<null>("ai_set_admin_key", { key }),
  clearAdminKey: () => call<null>("ai_clear_admin_key"),
  // Aşama 2: AI Kullanım Paneli ve bayat köprü düğmesi
  aiUsageHistory: () => call<UsageHistoryView | null>("ai_usage_history"),
  aiOpenStatsWindow: () => call<null>("ai_open_stats_window"),
  aiOpenUsagePage: () => call<null>("ai_open_usage_page"),
  /** Adım 1/3: maskelenmiş ayarlar + son günlükler; kaydedilen yolu döner. */
  diagExportBundle: () => call<string>("diag_export_bundle"),
  diagOpenFeedback: () => call<null>("diag_open_feedback"),
  /** Gizli alanlar çıkarılmış JSON yedeği yazar; dosyanın yolunu döner. */
  settingsExport: () => call<string>("settings_export"),
  settingsImport: (text: string) =>
    call<SettingsImportResult>("settings_import", { text }),
  shortcutsStatus: () => call<ShortcutStatus[]>("shortcuts_status"),

  // Faz 3: tarayıcı köprüsü (§9)
  bridgeStatus: () => call<BridgeStatus>("bridge_status"),
  bridgeSetEnabled: (enabled: boolean) =>
    call<BridgeStatus>("bridge_set_enabled", { enabled }),
  bridgeStartPairing: () => call<PairingInfo>("bridge_start_pairing"),
  bridgeCancelPairing: () => call<null>("bridge_cancel_pairing"),
  bridgeUnpair: () => call<BridgeStatus>("bridge_unpair"),

  // Faz 4: Drop Shelf (§8.C)
  shelfList: () => call<ShelfItem[]>("shelf_list"),
  shelfRemove: (id: number) => call<ShelfItem[]>("shelf_remove", { id }),
  shelfClear: () => call<ShelfItem[]>("shelf_clear"),
  shelfAddText: (text: string) => call<ShelfItem[]>("shelf_add_text", { text }),
  shelfCopy: (id: number) => call<null>("shelf_copy", { id }),
  shelfStartDragOut: (id: number) => call<null>("shelf_start_drag_out", { id }),

  // Faz 4: Odak/Pomodoro
  focusState: () => call<FocusState>("focus_state"),
  focus: (command: FocusCommand) =>
    call<FocusState>("focus_command", { command }),
  /** Odak Stüdyosu (ayrı pencere) ve odak geçmişi. */
  openFocus: () => call<null>("focus_open_window"),
  focusHistory: () => call<FocusSession[]>("focus_history"),
  /** Windows'un Rahatsız Etmeyin ayarını açar (yalnızca Windows). */
  openDndSettings: () => call<null>("focus_open_dnd_settings"),

  // Faz 4: akıllı pano (K9)
  clipboardList: () => call<ClipboardView>("clipboard_list"),
  clipboardPin: (id: number, pinned: boolean) =>
    call<ClipboardView>("clipboard_pin", { id, pinned }),
  clipboardRemove: (id: number) =>
    call<ClipboardView>("clipboard_remove", { id }),
  clipboardClear: () => call<ClipboardView>("clipboard_clear"),
  clipboardCopy: (id: number) => call<null>("clipboard_copy", { id }),
  clipboardPaste: (id: number) => call<null>("clipboard_paste", { id }),
  clipboardTransform: (id: number, transform: TextTransform, paste: boolean) =>
    call<null>("clipboard_copy_transformed", { id, transform, paste }),
  clipboardSearchFocus: () => call<null>("clipboard_search_focus"),
  clipboardSearchBlur: () => call<null>("clipboard_search_blur"),
  /** Asistan panelindeki yapılacaklar kutusu için klavye odağı. */
  assistantInputFocus: () => call<null>("assistant_input_focus"),
  assistantInputBlur: () => call<null>("assistant_input_blur"),

  // Faz 4: Hızlı Not (§7.6)
  scratchpadLoad: () => call<string>("scratchpad_load"),
  scratchpadSave: (text: string) => call<null>("scratchpad_save", { text }),
  scratchpadOpen: () => call<null>("scratchpad_open"),
  scratchpadClose: () => call<null>("scratchpad_close"),

  // Faz 5: Ayarlar Stüdyosu, sihirbaz, lisans, otomatik başlatma, güncelleyici
  openSettings: (route?: StudioRoute) =>
    call<null>("settings_open_window", { route: route ?? null }),
  onboardingFinish: () => call<Settings>("onboarding_finish"),
  setAutostart: (on: boolean) =>
    call<boolean | null>("app_set_autostart", { on }),
  autostartState: () => call<boolean | null>("app_autostart_state"),
  monitors: () => call<MonitorInfo[]>("app_monitors"),
  licenseState: () => call<LicenseView>("license_state"),
  licenseSetDevUnlock: (on: boolean) =>
    call<LicenseView>("license_set_dev_unlock", { on }),
  licenseActivate: (key: string) =>
    call<LicenseView>("license_activate", { key }),
  licenseClearKey: () => call<LicenseView>("license_clear_key"),
  licenseDeactivateDevice: () => call<LicenseView>("license_deactivate_device"),
  licenseRevalidate: () => call<LicenseView>("license_revalidate"),
  licenseOpenPurchase: () => call<null>("license_open_purchase"),
  updateStatus: () => call<UpdateStatus>("update_status"),
  updateCheck: () => call<UpdateStatus>("update_check"),
  updateInstall: () => call<null>("update_install"),
};
