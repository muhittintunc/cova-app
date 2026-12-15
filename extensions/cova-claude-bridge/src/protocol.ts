/**
 * Cova köprü protokolü v1 (ARCHITECTURE.md §9.4). Rust tarafı:
 * `crates/cova-core/src/bridge/protocol.rs`. Alan adları ikisinde aynı olmalı.
 */

export const PROTOCOL_VERSION = 1;
/** Cova yalnızca 127.0.0.1 üzerinde bu portlardan birini dinler (§9.2). */
export const PORTS = [47631, 47632, 47633, 47634, 47635] as const;
export const HOST = "127.0.0.1";
/** Eşleştirme kodu: 8 karakter, karışan harfler yok (Rust: `CODE_ALPHABET`). */
export const CODE_LEN = 8;
const CODE_RE = /^[ABCDEFGHJKLMNPQRSTUVWXYZ23456789]{8}$/;

export type WindowKind = "session" | "weekly" | "weekly_model";

export interface UsageWindow {
  kind: WindowKind;
  label?: string;
  used_pct: number;
  /** RFC 3339 (UTC). */
  resets_at?: string;
}

export interface UsagePayload {
  plan?: string;
  windows: UsageWindow[];
  source: "usage_page" | "chat_banner";
  selectors_version: string;
}

/** Kullanım sayfasında seçiciler eşleşmediğinde Cova'ya giden durum. */
export interface MissPayload {
  page: "usage_page";
  selectors_version: string;
  progress_found: number;
  percent_text_found: boolean;
}

export type ServerMessage =
  | { type: "pair.ok"; id?: string; token: string }
  | { type: "hello.ok"; id?: string }
  | { type: "refresh.request" }
  | { type: "ping" }
  | { type: "pong" }
  | { type: "error"; id?: string; code: string; message: string };

let seq = 0;

/** Bir zarf oluşturur. Belirteç asla URL'de değil, yalnızca gövdede gider (§9.3). */
export function envelope(
  type: string,
  body: object,
  now: number = Date.now(),
): string {
  seq += 1;
  return JSON.stringify({
    v: PROTOCOL_VERSION,
    type,
    id: `x${String(seq)}`,
    ts: new Date(now).toISOString(),
    body,
  });
}

const isObj = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

/** Cova'dan gelen bir çerçeveyi çözer; tanınmayanlar `null` döner. */
export function parseServer(text: string): ServerMessage | null {
  let v: unknown;
  try {
    v = JSON.parse(text);
  } catch {
    return null;
  }
  if (!isObj(v) || v.v !== PROTOCOL_VERSION || typeof v.type !== "string")
    return null;
  const body = isObj(v.body) ? v.body : {};
  const id = typeof v.id === "string" ? v.id : undefined;
  switch (v.type) {
    case "pair.ok":
      return typeof body.token === "string" && body.token.length > 0
        ? { type: "pair.ok", id, token: body.token }
        : null;
    case "hello.ok":
      return { type: "hello.ok", id };
    case "refresh.request":
    case "ping":
    case "pong":
      return { type: v.type };
    case "error":
      return {
        type: "error",
        id,
        code: typeof body.code === "string" ? body.code : "unknown",
        message: typeof body.message === "string" ? body.message : "",
      };
    default:
      return null;
  }
}

/** Kullanıcının yazdığı kodu düzeltir: boşluk/tire atılır, büyük harfe çevrilir. */
export function normalizeCode(input: string): string | null {
  const c = input.replace(/[\s-]/g, "").toUpperCase();
  return CODE_RE.test(c) ? c : null;
}

/** İki yükün Cova açısından aynı olup olmadığı (gereksiz gönderimi önler). */
export function samePayload(a: UsagePayload | null, b: UsagePayload): boolean {
  return a !== null && JSON.stringify(a) === JSON.stringify(b);
}
