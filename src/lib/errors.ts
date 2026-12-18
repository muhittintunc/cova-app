/**
 * Rust komut hatalarını okunur metne çevirir. Lisans hataları sabit öneklerle
 * gelir (`src-tauri/src/error.rs`): `pro_required:<feature>` ve
 * `license_error:<neden>`. Diğer hatalar olduğu gibi gösterilir.
 */
import type { TFunction } from "i18next";
import type { Feature } from "../ipc/bindings/Feature";

const FEATURES: readonly Feature[] = [
  "ai_bridge",
  "ai_admin_api",
  "drop_shelf",
  "clipboard_history",
  "extra_themes",
  "multi_monitor_pick",
];

const LICENSE_ERRORS = [
  "malformed",
  "bad_signature",
  "expired",
  "no_verifier",
  "unsupported",
  "not_configured",
  "not_found",
  "activation_limit",
  "not_permitted",
  "wrong_product",
  "network",
  "rate_limited",
  "server",
  "parse",
  "purchase_inactive",
  "offline_expired",
  "support_link_missing",
  "purchase_link_missing",
] as const;

export type LicenseErrorKey = (typeof LICENSE_ERRORS)[number] | "unknown";

/** `pro_required:` hatasındaki özelliği döndürür; başka hata ise `null`. */
export function lockedFeature(message: string): Feature | null {
  const m = /^pro_required:([a-z_]+)$/.exec(message.trim());
  const f = m?.[1];
  return f && (FEATURES as readonly string[]).includes(f)
    ? (f as Feature)
    : null;
}

export function licenseErrorKey(message: string): LicenseErrorKey | null {
  const m = /^license_error:([a-z_]+)$/.exec(message.trim());
  if (!m) return null;
  const k = m[1];
  return (LICENSE_ERRORS as readonly string[]).includes(k ?? "")
    ? (k as LicenseErrorKey)
    : "unknown";
}

export function errorMessage(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

/** Hata metnini kullanıcının dilinde döndürür. */
export function describeError(e: unknown, t: TFunction): string {
  const message = errorMessage(e);
  const feature = lockedFeature(message);
  if (feature) {
    return t("license.proRequired", {
      feature: t(`license.features.${feature}`),
    });
  }
  const lic = licenseErrorKey(message);
  if (lic) return t(`license.error.${lic}`);
  return message;
}
