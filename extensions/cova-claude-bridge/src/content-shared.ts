/** İçerik betiklerinin ortak parçaları. */
import selectorsJson from "../selectors.json";
import type { ExtMessage } from "./messages";
import type { Selectors } from "./parse";
import { ENABLED_KEY, pickSelectors, REMOTE_KEY } from "./remote-selectors";

/** Paketle gelen seçiciler. */
export const bundledSelectors = selectorsJson as Selectors;

let active: Selectors = bundledSelectors;

/** Şu an kullanılan seçiciler (paketteki ya da onaylı uzak güncelleme). */
export const selectors = (): Selectors => active;

/**
 * Kullanıcı uzak güncellemeyi açtıysa ve service worker imzası doğrulanmış
 * daha yeni bir dosya kaydettiyse onu kullanır; aksi hâlde paketteki dosya.
 */
export async function loadSelectors(): Promise<void> {
  try {
    const r = await chrome.storage.local.get([ENABLED_KEY, REMOTE_KEY]);
    active =
      r[ENABLED_KEY] === true
        ? pickSelectors(bundledSelectors, r[REMOTE_KEY])
        : bundledSelectors;
  } catch {
    active = bundledSelectors;
  }
}

export function send(msg: ExtMessage): void {
  chrome.runtime.sendMessage(msg).catch(() => {
    /* uzantı yeniden yüklendiyse bağlam geçersizdir; sessizce geç */
  });
}

export const isUsagePage = (): boolean =>
  new RegExp(active.usagePage.pathPattern).test(location.pathname);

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
