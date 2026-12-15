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
  /** Service worker → içerik betiği: Cova yenileme istedi. */
  | { kind: "refresh" };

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
