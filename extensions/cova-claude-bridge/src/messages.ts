/** Uzantı içi mesajlar (içerik betikleri / açılır pencere ↔ service worker). */
import type { ClientStatus } from "./client";
import type { MissPayload, UsagePayload } from "./protocol";

export type ExtMessage =
  | { kind: "usage"; payload: UsagePayload }
  /** İçerik betiği: kullanım sayfası açık ama seçiciler hiçbir şey bulamadı. */
  | { kind: "miss"; payload: MissPayload }
  | { kind: "tab"; visible: boolean; focused: boolean }
  | { kind: "status" }
  | { kind: "pair"; code: string }
  | { kind: "unpair" }
  | { kind: "openUsage" }
  /** Açılır pencere: uzak seçici güncellemesinin durumu. */
  | { kind: "remoteStatus" }
  /** Açılır pencere: kullanıcı uzak güncellemeyi açtı ya da kapattı. */
  | { kind: "remoteSet"; enabled: boolean }
  /** Service worker → içerik betiği: Cova yenileme istedi. */
  | { kind: "refresh" };

/** Uzak seçici güncellemesinin açılır pencerede gösterilen durumu. */
export interface RemoteStatus {
  /** Derlemede adres ve anahtar verildi mi; yoksa seçenek gösterilmez. */
  configured: boolean;
  enabled: boolean;
  /** Kullanılan seçici dosyasının sürümü. */
  activeVersion: string;
  /** Son denetimin sonucu (`updated`, `not_newer`, `bad_signature`…). */
  lastResult: string | null;
  checkedAtMs: number | null;
}

export interface StatusReply {
  status: ClientStatus;
  claudeTabs: number;
  lastUsage: UsagePayload | null;
  /** Son seçici eşleşmeme bilgisi; iyi bir okuma gelince temizlenir. */
  lastMiss: MissPayload | null;
}

const KINDS = new Set([
  "usage",
  "miss",
  "tab",
  "status",
  "pair",
  "unpair",
  "openUsage",
  "remoteStatus",
  "remoteSet",
  "refresh",
]);

export function isExtMessage(v: unknown): v is ExtMessage {
  return (
    typeof v === "object" &&
    v !== null &&
    "kind" in v &&
    typeof v.kind === "string" &&
    KINDS.has(v.kind)
  );
}
