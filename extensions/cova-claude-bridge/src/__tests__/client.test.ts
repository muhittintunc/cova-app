import { beforeEach, describe, expect, it } from "vitest";
import {
  BACKOFF_MAX_MS,
  BACKOFF_MIN_MS,
  BridgeClient,
  PING_MS,
  backoffDelay,
  type ClientStatus,
  type SocketLike,
} from "../client";
import type { MissPayload, UsagePayload } from "../protocol";

interface Sent {
  type: string;
  body: Record<string, unknown>;
}

class FakeSocket implements SocketLike {
  sent: Sent[] = [];
  closed = false;
  onopen: (() => void) | null = null;
  onmessage: ((ev: { data: unknown }) => void) | null = null;
  onclose: (() => void) | null = null;
  onerror: (() => void) | null = null;
  constructor(readonly url: string) {}
  send(d: string) {
    this.sent.push(JSON.parse(d) as Sent);
  }
  close() {
    if (this.closed) return;
    this.closed = true;
    this.onclose?.();
  }
  /** Sunucudan bir çerçeve gelmiş gibi yapar. */
  recv(type: string, body: object = {}) {
    this.onmessage?.({ data: JSON.stringify({ v: 1, type, body }) });
  }
  types() {
    return this.sent.map((s) => s.type);
  }
}

/** Gerçek zamanlayıcı yerine elle ilerletilen saat. */
class Clock {
  now = 1_000_000;
  private seq = 0;
  timers = new Map<number, { at: number; fn: () => void }>();
  set = (fn: () => void, ms: number) => {
    this.seq += 1;
    this.timers.set(this.seq, { at: this.now + ms, fn });
    return this.seq;
  };
  clear = (id: number) => {
    this.timers.delete(id);
  };
  advance(ms: number) {
    const end = this.now + ms;
    for (;;) {
      const next = [...this.timers.entries()]
        .filter(([, t]) => t.at <= end)
        .sort((a, b) => a[1].at - b[1].at)[0];
      if (!next) break;
      this.timers.delete(next[0]);
      this.now = next[1].at;
      next[1].fn();
    }
    this.now = end;
  }
}

const flush = () => new Promise((r) => setTimeout(r, 0));

let clock: Clock;
let sockets: FakeSocket[];
let stored: string | null;
let statuses: ClientStatus[];
let refreshes: number;
/** Bu portlarda "Cova" dinliyor; diğerleri hemen kapanır. */
let listening: Set<number>;

function makeClient() {
  return new BridgeClient({
    createSocket: (url) => {
      const s = new FakeSocket(url);
      sockets.push(s);
      const port = Number(url.split(":").pop());
      queueMicrotask(() => {
        if (listening.has(port)) s.onopen?.();
        else s.close();
      });
      return s;
    },
    tokens: {
      load: () => Promise.resolve(stored),
      save: (t) => {
        stored = t;
        return Promise.resolve();
      },
    },
    setTimer: clock.set,
    clearTimer: clock.clear,
    now: () => clock.now,
    random: () => 0.5,
    extVersion: "0.1.0",
    browser: "chrome",
    onStatus: (s) => statuses.push(s),
    onRefreshRequest: () => {
      refreshes += 1;
    },
  });
}

const last = () => sockets[sockets.length - 1] as FakeSocket;
const state = () => statuses[statuses.length - 1]?.state;
const usage = (pct: number): UsagePayload => ({
  windows: [{ kind: "session", used_pct: pct }],
  source: "usage_page",
  selectors_version: "t",
});

const miss = (progress = 0): MissPayload => ({
  page: "usage_page",
  selectors_version: "t",
  progress_found: progress,
  percent_text_found: false,
});
const count = (ws: FakeSocket, type: string) =>
  ws.types().filter((t) => t === type).length;

beforeEach(() => {
  clock = new Clock();
  sockets = [];
  stored = null;
  statuses = [];
  refreshes = 0;
  listening = new Set([47633]);
});

describe("backoffDelay", () => {
  it("grows exponentially, is capped and jittered", () => {
    expect(backoffDelay(0, 0.5)).toBe(BACKOFF_MIN_MS);
    expect(backoffDelay(3, 0.5)).toBe(8 * BACKOFF_MIN_MS);
    expect(backoffDelay(20, 0.5)).toBe(BACKOFF_MAX_MS);
    expect(backoffDelay(0, 0)).toBe(BACKOFF_MIN_MS * 0.8);
    expect(backoffDelay(0, 1)).toBe(BACKOFF_MIN_MS * 1.2);
  });
});

describe("BridgeClient", () => {
  it("stays idle without a token", async () => {
    const c = makeClient();
    await c.start();
    expect(sockets).toHaveLength(0);
    expect(state()).toBe("unpaired");
  });

  it("scans ports, pairs, stores the token and sends usage", async () => {
    const c = makeClient();
    await c.start();
    c.pair("ABCD2345");
    await flush();
    expect(sockets.map((s) => s.url)).toEqual([
      "ws://127.0.0.1:47631",
      "ws://127.0.0.1:47632",
      "ws://127.0.0.1:47633",
    ]);
    const ws = last();
    expect(ws.sent[0]).toMatchObject({
      type: "pair",
      body: { code: "ABCD2345" },
    });
    ws.recv("pair.ok", { token: "tok" });
    await flush();
    expect(stored).toBe("tok");
    expect(statuses.at(-1)).toMatchObject({
      state: "connected",
      port: 47633,
      error: null,
    });

    c.setTab(true, true);
    c.setUsage(usage(40));
    clock.advance(1_000);
    expect(ws.types()).toContain("tab.state");
    expect(ws.types().filter((t) => t === "usage.update")).toHaveLength(1);

    // Aynı veri tekrar gönderilmez; değişen veri gönderilir.
    c.setUsage(usage(40));
    clock.advance(2_000);
    expect(ws.types().filter((t) => t === "usage.update")).toHaveLength(1);
    c.setUsage(usage(41));
    clock.advance(2_000);
    expect(ws.types().filter((t) => t === "usage.update")).toHaveLength(2);
  });

  it("says hello with a saved token and answers pings and refresh", async () => {
    stored = "tok";
    const c = makeClient();
    await c.start();
    await flush();
    const ws = last();
    expect(ws.sent[0]).toMatchObject({ type: "hello", body: { token: "tok" } });
    ws.recv("hello.ok");
    ws.recv("ping");
    ws.recv("refresh.request");
    await flush();
    expect(ws.types()).toContain("pong");
    expect(refreshes).toBe(1);
    expect(state()).toBe("connected");
  });

  it("keeps alive every 20 s and drops a silent server", async () => {
    stored = "tok";
    const c = makeClient();
    await c.start();
    await flush();
    const ws = last();
    ws.recv("hello.ok");
    await flush();
    clock.advance(PING_MS);
    expect(ws.types().filter((t) => t === "ping")).toHaveLength(1);
    ws.recv("pong");
    clock.advance(PING_MS * 2);
    expect(ws.types().filter((t) => t === "ping")).toHaveLength(3);
    expect(ws.closed).toBe(false);
    clock.advance(PING_MS);
    expect(ws.closed).toBe(true);
    expect(state()).toBe("offline");
    // Yeniden bağlanma geri çekilmeyle zamanlanır.
    const before = sockets.length;
    clock.advance(BACKOFF_MIN_MS * 1.2);
    await flush();
    expect(sockets.length).toBeGreaterThan(before);
  });

  it("forgets a token Cova rejected", async () => {
    stored = "old";
    const c = makeClient();
    await c.start();
    await flush();
    last().recv("error", { code: "bad_token" });
    await flush();
    expect(stored).toBeNull();
    expect(statuses.at(-1)).toMatchObject({
      state: "unpaired",
      error: "bad_token",
    });
  });

  it("drops a wrong pairing code and does not retry it", async () => {
    const c = makeClient();
    await c.start();
    c.pair("ABCD2345");
    await flush();
    last().recv("error", { code: "pair_wrong" });
    last().close();
    await flush();
    const n = sockets.length;
    clock.advance(BACKOFF_MAX_MS * 2);
    await flush();
    expect(sockets).toHaveLength(n);
    expect(statuses.at(-1)).toMatchObject({
      state: "unpaired",
      error: "pair_wrong",
    });
  });

  it("gives up pairing when Cova is not running", async () => {
    listening = new Set();
    const c = makeClient();
    await c.start();
    c.pair("ABCD2345");
    for (let i = 0; i < 5; i += 1) {
      await flush();
      clock.advance(BACKOFF_MAX_MS);
    }
    await flush();
    expect(statuses.at(-1)).toMatchObject({
      state: "unpaired",
      error: "cova_not_found",
    });
    const n = sockets.length;
    clock.advance(BACKOFF_MAX_MS * 3);
    await flush();
    expect(sockets).toHaveLength(n);
  });

  it("unpair clears the token and closes the socket", async () => {
    stored = "tok";
    const c = makeClient();
    await c.start();
    await flush();
    last().recv("hello.ok");
    await flush();
    await c.unpair();
    expect(stored).toBeNull();
    expect(last().closed).toBe(true);
    expect(state()).toBe("unpaired");
  });

  it("reports a selector miss once, again after reconnect, and drops it on a good read", async () => {
    stored = "tok";
    const c = makeClient();
    await c.start();
    await flush();
    let ws = last();
    ws.recv("hello.ok");
    await flush();

    c.setMiss(miss(2));
    clock.advance(1_000);
    expect(count(ws, "selector.miss")).toBe(1);
    expect(ws.sent.find((m) => m.type === "selector.miss")?.body).toMatchObject(
      {
        page: "usage_page",
        progress_found: 2,
      },
    );
    expect(statuses.at(-1)?.selectorMiss).toBe(true);

    // Aynı bilgi tekrar gönderilmez, farklısı gönderilir.
    c.setMiss(miss(2));
    clock.advance(2_000);
    expect(count(ws, "selector.miss")).toBe(1);
    c.setMiss(miss(3));
    clock.advance(2_000);
    expect(count(ws, "selector.miss")).toBe(2);

    // Bağlantı koparsa yeni bağlantıda bir kez daha gider.
    ws.close();
    clock.advance(BACKOFF_MAX_MS);
    await flush();
    ws = last();
    ws.recv("hello.ok");
    await flush();
    clock.advance(1_000);
    expect(count(ws, "selector.miss")).toBe(1);

    // Kullanım sayfasından iyi bir okuma eşleşmeme bilgisini düşürür.
    c.setUsage(usage(10));
    clock.advance(2_000);
    expect(statuses.at(-1)?.selectorMiss).toBe(false);
    expect(count(ws, "usage.update")).toBe(1);
    clock.advance(10_000);
    expect(count(ws, "selector.miss")).toBe(1);
  });

  it("keeps a miss when only a chat banner is read", async () => {
    stored = "tok";
    const c = makeClient();
    await c.start();
    await flush();
    last().recv("hello.ok");
    await flush();
    c.setMiss(miss());
    c.setUsage({ ...usage(50), source: "chat_banner" });
    clock.advance(1_000);
    expect(statuses.at(-1)?.selectorMiss).toBe(true);
  });
});
