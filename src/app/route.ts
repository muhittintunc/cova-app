/**
 * Hangi pencerenin çizileceği adresin hash'inden çıkar: ada `index.html`, Odak
 * Stüdyosu `index.html#/focus` (§26), Ayarlar Stüdyosu `index.html#/<bölüm>`.
 */
export type WindowKind = "island" | "focus" | "settings";

export function windowFor(hash: string): WindowKind {
  if (hash === "#/focus" || hash.startsWith("#/focus?")) return "focus";
  return hash.startsWith("#/") ? "settings" : "island";
}
