/**
 * Cova'ya bağlanan WebSocket istemcisi (§9.3, §9.5). Chrome'dan bağımsızdır:
 * soket, depolama ve zamanlayıcılar dışarıdan verilir, böylece test edilebilir.
 *
 * - Belirteç veya bekleyen eşleştirme kodu yoksa hiç bağlanmaz (Cova 3 sn içinde
 *   `pair`/`hello` bekler; boş bağlantılar döngüye girmesin).
 * - 47631–47635 portlarını sırayla dener; hepsi kapalıysa üstel geri çekilme.
 * - Bağlıyken 20 sn'de bir `ping` (MV3 service worker'ı canlı tutar).
 * - Kullanım yükü değişmedikçe yeniden gönderilmez; en az 1 sn arayla gider.
 * - Seçici eşleşmemesi (`selector.miss`) her farklı içerik için bir kez,
 *   yeniden bağlanınca bir kez daha gider; kullanım sayfasından iyi bir okuma
 *   gelince bekleyen eşleşmeme bilgisi düşer.
 */
import {
  HOST,
  type MissPayload,
  PORTS,
  type ServerMessage,
  type UsagePayload,
  envelope,
  parseServer,
  samePayload,
} from "./protocol";

export const PING_MS = 20_000;
export const BACKOFF_MIN_MS = 1_000;
export const BACKOFF_MAX_MS = 60_000;
/** Değişmese de bu kadar sürede bir son okuma yeniden gönderilir (bayatlamasın). */
export const RESEND_MS = 5 * 60_000;
const MIN_SEND_GAP_MS = 1_000;

export interface SocketLike {
  send(data: string): void;
  close(): void;
  onopen: (() => void) | null;
  onmessage: ((ev: { data: unknown }) => void) | null;
  onclose: (() => void) | null;
  onerror: (() => void) | null;
}

export interface TokenStore {
  load(): Promise<string | null>;
  save(token: string | null): Promise<void>;
}

export type ClientState =
  | "unpaired"
  | "pairing"
  | "connecting"
  | "connected"
  | "offline";

export interface ClientStatus {
  state: ClientState;
  port: number | null;
  /** Kullanıcıya gösterilecek son hata kodu (ör. `pair_wrong`). */
  error: string | null;
  lastSentMs: number | null;
  /** Kullanım sayfasında seçiciler eşleşmedi ve henüz iyi bir okuma gelmedi. */
  selectorMiss: boolean;
}

export interface ClientDeps {
  createSocket: (url: string) => SocketLike;
  tokens: TokenStore;
  setTimer: (fn: () => void, ms: number) => number;
  clearTimer: (id: number) => void;
  now: () => number;
  random: () => number;
  extVersion: string;
  browser: "chrome" | "edge";
  onStatus: (s: ClientStatus) => void;
  onRefreshRequest: () => void;
}

/** n. denemeden sonra beklenecek süre (±%20 sapma ile). */
export function backoffDelay(attempt: number, random: number): number {
  const base = Math.min(BACKOFF_MAX_MS, BACKOFF_MIN_MS * 2 ** attempt);
  return Math.round(base * (0.8 + 0.4 * random));
}

export class BridgeClient {
  private socket: SocketLike | null = null;
  private token: string | null = null;
  private pendingCode: string | null = null;
  private portIndex = 0;
  private attempt = 0;
  private authed = false;
  private retryTimer: number | null = null;
  private pingTimer: number | null = null;
  private sendTimer: number | null = null;
  private missedPongs = 0;
  private usage: UsagePayload | null = null;
  private sentUsage: UsagePayload | null = null;
  private sentUsageAt = 0;
  private tab: { open: boolean; focused: boolean } = {
    open: false,
    focused: false,
  };
  private sentTab: string | null = null;
  private miss: MissPayload | null = null;
  private sentMiss: string | null = null;
  private status: ClientStatus = {
    state: "unpaired",
    port: null,
    error: null,
    lastSentMs: null,
    selectorMiss: false,
  };

  constructor(private readonly deps: ClientDeps) {}

  getStatus(): ClientStatus {
    return { ...this.status };
  }

  /** Kayıtlı belirteci yükler ve varsa bağlanır. */
  async start(): Promise<void> {
    this.token = await this.deps.tokens.load();
    this.setStatus({ state: this.token ? "connecting" : "unpaired" });
    if (this.token) this.connect();
  }

  /** Bağlı değilse ve bir neden varsa hemen bağlanmayı dener (alarm için). */
  ensureConnected(): void {
    if (this.socket || this.retryTimer !== null) return;
    if (this.token || this.pendingCode) this.connect();
  }

  /** Cova'da gösterilen kodla eşleşir. Var olan bağlantı kapatılır. */
  pair(code: string): void {
    this.pendingCode = code;
    this.closeSocket();
    this.clearRetry();
    this.attempt = 0;
    this.portIndex = 0;
    this.setStatus({ state: "pairing", error: null });
    this.connect();
  }

  /** Belirteci siler ve bağlantıyı kapatır. */
  async unpair(): Promise<void> {
    this.token = null;
    this.pendingCode = null;
    await this.deps.tokens.save(null);
    this.closeSocket();
    this.clearRetry();
    this.miss = null;
    this.sentMiss = null;
    this.setStatus({
      state: "unpaired",
      port: null,
      error: null,
      selectorMiss: false,
    });
  }

  setUsage(payload: UsagePayload): void {
    this.usage = payload;
    if (payload.source === "usage_page" && this.miss) {
      this.miss = null;
      this.sentMiss = null;
      this.setStatus({ selectorMiss: false });
    }
    this.flushSoon();
  }

  /** Kullanım sayfasında seçiciler hiçbir şey bulamadı (Cova'da uyarı olur). */
  setMiss(payload: MissPayload): void {
    this.miss = payload;
    this.setStatus({ selectorMiss: true });
    this.flushSoon();
  }

  setTab(open: boolean, focused: boolean): void {
    this.tab = { open, focused };
    this.flushSoon();
  }

  // --- bağlantı ---

  private connect(): void {
    const port = PORTS[this.portIndex] ?? PORTS[0];
    this.setStatus({
      state: this.pendingCode ? "pairing" : "connecting",
      port: null,
    });
    let opened = false;
    let ws: SocketLike;
    try {
      ws = this.deps.createSocket(`ws://${HOST}:${String(port)}`);
    } catch {
      this.nextPort();
      return;
    }
    this.socket = ws;
    ws.onopen = () => {
      opened = true;
      this.missedPongs = 0;
      // İlk mesaj 3 sn içinde gitmeli (§9.3 madde 4).
      if (this.pendingCode) {
        ws.send(
          envelope("pair", {
            code: this.pendingCode,
            ext_version: this.deps.extVersion,
            browser: this.deps.browser,
          }),
        );
      } else if (this.token) {
        ws.send(
          envelope("hello", {
            token: this.token,
            ext_version: this.deps.extVersion,
          }),
        );
      } else {
        ws.close();
      }
    };
    ws.onmessage = (ev) => {
      if (typeof ev.data !== "string") return;
      const msg = parseServer(ev.data);
      if (msg) void this.onMessage(ws, msg, port);
    };
    ws.onerror = () => {
      /* onclose ardından gelir */
    };
    ws.onclose = () => {
      if (this.socket !== ws) return;
      this.socket = null;
      this.stopPing();
      const wasAuthed = this.authed;
      this.authed = false;
      this.sentTab = null;
      this.sentMiss = null;
      if (!opened) {
        this.nextPort();
        return;
      }
      if (wasAuthed) {
        // Kurulu bağlantı koptu: aynı porttan, hızlıca yeniden dene.
        this.attempt = 0;
      }
      this.scheduleRetry();
    };
  }

  private nextPort(): void {
    this.portIndex += 1;
    if (this.portIndex < PORTS.length) {
      this.connect();
      return;
    }
    this.portIndex = 0;
    this.scheduleRetry();
  }

  private scheduleRetry(): void {
    if (!this.token && !this.pendingCode) {
      this.setStatus({ state: "unpaired", port: null });
      return;
    }
    if (this.pendingCode && this.attempt >= 2) {
      // Eşleştirme sırasında Cova bulunamıyorsa sonsuza dek denemeyiz.
      this.pendingCode = null;
      this.setStatus({
        state: this.token ? "offline" : "unpaired",
        port: null,
        error: "cova_not_found",
      });
      if (!this.token) return;
    } else {
      this.setStatus({ state: "offline", port: null });
    }
    this.clearRetry();
    const delay = backoffDelay(this.attempt, this.deps.random());
    this.attempt += 1;
    this.retryTimer = this.deps.setTimer(() => {
      this.retryTimer = null;
      this.connect();
    }, delay);
  }

  private async onMessage(ws: SocketLike, msg: ServerMessage, port: number) {
    switch (msg.type) {
      case "pair.ok":
        this.token = msg.token;
        this.pendingCode = null;
        await this.deps.tokens.save(msg.token);
        this.onAuthed(port);
        return;
      case "hello.ok":
        this.onAuthed(port);
        return;
      case "ping":
        ws.send(envelope("pong", {}));
        return;
      case "pong":
        this.missedPongs = 0;
        return;
      case "refresh.request":
        this.deps.onRefreshRequest();
        return;
      case "error":
        await this.onError(msg.code);
        return;
    }
  }

  private async onError(code: string) {
    switch (code) {
      case "bad_token":
        // Cova'da eşleştirme kaldırılmış: belirteç artık işe yaramaz.
        this.token = null;
        await this.deps.tokens.save(null);
        this.setStatus({ state: "unpaired", error: code });
        return;
      case "pair_wrong":
      case "pair_expired":
      case "pair_locked":
      case "not_pairing":
        this.pendingCode = null;
        this.setStatus({
          state: this.token ? "offline" : "unpaired",
          error: code,
        });
        return;
      default:
        this.setStatus({ error: code });
    }
  }

  private onAuthed(port: number): void {
    this.authed = true;
    this.attempt = 0;
    this.sentUsage = null;
    this.sentTab = null;
    this.sentMiss = null;
    this.setStatus({ state: "connected", port, error: null });
    this.startPing();
    this.flush();
  }

  // --- gönderim ---

  private flushSoon(): void {
    if (!this.authed || this.sendTimer !== null) return;
    const wait = Math.max(
      0,
      this.sentUsageAt + MIN_SEND_GAP_MS - this.deps.now(),
    );
    this.sendTimer = this.deps.setTimer(() => {
      this.sendTimer = null;
      this.flush();
    }, wait);
  }

  private flush(): void {
    const ws = this.socket;
    if (!ws || !this.authed) return;
    const tabKey = `${String(this.tab.open)}:${String(this.tab.focused)}`;
    if (tabKey !== this.sentTab) {
      ws.send(
        envelope("tab.state", {
          claude_tab_open: this.tab.open,
          focused: this.tab.focused,
        }),
      );
      this.sentTab = tabKey;
    }
    const now = this.deps.now();
    if (this.miss) {
      const key = JSON.stringify(this.miss);
      if (key !== this.sentMiss) {
        ws.send(envelope("selector.miss", this.miss, now));
        this.sentMiss = key;
      }
    }
    if (
      this.usage &&
      (!samePayload(this.sentUsage, this.usage) ||
        now - this.sentUsageAt >= RESEND_MS)
    ) {
      ws.send(envelope("usage.update", this.usage, now));
      this.sentUsage = this.usage;
      this.sentUsageAt = now;
      this.setStatus({ lastSentMs: now });
    }
  }

  private startPing(): void {
    this.stopPing();
    const tick = () => {
      const ws = this.socket;
      if (!ws || !this.authed) return;
      if (this.missedPongs >= 2) {
        // Cova yanıt vermiyor: bağlantıyı kapat, yeniden bağlanılsın.
        ws.close();
        return;
      }
      this.missedPongs += 1;
      ws.send(envelope("ping", {}));
      this.flush();
      this.pingTimer = this.deps.setTimer(tick, PING_MS);
    };
    this.pingTimer = this.deps.setTimer(tick, PING_MS);
  }

  private stopPing(): void {
    if (this.pingTimer !== null) this.deps.clearTimer(this.pingTimer);
    this.pingTimer = null;
    if (this.sendTimer !== null) this.deps.clearTimer(this.sendTimer);
    this.sendTimer = null;
  }

  private clearRetry(): void {
    if (this.retryTimer !== null) this.deps.clearTimer(this.retryTimer);
    this.retryTimer = null;
  }

  private closeSocket(): void {
    const ws = this.socket;
    this.socket = null;
    this.authed = false;
    this.stopPing();
    if (ws) {
      ws.onclose = null;
      ws.close();
    }
  }

  private setStatus(p: Partial<ClientStatus>): void {
    this.status = { ...this.status, ...p };
    this.deps.onStatus(this.getStatus());
  }
}
