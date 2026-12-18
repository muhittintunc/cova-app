/** Rust'tan gelen olaylar. Adlar `cova-platform/src/runtime.rs` ile aynıdır. */
import type { AiAlert } from "./bindings/AiAlert";
import type { AiNotice } from "./bindings/AiNotice";
import type { AiState } from "./bindings/AiState";
import type { AudioDevice } from "./bindings/AudioDevice";
import type { BridgeStatus } from "./bindings/BridgeStatus";
import type { BrightnessState } from "./bindings/BrightnessState";
import type { ClipboardView } from "./bindings/ClipboardView";
import type { CompactLayout } from "./bindings/CompactLayout";
import type { FocusFinished } from "./bindings/FocusFinished";
import type { FocusSession } from "./bindings/FocusSession";
import type { FocusState } from "./bindings/FocusState";
import type { HudEvent } from "./bindings/HudEvent";
import type { IslandPlacement } from "./bindings/IslandPlacement";
import type { LicenseView } from "./bindings/LicenseView";
import type { MediaSnapshot } from "./bindings/MediaSnapshot";
import type { MicState } from "./bindings/MicState";
import type { MockScenario } from "./bindings/MockScenario";
import type { PointerState } from "./bindings/PointerState";
import type { PowerState } from "./bindings/PowerState";
import type { PrivacyState } from "./bindings/PrivacyState";
import type { Settings } from "./bindings/Settings";
import type { ShelfItem } from "./bindings/ShelfItem";
import type { ShortcutStatus } from "./bindings/ShortcutStatus";
import type { SkipReason } from "./bindings/SkipReason";
import type { TelemetrySample } from "./bindings/TelemetrySample";
import type { UpdateStatus } from "./bindings/UpdateStatus";
import type { VisibilityState } from "./bindings/VisibilityState";
import type { VolumeState } from "./bindings/VolumeState";
import { transport, type Unlisten } from "./transport";

export interface EventMap {
  "island://layout": CompactLayout;
  "island://pointer": PointerState;
  "island://visibility": VisibilityState;
  /** Alt/üst kenar, ağzın yatay konumu ve sürükleme durumu (`window.rs::place_at`). */
  "island://placement": IslandPlacement;
  "media://snapshot": MediaSnapshot | null;
  "ai://state": AiState;
  "ai://alert": AiAlert;
  /** Aşama 2: eşik ve yenilenme bildirimi (masaüstüne de gidebilir). */
  "ai://notice": AiNotice;
  "bridge://status": BridgeStatus;
  "system://telemetry": TelemetrySample;
  "system://volume": VolumeState;
  "system://outputs": AudioDevice[];
  "system://mic": MicState;
  "system://privacy": PrivacyState;
  "system://power": PowerState;
  "system://brightness": BrightnessState;
  "system://hud": HudEvent;
  "settings://changed": Settings;
  "dev://scenario": MockScenario;
  // Faz 4: üretkenlik modülleri (src-tauri/src/productivity.rs)
  "shelf://items": ShelfItem[];
  /** Kendi OLE bırakma hedefimize desteklenen içerik geldi/ayrıldı (Karar K14). */
  "shelf://drag": { active: boolean };
  "shelf://rejected": { reason: string };
  "shelf://drag-out": { dropped: boolean };
  "clipboard://items": ClipboardView;
  /** Gizlilik filtresi bir kopyalamayı kaydetmedi; içerik asla gelmez. */
  "clipboard://skipped": { reason: SkipReason };
  "focus://state": FocusState;
  "focus://finished": FocusFinished;
  /** Tamamlanan odak blokları (son 60 gün), her yeni kayıtta. */
  "focus://history": FocusSession[];
  "scratchpad://state": { open: boolean };
  "scratchpad://shortcut": { shortcut: string; registered: boolean };
  "shortcuts://status": ShortcutStatus[];
  /** Global pano kısayolu: arama kutusu odaklı aç / kapat. */
  "clipboard://open": { open: boolean };
  // Faz 5
  "license://changed": LicenseView;
  "update://status": UpdateStatus;
  /** Ayarlar penceresi zaten açıkken başka bir bölüme götürülür. */
  "settings://navigate": string;
}

export type EventName = keyof EventMap;

export function subscribe<K extends EventName>(
  name: K,
  handler: (payload: EventMap[K]) => void,
): Promise<Unlisten> {
  return transport().listen<EventMap[K]>(name, handler);
}
