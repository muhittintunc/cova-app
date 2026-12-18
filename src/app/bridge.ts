/**
 * Rust ile arayüz arasındaki bağ: açılışta tam durumu alır, sonra olayları
 * mağazalara (store) yazar. Dönen fonksiyon tüm dinleyicileri kapatır.
 */
import { commands } from "../ipc/commands";
import { subscribe } from "../ipc/events";
import type { Unlisten } from "../ipc/transport";
import { useDataStore } from "../stores/data";
import { useIslandStore } from "../stores/island";
import { startProductivity } from "./productivity";

export async function startBridge(): Promise<Unlisten> {
  const data = useDataStore.getState();
  const island = useIslandStore.getState();
  // İlk okuma yanıtı, o arada gelen daha yeni bir olayın üzerine yazmasın diye
  // olaylar sayılır; yanıt geldiğinde araya olay girmişse yanıt atılır.
  let placementEvents = 0;
  let licenseEvents = 0;

  // Önce dinleyiciler açılır ki anlık görüntü ile ilk olay arasında değişiklik kaçmasın.
  const unlisteners = await Promise.all([
    subscribe("island://layout", (l) => useIslandStore.getState().setLayout(l)),
    subscribe("island://pointer", (p) =>
      useIslandStore.getState().setPointer(p),
    ),
    subscribe("island://placement", (p) => {
      placementEvents += 1;
      useIslandStore.getState().setPlacement(p);
    }),
    subscribe("island://visibility", (visibility) =>
      data.patch({ visibility }),
    ),
    subscribe("media://snapshot", (media) => data.patch({ media })),
    subscribe("ai://state", (ai) => data.patch({ ai })),
    subscribe("ai://alert", (aiAlert) => {
      // Kenar ışığı hemen değişsin; bir sonraki `ai://state` aynı seviyeyi getirir.
      const ai = useDataStore.getState().ai;
      data.patch(
        ai ? { aiAlert, ai: { ...ai, alert: aiAlert.level } } : { aiAlert },
      );
    }),
    subscribe("bridge://status", (bridge) => data.patch({ bridge })),
    subscribe("system://telemetry", (telemetry) => data.patch({ telemetry })),
    subscribe("system://volume", (volume) => data.patch({ volume })),
    subscribe("system://outputs", (outputs) => data.patch({ outputs })),
    subscribe("system://mic", (mic) => data.patch({ mic })),
    subscribe("system://privacy", (privacy) => data.patch({ privacy })),
    subscribe("system://power", (power) => data.patch({ power })),
    subscribe("system://brightness", (brightness) =>
      data.patch({ brightness }),
    ),
    subscribe("system://hud", (e) => useDataStore.getState().showHud(e)),
    subscribe("settings://changed", (settings) => data.patch({ settings })),
    subscribe("dev://scenario", (scenario) => data.patch({ scenario })),
    subscribe("license://changed", (license) => {
      licenseEvents += 1;
      data.patch({ license });
    }),
  ]);

  const [snapshot, settings, appInfo, bridge] = await Promise.all([
    commands.snapshot(),
    commands.getSettings(),
    commands.appInfo(),
    commands.bridgeStatus(),
  ]);
  data.applySnapshot(snapshot);
  data.patch({ settings, appInfo, bridge });
  // Lisans okunamazsa (eski çekirdek, test) arayüz kilit göstermez; Rust yine denetler.
  const licenseSeen = licenseEvents;
  commands
    .licenseState()
    .then((license) => {
      if (licenseEvents === licenseSeen)
        useDataStore.getState().patch({ license });
    })
    .catch(reportError);
  island.setLayout(snapshot.layout);
  // Yerleşim olayı pencere açılırken arayüzden önce gelmiş olabilir.
  const placementSeen = placementEvents;
  commands
    .getPlacement()
    .then((p) => {
      if (placementEvents === placementSeen)
        useIslandStore.getState().setPlacement(p);
    })
    .catch(reportError);
  const stopProductivity = await startProductivity();

  return () => {
    stopProductivity();
    for (const u of unlisteners) u();
  };
}

/** Komut hatasını kısa süre gösterir; konsola da yazar. */
export function reportError(e: unknown): void {
  const message = e instanceof Error ? e.message : String(e);
  console.error("Cova komutu başarısız:", message);
  useDataStore.getState().patch({ error: message });
  window.setTimeout(() => {
    if (useDataStore.getState().error === message)
      useDataStore.getState().patch({ error: null });
  }, 3000);
}

/** Bir komutu çalıştırır, hatasını raporlar. Düğmelerin `onClick`'i için. */
export function run(p: Promise<unknown>): void {
  p.catch(reportError);
}
