/**
 * Tema motoru (ARCHITECTURE.md §9.3). Temalar CSS değişkenleriyle tanımlanır
 * (`styles.css`); burası kök öğeye doğru `data-theme` değerini ve albüm renklerini yazar.
 */
import type { MediaSnapshot } from "../ipc/bindings/MediaSnapshot";
import type { ThemeId } from "../ipc/bindings/ThemeId";

export const THEMES: readonly ThemeId[] = [
  "obsidian_dark",
  "frosted_glass",
  "pure_oled",
  "dynamic_album_tint",
];

/** Medya yokken Albüm Rengi temasının kullandığı nötr renkler. */
const FALLBACK_TINT = { primary: "#6D5DFC", secondary: "#2DD4BF" };

const HEX = /^#[0-9a-fA-F]{6}$/;

/** Paletten güvenli renk çifti üretir; bozuk değerlerde yedek renge döner. */
export function tintFrom(media: MediaSnapshot | null): {
  primary: string;
  secondary: string;
} {
  const p = media?.palette;
  if (p && HEX.test(p.primary) && HEX.test(p.secondary)) {
    return { primary: p.primary, secondary: p.secondary };
  }
  return FALLBACK_TINT;
}

export function applyTheme(
  root: HTMLElement,
  theme: ThemeId,
  media: MediaSnapshot | null,
  reducedMotion: boolean,
): void {
  root.dataset.theme = theme;
  root.dataset.reducedMotion = reducedMotion ? "true" : "false";
  const tint = tintFrom(media);
  root.style.setProperty("--tint-a", tint.primary);
  root.style.setProperty("--tint-b", tint.secondary);
}
