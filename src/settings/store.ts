/**
 * Ayarlar Stüdyosu durumu. Ada penceresinin mağazasından ayrıdır: bu pencere
 * kapanınca yok edilir ve açılışta ayarları ile lisansı yeniden okur.
 */
import { create } from "zustand";
import type { AppInfo } from "../ipc/bindings/AppInfo";
import type { LicenseView } from "../ipc/bindings/LicenseView";
import type { Settings } from "../ipc/bindings/Settings";
import type { UpdateStatus } from "../ipc/bindings/UpdateStatus";
import { commands, type SettingsPatch, type StudioRoute } from "../ipc/commands";
import { subscribe } from "../ipc/events";
import type { Unlisten } from "../ipc/transport";
import { useDataStore } from "../stores/data";

export const ROUTES: readonly StudioRoute[] = [
  "general",
  "appearance",
  "modules",
  "ai",
  "shelf",
  "system",
  "fullscreen",
  "clipboard",
  "notes",
  "shortcuts",
  "license",
  "about",
];

export function parseRoute(hash: string): StudioRoute {
  const r = hash.replace(/^#\/?/, "").split(/[?/]/)[0] ?? "";
  return r === "onboarding" || (ROUTES as readonly string[]).includes(r)
    ? (r as StudioRoute)
    : "general";
}

interface StudioState {
  route: StudioRoute;
  settings: Settings | null;
  license: LicenseView | null;
  appInfo: AppInfo | null;
  update: UpdateStatus | null;
  /** Son başarısız işlemin ham hata metni (gösterimde `describeError`). */
  error: unknown;
  /** Son başarılı kayıt; "Kaydedildi" işareti için. */
  savedAt: number | null;
}

interface StudioActions {
  navigate: (route: StudioRoute) => void;
  /** Ayar yaması gönderir; başarılıysa yeni ayarı yazar, değilse hatayı tutar. */
  save: (patch: SettingsPatch) => Promise<boolean>;
  /** Komutu çalıştırır; hata olursa mağazaya yazar ve `undefined` döner. */
  attempt: <T>(p: Promise<T>) => Promise<T | undefined>;
  set: (p: Partial<StudioState>) => void;
}

export const useStudio = create<StudioState & StudioActions>((set, get) => ({
  route: "general",
  settings: null,
  license: null,
  appInfo: null,
  update: null,
  error: null,
  savedAt: null,
  navigate: (route) => {
    set({ route, error: null });
    if (window.location.hash !== `#/${route}`) {
      window.history.replaceState(null, "", `#/${route}`);
    }
  },
  save: async (patch) => {
    try {
      const settings = await commands.updateSettings(patch);
      set({ settings, error: null, savedAt: Date.now() });
      useDataStore.getState().patch({ settings });
      return true;
    } catch (e) {
      set({ error: e });
      // Rust yamayı reddetti veya kilitli ayarı kapattı: gerçek durumu yeniden oku.
      const fresh = await commands.getSettings().catch(() => get().settings);
      set({ settings: fresh });
      return false;
    }
  },
  attempt: async (p) => {
    try {
      const v = await p;
      set({ error: null });
      return v;
    } catch (e) {
      set({ error: e });
      return undefined;
    }
  },
  set: (p) => {
    set(p);
  },
}));

/** Dinleyicileri açar ve ilk durumu okur. Dönen fonksiyon dinleyicileri kapatır. */
export async function startStudio(): Promise<Unlisten> {
  const st = useStudio.getState();
  const unlisteners = await Promise.all([
    subscribe("settings://changed", (settings) => {
      useStudio.getState().set({ settings });
      // AI bölümü ada ile aynı bileşenleri kullanır; onlar veri mağazasını okur.
      useDataStore.getState().patch({ settings });
    }),
    subscribe("bridge://status", (bridge) => {
      useDataStore.getState().patch({ bridge });
    }),
    subscribe("license://changed", (license) => {
      useStudio.getState().set({ license });
      useDataStore.getState().patch({ license });
    }),
    subscribe("update://status", (update) => {
      useStudio.getState().set({ update });
    }),
    subscribe("settings://navigate", (route) => {
      useStudio.getState().navigate(parseRoute(route));
    }),
  ]);
  const [settings, license, appInfo, update, bridge] = await Promise.all([
    commands.getSettings(),
    commands.licenseState(),
    commands.appInfo(),
    commands.updateStatus().catch(() => null),
    commands.bridgeStatus().catch(() => null),
  ]);
  st.set({ settings, license, appInfo, update });
  useDataStore.getState().patch({ settings, license, appInfo, bridge });
  return () => {
    for (const u of unlisteners) u();
  };
}
