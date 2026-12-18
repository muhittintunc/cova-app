/** Testler için sahte taşıyıcı: komutları kaydeder, olayları elle yayınlatır. */
import defaultSettings from "../../tests/fixtures/default-settings.json";
import type { LicenseView } from "../ipc/bindings/LicenseView";
import type { UpdateStatus } from "../ipc/bindings/UpdateStatus";
import type { AppInfo } from "../ipc/bindings/AppInfo";
import type { BridgeStatus } from "../ipc/bindings/BridgeStatus";
import type { IslandSnapshot } from "../ipc/bindings/IslandSnapshot";
import type { Settings } from "../ipc/bindings/Settings";
import type { EventMap, EventName } from "../ipc/events";
import type { Transport, Unlisten } from "../ipc/transport";

export const settingsFixture = defaultSettings as Settings;

export const snapshotFixture: IslandSnapshot = {
  layout: {
    leading: null,
    trailing: null,
    privacy: { mic: false, camera: false },
    notification: null,
  },
  media: {
    sessionId: "mock-0",
    title: "Gece Yarısı Kodu",
    artist: "Cova Demo Ensemble",
    album: "Derleme Saatleri",
    sourceApp: "Spotify",
    status: "playing",
    positionMs: 37_000,
    durationMs: 214_000,
    positionAtMs: Date.now(),
    caps: {
      canSeek: true,
      canNext: true,
      canPrevious: true,
      canPlayPause: true,
    },
    palette: { primary: "#7C5CFF", secondary: "#2DD4BF" },
    artworkUrl: null,
  },
  ai: null,
  telemetry: {
    cpuPct: 12,
    ramUsedMb: 7000,
    ramTotalMb: 16384,
    netRxBps: 1000,
    netTxBps: 100,
  },
  volume: { level: 0.4, muted: false },
  outputs: [{ id: "mock-speakers", name: "Hoparlör", isDefault: true }],
  mic: { muted: false, deviceName: null },
  privacy: { micInUse: [], cameraInUse: [] },
  power: { hasBattery: true, percent: 80, charging: true },
  brightness: { monitor: "mock-primary", level: 0.6 },
  visibility: { state: "visible", reason: "normal" },
  demoData: true,
  scenario: "calm",
};

const appInfo: AppInfo = {
  version: "0.1.0",
  demoData: true,
  nativeTelemetry: false,
  outputSwitching: true,
  devUnlockAvailable: true,
  os: "test",
};

export const bridgeFixture: BridgeStatus = {
  enabled: false,
  listeningPort: null,
  paired: false,
  extensionId: null,
  connected: false,
  claudeTabOpen: false,
  lastUpdateMs: null,
  selectorsVersion: null,
  pairing: null,
  selectorMiss: null,
  error: null,
};

export const freeLicense: LicenseView = {
  entitlements: {
    tier: "free",
    source: "free",
    features: ["drop_shelf", "clipboard_history"],
    holder: null,
    validUntil: null,
  },
  devUnlockAvailable: true,
  devKeySupported: true,
  keyHint: null,
  keyError: null,
  ownerBadge: false,
  trialEndsAt: null,
  trialDaysLeft: null,
  freeShelfLimit: 3,
  freeClipboardLimit: 5,
  purchaseConfigured: false,
  purchase: null,
  purchaseLink: false,
  supportLink: false,
};

export const proLicense: LicenseView = {
  ...freeLicense,
  entitlements: {
    tier: "pro",
    source: "dev_unlock",
    features: [
      "ai_bridge",
      "ai_admin_api",
      "drop_shelf",
      "clipboard_history",
      "extra_themes",
      "multi_monitor_pick",
      "unlimited_shelf",
      "unlimited_clipboard",
    ],
    holder: null,
    validUntil: null,
  },
};

export const updateFixture: UpdateStatus = {
  configured: false,
  currentVersion: "0.1.0",
  available: null,
  lastCheckUnixS: null,
  error: null,
};

export class FakeTransport implements Transport {
  calls: { cmd: string; args: Record<string, unknown> | undefined }[] = [];
  private handlers = new Map<string, Set<(p: unknown) => void>>();
  private overrides = new Map<string, unknown>();

  /**
   * Bir komutun yanıtını değiştirir: sabit değer, argümanları alan fonksiyon
   * veya `Error` (komut o mesajla reddedilir).
   */
  reply(cmd: string, value: unknown): void {
    this.overrides.set(cmd, value);
  }

  invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
    this.calls.push({ cmd, args });
    const replies: Record<string, unknown> = {
      island_get_snapshot: snapshotFixture,
      island_get_placement: { edge: "bottom", anchorX: 380, dragging: false },
      settings_get: settingsFixture,
      app_info: appInfo,
      bridge_status: bridgeFixture,
      shelf_list: [],
      clipboard_list: {
        items: [],
        pinsPersisted: false,
        enabled: true,
        limit: null,
        canPin: true,
      },
      focus_state: {
        phase: "idle",
        paused: false,
        preset: "classic",
        totalMs: 0,
        remainingMs: 0,
        completedFocus: 0,
      },
      focus_history: [],
      scratchpad_load: "",
      license_state: freeLicense,
      update_status: updateFixture,
      app_monitors: [
        { name: "DISPLAY1", primary: true, width: 2560, height: 1440 },
      ],
      app_autostart_state: false,
      diag_export_bundle:
        "C:\\Users\\demo\\Downloads\\cova-tanilama-20261218-081000.zip",
      diag_open_feedback: null,
      license_open_purchase: null,
      settings_export:
        "C:\\Users\\demo\\Downloads\\cova-ayarlar-20261218-090000.json",
      settings_import: { settings: settingsFixture, lockedFeatures: [] },
      shortcuts_status: [
        {
          action: "toggle_island",
          shortcut: "Alt+Shift+Space",
          registered: true,
        },
        { action: "clipboard", shortcut: "Alt+Shift+V", registered: true },
        { action: "scratchpad", shortcut: "Alt+Shift+N", registered: true },
        { action: "focus", shortcut: "Alt+Shift+F", registered: false },
        {
          action: "media_play_pause",
          shortcut: "Alt+Shift+P",
          registered: true,
        },
      ],
    };
    const o = this.overrides.get(cmd);
    const value =
      typeof o === "function" ? (o as (a: unknown) => unknown)(args) : o;
    // Tauri komut hataları arayüze düz metin olarak gelir.
    // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors -- Tauri gerçekte de düz metinle reddeder.
    if (value instanceof Error) return Promise.reject(value.message);
    return Promise.resolve((value ?? replies[cmd] ?? null) as T);
  }

  // Yük tipi olay adına bağlıdır; çağıran (`events.ts`) tipi bilir.
  // eslint-disable-next-line @typescript-eslint/no-unnecessary-type-parameters
  listen<T>(event: string, handler: (payload: T) => void): Promise<Unlisten> {
    const set = this.handlers.get(event) ?? new Set();
    const h = handler as (p: unknown) => void;
    set.add(h);
    this.handlers.set(event, set);
    return Promise.resolve(() => {
      set.delete(h);
    });
  }

  emit<K extends EventName>(event: K, payload: EventMap[K]): void {
    for (const h of this.handlers.get(event) ?? []) h(payload);
  }

  called(
    cmd: string,
  ): { cmd: string; args: Record<string, unknown> | undefined }[] {
    return this.calls.filter((c) => c.cmd === cmd);
  }
}
