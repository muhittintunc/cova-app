/**
 * Service worker (§9.5): Cova ile WebSocket bağlantısını tutar, içerik
 * betiklerinden gelen okumaları iletir. Veri yalnızca 127.0.0.1'e gider.
 */
import { BridgeClient, type ClientStatus, type SocketLike } from "./client";
import { type ExtMessage, type StatusReply, isExtMessage } from "./messages";
import { normalizeCode, type MissPayload, type UsagePayload } from "./protocol";

const TOKEN_KEY = "covaToken";
const USAGE_URL = "https://claude.ai/settings/usage";

/** Açık claude.ai sekmeleri ve odak durumları. */
const tabs = new Map<number, { visible: boolean; focused: boolean }>();
let lastUsage: UsagePayload | null = null;
let lastMiss: MissPayload | null = null;
let status: ClientStatus | null = null;

/** Tarayıcının WebSocket'ini istemcinin beklediği sade arayüze uyarlar. */
function wrapSocket(ws: WebSocket): SocketLike {
  const s: SocketLike = {
    send: (d) => {
      ws.send(d);
    },
    close: () => {
      ws.close();
    },
    onopen: null,
    onmessage: null,
    onclose: null,
    onerror: null,
  };
  ws.onopen = () => s.onopen?.();
  ws.onmessage = (ev: MessageEvent<unknown>) =>
    s.onmessage?.({ data: ev.data });
  ws.onclose = () => s.onclose?.();
  ws.onerror = () => s.onerror?.();
  return s;
}

const browser: "chrome" | "edge" = navigator.userAgent.includes("Edg/")
  ? "edge"
  : "chrome";

const client = new BridgeClient({
  createSocket: (url) => wrapSocket(new WebSocket(url)),
  tokens: {
    load: async () => {
      const r = await chrome.storage.local.get([TOKEN_KEY]);
      const t = r[TOKEN_KEY];
      return typeof t === "string" && t.length > 0 ? t : null;
    },
    save: async (token) => {
      if (token === null) await chrome.storage.local.remove([TOKEN_KEY]);
      else await chrome.storage.local.set({ [TOKEN_KEY]: token });
    },
  },
  setTimer: (fn, ms) => self.setTimeout(fn, ms),
  clearTimer: (id) => {
    self.clearTimeout(id);
  },
  now: () => Date.now(),
  random: () => Math.random(),
  extVersion: chrome.runtime.getManifest().version,
  browser,
  onStatus: (s) => {
    status = s;
  },
  onRefreshRequest: () => {
    void requestRefresh();
  },
});

async function requestRefresh(): Promise<void> {
  const open = await chrome.tabs.query({ url: "https://claude.ai/*" });
  for (const t of open) {
    if (t.id !== undefined)
      chrome.tabs
        .sendMessage(t.id, { kind: "refresh" } satisfies ExtMessage)
        .catch(() => {
          /* sekme hazır değil; bir sonraki okumada gelir */
        });
  }
}

function publishTabs(): void {
  const list = [...tabs.values()];
  client.setTab(
    list.some((t) => t.visible),
    list.some((t) => t.visible && t.focused),
  );
}

function handle(
  msg: ExtMessage,
  tabId: number | undefined,
  reply: (r?: unknown) => void,
): boolean {
  switch (msg.kind) {
    case "usage":
      lastUsage = msg.payload;
      if (msg.payload.source === "usage_page") lastMiss = null;
      client.setUsage(msg.payload);
      return false;
    case "miss":
      lastMiss = msg.payload;
      client.setMiss(msg.payload);
      return false;
    case "tab":
      if (tabId !== undefined) {
        tabs.set(tabId, { visible: msg.visible, focused: msg.focused });
        publishTabs();
      }
      return false;
    case "status": {
      const r: StatusReply = {
        status: status ?? client.getStatus(),
        claudeTabs: tabs.size,
        lastUsage,
        lastMiss,
      };
      reply(r);
      return false;
    }
    case "pair": {
      const code = normalizeCode(msg.code);
      if (code === null) {
        reply({ ok: false });
        return false;
      }
      client.pair(code);
      reply({ ok: true });
      return false;
    }
    case "unpair":
      void client.unpair().then(() => {
        reply({ ok: true });
      });
      return true;
    case "openUsage":
      void chrome.tabs.create({ url: USAGE_URL });
      return false;
    case "refresh":
      return false;
  }
}

chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (!isExtMessage(message)) return false;
  return handle(message, sender.tab?.id, sendResponse);
});

chrome.tabs.onRemoved.addListener((tabId) => {
  if (tabs.delete(tabId)) publishTabs();
});

// MV3 service worker boşta kapanabilir; alarm onu uyandırıp bağlantıyı tazeler.
void chrome.alarms.create("cova-keepalive", { periodInMinutes: 0.5 });
chrome.alarms.onAlarm.addListener((a) => {
  if (a.name === "cova-keepalive") client.ensureConnected();
});

void client.start();
