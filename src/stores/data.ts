/** Rust'tan gelen veri. Her alan bir olayla güncellenir; açılışta tek anlık görüntü gelir. */
import { create } from "zustand";
import type { AiAlert } from "../ipc/bindings/AiAlert";
import type { AiState } from "../ipc/bindings/AiState";
import type { AppInfo } from "../ipc/bindings/AppInfo";
import type { AudioDevice } from "../ipc/bindings/AudioDevice";
import type { BridgeStatus } from "../ipc/bindings/BridgeStatus";
import type { BrightnessState } from "../ipc/bindings/BrightnessState";
import type { HudEvent } from "../ipc/bindings/HudEvent";
import type { Feature } from "../ipc/bindings/Feature";
import type { IslandSnapshot } from "../ipc/bindings/IslandSnapshot";
import type { LicenseView } from "../ipc/bindings/LicenseView";
import type { MediaSnapshot } from "../ipc/bindings/MediaSnapshot";
import type { MicState } from "../ipc/bindings/MicState";
import type { MockScenario } from "../ipc/bindings/MockScenario";
import type { PowerState } from "../ipc/bindings/PowerState";
import type { PrivacyState } from "../ipc/bindings/PrivacyState";
import type { Settings } from "../ipc/bindings/Settings";
import type { TelemetrySample } from "../ipc/bindings/TelemetrySample";
import type { VisibilityState } from "../ipc/bindings/VisibilityState";
import type { VolumeState } from "../ipc/bindings/VolumeState";

export interface DataState {
  media: MediaSnapshot | null;
  ai: AiState | null;
  /** Son `ai://alert` olayı (eşik aşımı veya geri dönüş). */
  aiAlert: AiAlert | null;
  /** Tarayıcı köprüsünün durumu; uygulama açılırken bir kez okunur. */
  bridge: BridgeStatus | null;
  telemetry: TelemetrySample | null;
  volume: VolumeState | null;
  outputs: AudioDevice[];
  mic: MicState | null;
  privacy: PrivacyState;
  power: PowerState | null;
  /** Adanın bulunduğu monitörün parlaklığı; desteklenmiyorsa `null`. */
  brightness: BrightnessState | null;
  /** Tam ekran/kara liste politikasının kararı (§7.7). */
  visibility: VisibilityState;
  /** Son ses/parlaklık katmanı olayı; `seq` aynı değerin tekrarını da ayırt eder. */
  hud: { event: HudEvent; seq: number } | null;
  settings: Settings | null;
  /** Lisans durumu (Faz 5). `null`: henüz okunmadı; kilit Rust'ta yine uygulanır. */
  license: LicenseView | null;
  appInfo: AppInfo | null;
  scenario: MockScenario;
  demoData: boolean;
  /** Son komut hatası (kısa süre gösterilir). */
  error: string | null;
}

interface DataActions {
  applySnapshot: (s: IslandSnapshot) => void;
  showHud: (e: HudEvent) => void;
  patch: (p: Partial<DataState>) => void;
}

export const initialData: DataState = {
  media: null,
  ai: null,
  aiAlert: null,
  bridge: null,
  telemetry: null,
  volume: null,
  outputs: [],
  mic: null,
  privacy: { micInUse: [], cameraInUse: [] },
  power: null,
  brightness: null,
  visibility: { state: "visible", reason: "normal" },
  hud: null,
  settings: null,
  license: null,
  appInfo: null,
  scenario: "busy",
  demoData: true,
  error: null,
};

export const useDataStore = create<DataState & DataActions>((set) => ({
  ...initialData,
  applySnapshot: (s) => {
    set({
      media: s.media,
      ai: s.ai,
      telemetry: s.telemetry,
      volume: s.volume,
      outputs: s.outputs,
      mic: s.mic,
      privacy: s.privacy,
      power: s.power,
      brightness: s.brightness,
      visibility: s.visibility,
      scenario: s.scenario,
      demoData: s.demoData,
    });
  },
  showHud: (event) => {
    set((s) => ({ hud: { event, seq: (s.hud?.seq ?? 0) + 1 } }));
  },
  patch: (p) => {
    set(p);
  },
}));

/**
 * Özellik açık mı. Lisans henüz okunmadıysa `true` döner: arayüz kilidi yalnızca
 * gösterimdir, asıl denetim Rust komutlarındadır (`license::require`).
 */
export function useHasFeature(feature: Feature): boolean {
  return useDataStore(
    (s) => s.license?.entitlements.features.includes(feature) ?? true,
  );
}
