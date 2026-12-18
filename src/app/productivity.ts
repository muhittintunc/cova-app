/**
 * Faz 4 olaylarını mağazaya yazar ve yan etkilerini uygular: Hızlı Not açılınca
 * ada genişler ve Not sekmesine geçer, rafa bir şey sürüklenince Raf sekmesi açılır,
 * Pomodoro bitince (ayar açıksa) kısa bir ses çalar.
 */
import { commands } from "../ipc/commands";
import { subscribe } from "../ipc/events";
import type { Unlisten } from "../ipc/transport";
import { playChime } from "../lib/sound";
import { useIslandStore } from "../stores/island";
import { useProductivityStore } from "../stores/productivity";

const REJECT_VISIBLE_MS = 3000;

/** Hızlı Not açılınca ada sabitlenmiş genişletilmiş görünüme geçer. */
export function expandPinned(): void {
  const island = useIslandStore.getState();
  if (!(island.machine.mode === "expanded" && island.machine.pinned)) {
    island.send("click");
  }
}

export async function startProductivity(): Promise<Unlisten> {
  const p = () => useProductivityStore.getState();
  let rejectTimer: number | undefined;

  const unlisteners = await Promise.all([
    subscribe("shelf://items", (shelf) => {
      p().patch({ shelf });
    }),
    subscribe("shelf://drag", ({ active }) => {
      p().patch({ shelfDragActive: active });
      if (active) p().setTab("shelf");
    }),
    subscribe("shelf://rejected", ({ reason }) => {
      p().patch({ shelfRejected: reason });
      window.clearTimeout(rejectTimer);
      rejectTimer = window.setTimeout(() => {
        p().patch({ shelfRejected: null });
      }, REJECT_VISIBLE_MS);
    }),
    subscribe("clipboard://items", (clipboard) => {
      p().patch({ clipboard });
    }),
    subscribe("clipboard://skipped", ({ reason }) => {
      p().skipped(reason);
    }),
    subscribe("focus://state", (focus) => {
      p().patch({ focus });
    }),
    subscribe("focus://finished", (f) => {
      if (f.sound) playChime();
    }),
    subscribe("scratchpad://state", ({ open }) => {
      p().patch({ scratchpadOpen: open });
      if (open) {
        p().setTab("notes");
        expandPinned();
      } else if (p().tab === "notes") {
        useIslandStore.getState().send("dismiss");
      }
    }),
    subscribe("scratchpad://shortcut", (shortcut) => {
      p().patch({ shortcut });
    }),
    // Global pano kısayolu: Rust klavye odağını zaten adaya verdi; sekme açılır
    // ve arama kutusu odaklanır. Kapanırken sekme hâlâ panoysa ada küçülür.
    subscribe("clipboard://open", ({ open }) => {
      if (open) {
        p().setTab("clipboard");
        p().requestClipSearch();
        expandPinned();
      } else if (p().tab === "clipboard") {
        useIslandStore.getState().send("dismiss");
      }
    }),
  ]);

  const [shelf, clipboard, focus] = await Promise.all([
    commands.shelfList(),
    commands.clipboardList(),
    commands.focusState(),
  ]);
  p().patch({ shelf, clipboard, focus });

  return () => {
    window.clearTimeout(rejectTimer);
    for (const u of unlisteners) u();
  };
}
