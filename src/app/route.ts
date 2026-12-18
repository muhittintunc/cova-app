/**
 * Hangi pencerenin çizileceği adresin hash'inden çıkar: ada `index.html`, Odak
 * Stüdyosu `index.html#/focus` (§26), AI Kullanım Paneli `index.html#/ai-stats`
 * (Aşama 2), Ayarlar Stüdyosu `index.html#/<bölüm>`.
 */
export type WindowKind = "island" | "focus" | "ai-stats" | "settings";

export function windowFor(hash: string): WindowKind {
  if (hash === "#/focus" || hash.startsWith("#/focus?")) return "focus";
  if (hash === "#/ai-stats" || hash.startsWith("#/ai-stats?")) return "ai-stats";
  return hash.startsWith("#/") ? "settings" : "island";
}
