/**
 * Hareket sabitleri (ARCHITECTURE.md §9.2). Boyutlar mantıksal pikseldir ve
 * `src-tauri/src/window.rs` içindeki pencere boyutuyla uyumludur.
 */
import type { Transition } from "motion/react";
import type { IslandMode } from "../ipc/bindings/IslandMode";

export const WINDOW_WIDTH = 760;
/** Kapsülün pencerenin üst kenarına uzaklığı (gölge payı). */
export const TOP_OFFSET = 8;

export interface Shape {
  width: number;
  height: number;
  radius: number;
}

export const SHAPES: Record<IslandMode, Shape> = {
  idle: { width: 176, height: 32, radius: 16 },
  compact: { width: 300, height: 38, radius: 19 },
  expanded: { width: 560, height: 268, radius: 30 },
};

/** Bildirim kapsülü compact'tan biraz geniştir. */
export const NOTIFICATION_SHAPE: Shape = { width: 340, height: 44, radius: 22 };

/** Büyürken biraz esnek, küçülürken daha sıkı yay. */
export const SPRING_GROW: Transition = {
  type: "spring",
  stiffness: 420,
  damping: 32,
  mass: 0.9,
};
export const SPRING_SHRINK: Transition = {
  type: "spring",
  stiffness: 520,
  damping: 42,
  mass: 0.9,
};
export const FADE: Transition = { duration: 0.16, ease: [0.2, 0, 0, 1] };

/** İmleç gecikmeleri (ms). */
export const HOVER_IN_MS = 150;
export const HOVER_OUT_MS = 400;

/** Genişlik ölçeği ayarının sınırları (`cova-core` ile aynı). */
export const SCALE_MIN = 0.8;
export const SCALE_MAX = 1.4;

export function clampScale(scale: number | undefined): number {
  if (scale === undefined || !Number.isFinite(scale)) return 1;
  return Math.min(SCALE_MAX, Math.max(SCALE_MIN, scale));
}

/** Pencerenin mantıksal genişliği; `window.rs::window_size` ile aynı kural. */
export function windowWidthFor(scale: number): number {
  return WINDOW_WIDTH * Math.max(1, clampScale(scale));
}

/** Ölçeklenmiş adanın pencere içindeki dikdörtgeni (tıklama bölgesi). */
export function hitRegion(shape: Shape, scale: number) {
  const s = clampScale(scale);
  const width = shape.width * s;
  return {
    x: (windowWidthFor(s) - width) / 2,
    y: TOP_OFFSET * s,
    width,
    height: shape.height * s,
  };
}

export function shapeFor(mode: IslandMode, notification: boolean): Shape {
  if (notification && mode !== "expanded") return NOTIFICATION_SHAPE;
  return SHAPES[mode];
}
