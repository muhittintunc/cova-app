/**
 * Ada durum makinesi. `cova-core/src/island.rs` içindeki `IslandMachine::apply` ile
 * birebir aynıdır; iki taraf `tests/fixtures/island-transitions.json` ile test edilir.
 */
import { create } from "zustand";
import type { CompactLayout } from "../ipc/bindings/CompactLayout";
import type { IslandEvent } from "../ipc/bindings/IslandEvent";
import type { IslandMachine } from "../ipc/bindings/IslandMachine";
import type { IslandMode } from "../ipc/bindings/IslandMode";
import type { IslandPlacement } from "../ipc/bindings/IslandPlacement";
import type { PointerState } from "../ipc/bindings/PointerState";
import { DEFAULT_PLACEMENT } from "../lib/motion";

export const initialMachine: IslandMachine = {
  mode: "idle",
  hasContent: false,
  pinned: false,
  dragActive: false,
};

const resting = (hasContent: boolean): IslandMode =>
  hasContent ? "compact" : "idle";

export function applyIslandEvent(
  m: IslandMachine,
  event: IslandEvent,
): IslandMachine {
  const next = { ...m };
  switch (event) {
    case "content_appeared":
      next.hasContent = true;
      if (next.mode === "idle") next.mode = "compact";
      break;
    case "content_cleared":
      next.hasContent = false;
      if (next.mode === "compact") next.mode = "idle";
      break;
    case "pointer_settled_inside":
      next.mode = "expanded";
      break;
    case "pointer_settled_outside":
      if (next.mode === "expanded" && !next.pinned && !next.dragActive) {
        next.mode = resting(next.hasContent);
      }
      break;
    case "click":
      if (next.mode === "expanded" && next.pinned) {
        next.pinned = false;
        next.mode = resting(next.hasContent);
      } else {
        next.pinned = true;
        next.mode = "expanded";
      }
      break;
    case "dismiss":
      next.pinned = false;
      next.dragActive = false;
      next.mode = resting(next.hasContent);
      break;
    case "drag_entered":
      next.dragActive = true;
      next.mode = "expanded";
      break;
    case "drag_left":
      next.dragActive = false;
      if (!next.pinned && next.mode === "expanded")
        next.mode = resting(next.hasContent);
      break;
  }
  return next;
}

export function layoutHasContent(l: CompactLayout): boolean {
  return (
    l.leading !== null ||
    l.trailing !== null ||
    l.privacy.mic ||
    l.privacy.camera ||
    l.notification !== null
  );
}

export const emptyLayout: CompactLayout = {
  leading: null,
  trailing: null,
  privacy: { mic: false, camera: false },
  notification: null,
};

interface IslandStore {
  machine: IslandMachine;
  layout: CompactLayout;
  pointer: PointerState;
  /** Rust'ın bildirdiği yerleşim: kenar, ağzın pencere içindeki x'i, sürükleniyor mu. */
  placement: IslandPlacement;
  send: (event: IslandEvent) => void;
  setLayout: (layout: CompactLayout) => void;
  setPointer: (pointer: PointerState) => void;
  setPlacement: (placement: IslandPlacement) => void;
}

export const useIslandStore = create<IslandStore>((set, get) => ({
  machine: initialMachine,
  layout: emptyLayout,
  pointer: { inside: false, dragHover: false, gaze: null },
  placement: DEFAULT_PLACEMENT,
  send: (event) => {
    set({ machine: applyIslandEvent(get().machine, event) });
  },
  setLayout: (layout) => {
    const had = get().machine.hasContent;
    const has = layoutHasContent(layout);
    set({ layout });
    if (has !== had) get().send(has ? "content_appeared" : "content_cleared");
  },
  setPointer: (pointer) => {
    const prev = get().pointer;
    set({ pointer });
    if (pointer.dragHover !== prev.dragHover) {
      get().send(pointer.dragHover ? "drag_entered" : "drag_left");
    }
  },
  setPlacement: (placement) => {
    set({ placement });
  },
}));
