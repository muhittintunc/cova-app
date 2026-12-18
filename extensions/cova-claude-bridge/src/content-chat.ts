/**
 * Sohbet sayfalarında limit uyarısı afişlerini algılar ve sekmenin açık/odakta
 * olduğunu bildirir (§9.5). Mesaj içeriği okunmaz; yalnızca uyarı öğeleri taranır.
 */
import {
  isUsagePage,
  loadSelectors,
  onPageChange,
  selectors,
  send,
} from "./content-shared";
import type { ExtMessage } from "./messages";
import { readChatBanner } from "./parse";

function reportTab(): void {
  send({
    kind: "tab",
    visible: document.visibilityState === "visible",
    focused: document.hasFocus(),
  });
}

function read(): void {
  if (isUsagePage()) return;
  const windows = readChatBanner(document.body, selectors());
  if (windows.length === 0) return;
  send({
    kind: "usage",
    payload: {
      windows,
      source: "chat_banner",
      selectors_version: selectors().version,
    },
  });
}

const now = onPageChange(read, 2_000);
void loadSelectors().then(now);
reportTab();
document.addEventListener("visibilitychange", reportTab);
window.addEventListener("focus", reportTab);
window.addEventListener("blur", reportTab);

chrome.runtime.onMessage.addListener((message: unknown) => {
  if ((message as ExtMessage | null)?.kind === "refresh") now();
  return false;
});
