/** Faz 4 üretkenlik modüllerinin arayüz durumu. Kaynak Rust'tır; burası yalnızca yansıtır. */
import { create } from "zustand";
import type { ClipboardView } from "../ipc/bindings/ClipboardView";
import type { FocusState } from "../ipc/bindings/FocusState";
import type { ShelfItem } from "../ipc/bindings/ShelfItem";
import type { SkipReason } from "../ipc/bindings/SkipReason";

export type ExpandedTab =
  | "assistant"
  | "apps"
  | "media"
  | "ai"
  | "system"
  | "shelf"
  | "clipboard"
  | "notes";

export interface ProductivityState {
  shelf: ShelfItem[];
  /** OLE bırakma hedefine desteklenen içerik geldi (vurgu için). */
  shelfDragActive: boolean;
  /** Son reddedilen bırakmanın nedeni; kısa süre gösterilir. */
  shelfRejected: string | null;
  clipboard: ClipboardView;
  /** Son atlanan kopyalamanın nedeni (içerik asla gelmez). */
  clipSkipped: { reason: SkipReason; seq: number } | null;
  focus: FocusState;
  scratchpadOpen: boolean;
  shortcut: { shortcut: string; registered: boolean } | null;
  /** Genişletilmiş görünümün sekmesi; olaylar (bırakma, Hızlı Not) değiştirebilir. */
  tab: ExpandedTab;
  /** Pano arama kutusunu odaklama isteği; her istekte artar. */
  clipSearchRequest: number;
}

interface Actions {
  patch: (p: Partial<ProductivityState>) => void;
  setTab: (tab: ExpandedTab) => void;
  skipped: (reason: SkipReason) => void;
  requestClipSearch: () => void;
}

export const idleFocus: FocusState = {
  phase: "idle",
  paused: false,
  preset: "classic",
  totalMs: 0,
  remainingMs: 0,
  completedFocus: 0,
};

export const initialProductivity: ProductivityState = {
  shelf: [],
  shelfDragActive: false,
  shelfRejected: null,
  clipboard: {
    items: [],
    pinsPersisted: false,
    enabled: true,
    limit: null,
    canPin: true,
  },
  clipSkipped: null,
  focus: idleFocus,
  scratchpadOpen: false,
  shortcut: null,
  // Ada açılınca önce günün özeti (Asistan) görünür.
  tab: "assistant",
  clipSearchRequest: 0,
};

export const useProductivityStore = create<ProductivityState & Actions>(
  (set) => ({
    ...initialProductivity,
    patch: (p) => {
      set(p);
    },
    setTab: (tab) => {
      set({ tab });
    },
    requestClipSearch: () => {
      set((s) => ({ clipSearchRequest: s.clipSearchRequest + 1 }));
    },
    skipped: (reason) => {
      set((s) => ({
        clipSkipped: { reason, seq: (s.clipSkipped?.seq ?? 0) + 1 },
      }));
    },
  }),
);

/** Odak ilerlemesi 0..1 (geçen süre / toplam). Boştayken 0. */
export function focusProgress(f: FocusState): number {
  if (f.phase === "idle" || f.totalMs <= 0) return 0;
  return Math.min(1, Math.max(0, 1 - f.remainingMs / f.totalMs));
}
