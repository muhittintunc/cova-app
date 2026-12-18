/**
 * claude.ai Ayarlar > Kullanım sayfasında yüzdeleri ve sıfırlanma zamanlarını
 * okur (§9.5). Yalnızca o sayfadayken çalışır; sohbet içeriğine dokunmaz.
 *
 * Sayfa açık kaldığı hâlde seçiciler hiçbir pencere bulamazsa sessiz kalmaz:
 * kısa bir bekleme süresinden sonra Cova'ya `selector.miss` gider, böylece
 * `selectors.json` güncellemesi gerektiği arayüzde görünür.
 */
import {
  isUsagePage,
  loadSelectors,
  onPageChange,
  selectors,
  send,
} from "./content-shared";
import type { ExtMessage } from "./messages";
import { MissGate } from "./miss-gate";
import { readUsagePage } from "./parse";

const gate = new MissGate();
let recheck: number | null = null;

function clearRecheck(): void {
  if (recheck !== null) {
    window.clearTimeout(recheck);
    recheck = null;
  }
}

function read(): void {
  if (!isUsagePage()) {
    gate.leftPage();
    clearRecheck();
    return;
  }
  const r = readUsagePage(document.body, selectors(), Date.now());
  const decision = gate.observe(r.windows.length > 0, Date.now());
  if (decision.kind === "wait") {
    clearRecheck();
    recheck = window.setTimeout(() => {
      recheck = null;
      read();
    }, decision.afterMs + 50);
    return;
  }
  clearRecheck();
  if (decision.kind === "report") {
    send({
      kind: "miss",
      payload: {
        page: "usage_page",
        selectors_version: selectors().version,
        progress_found: r.diag.progressFound,
        percent_text_found: r.diag.percentTextFound,
      },
    });
    return;
  }
  send({
    kind: "usage",
    payload: {
      ...(r.plan ? { plan: r.plan } : {}),
      windows: r.windows,
      source: "usage_page",
      selectors_version: selectors().version,
    },
  });
}

const now = onPageChange(read, 1_000);
void loadSelectors().then(now);
// Sayfa açık kaldıkça geri sayım ilerlesin ve Cova okumayı bayat saymasın.
window.setInterval(read, 60_000);

chrome.runtime.onMessage.addListener((message: unknown) => {
  if ((message as ExtMessage | null)?.kind === "refresh") now();
  return false;
});
