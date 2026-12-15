/** İçerik betiklerinin ortak parçaları. */
import selectorsJson from "../selectors.json";
import type { ExtMessage } from "./messages";
import type { Selectors } from "./parse";

export const selectors = selectorsJson as Selectors;

export function send(msg: ExtMessage): void {
  chrome.runtime.sendMessage(msg).catch(() => {
    /* uzantı yeniden yüklendiyse bağlam geçersizdir; sessizce geç */
  });
}

export const isUsagePage = (): boolean =>
  new RegExp(selectors.usagePage.pathPattern).test(location.pathname);

/**
 * Sayfa değişince (SPA gezinmesi dahil) `fn`'i en fazla `ms` aralıkla çağırır.
 * Dönen fonksiyon zamanlayıcıyı hemen tetikler.
 */
export function onPageChange(fn: () => void, ms: number): () => void {
  let timer: number | null = null;
  const schedule = () => {
    if (timer !== null) return;
    timer = window.setTimeout(() => {
      timer = null;
      fn();
    }, ms);
  };
  new MutationObserver(schedule).observe(document.documentElement, {
    childList: true,
    subtree: true,
    characterData: true,
  });
  window.addEventListener("popstate", schedule);
  return () => {
    if (timer !== null) window.clearTimeout(timer);
    timer = null;
    fn();
  };
}
