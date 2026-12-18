/**
 * İsteğe bağlı, imzalı uzak `selectors.json` güncellemesi.
 *
 * Varsayılan kapalıdır ve iki koşulla çalışır:
 * 1. Uzantı derlenirken bir adres ve Ed25519 açık anahtarı verilmiştir
 *    (`COVA_SELECTORS_URL`, `COVA_SELECTORS_PUBKEY`); verilmezse özellik yoktur.
 * 2. Kullanıcı açılır penceredeki anahtarı açmıştır.
 *
 * Dosya şu zarf içinde gelir:
 *   { "payload": "<selectors.json'ın UTF-8 baytlarının base64'ü>",
 *     "signature": "<bu baytlar üzerinde Ed25519 imzasının base64'ü>" }
 * İmza doğrulanmazsa, şema desteklenmezse, dosya şekli bozuksa ya da sürüm
 * paketteki/kayıtlı olandan yeni değilse hiçbir şey değişmez.
 */
import {
  compareVersions,
  type Selectors,
  SUPPORTED_SCHEMA,
  validateSelectors,
} from "./parse";

export const REMOTE_KEY = "remoteSelectors";
export const ENABLED_KEY = "remoteSelectorsEnabled";
export const CHECKED_KEY = "remoteSelectorsCheckedAt";

/** Zarf ve dosya için üst sınır; daha büyüğü okunmaz. */
export const MAX_ENVELOPE_BYTES = 64 * 1024;

export interface RemoteConfig {
  url: string;
  /** Ham 32 baytlık Ed25519 açık anahtarının base64'ü. */
  publicKey: string;
}

export type VerifyResult =
  | { ok: true; selectors: Selectors }
  | {
      ok: false;
      reason:
        | "bad_envelope"
        | "unsupported_crypto"
        | "bad_signature"
        | "bad_selectors"
        | "not_newer";
    };

/** Derleme anında gömülen ayarları okur; ikisi de yoksa özellik kapalıdır. */
export function remoteConfig(url: string, publicKey: string): RemoteConfig | null {
  if (!/^https:\/\/[^\s/?#]+\/\S*$/.test(url)) return null;
  if (!/^[A-Za-z0-9+/]{43}=$/.test(publicKey)) return null;
  return { url, publicKey };
}

function fromBase64(s: string): Uint8Array<ArrayBuffer> | null {
  if (!/^[A-Za-z0-9+/]*={0,2}$/.test(s) || s.length % 4 !== 0) return null;
  try {
    const bin = atob(s);
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i += 1) out[i] = bin.charCodeAt(i);
    return out;
  } catch {
    return null;
  }
}

/**
 * Zarfı doğrular ve geçerli, daha yeni bir seçici dosyası döndürür.
 * `subtle` dışarıdan verilir; testlerde Node'un WebCrypto'su kullanılır.
 */
export async function verifyEnvelope(
  envelope: unknown,
  publicKeyB64: string,
  activeVersion: string,
  subtle: SubtleCrypto,
): Promise<VerifyResult> {
  if (
    typeof envelope !== "object" ||
    envelope === null ||
    !("payload" in envelope) ||
    !("signature" in envelope) ||
    typeof envelope.payload !== "string" ||
    typeof envelope.signature !== "string"
  )
    return { ok: false, reason: "bad_envelope" };
  const payload = fromBase64(envelope.payload);
  const signature = fromBase64(envelope.signature);
  const keyRaw = fromBase64(publicKeyB64);
  if (
    !payload ||
    !signature ||
    !keyRaw ||
    payload.length > MAX_ENVELOPE_BYTES ||
    signature.length !== 64 ||
    keyRaw.length !== 32
  )
    return { ok: false, reason: "bad_envelope" };

  let valid: boolean;
  try {
    const key = await subtle.importKey("raw", keyRaw, { name: "Ed25519" }, false, [
      "verify",
    ]);
    valid = await subtle.verify({ name: "Ed25519" }, key, signature, payload);
  } catch {
    // Tarayıcı Ed25519'u desteklemiyor: paketteki dosyayla devam edilir.
    return { ok: false, reason: "unsupported_crypto" };
  }
  if (!valid) return { ok: false, reason: "bad_signature" };

  let parsed: unknown;
  try {
    parsed = JSON.parse(new TextDecoder().decode(payload));
  } catch {
    return { ok: false, reason: "bad_selectors" };
  }
  const sel = validateSelectors(parsed);
  if (!sel || (sel.schema ?? 1) > SUPPORTED_SCHEMA)
    return { ok: false, reason: "bad_selectors" };
  if (compareVersions(sel.version, activeVersion) <= 0)
    return { ok: false, reason: "not_newer" };
  return { ok: true, selectors: sel };
}

/**
 * Kayıtlı uzak dosyayı (varsa ve geçerliyse) paketteki dosyayla karşılaştırıp
 * kullanılacak olanı seçer. Kayıt yalnızca imza doğrulandıktan sonra yazılır;
 * burada yeniden şekil ve sürüm denetlenir.
 */
export function pickSelectors(bundled: Selectors, stored: unknown): Selectors {
  const remote = validateSelectors(stored);
  if (remote && compareVersions(remote.version, bundled.version) > 0)
    return remote;
  return bundled;
}

/** Uzak zarfı indirir ve doğrular. Ağ hatası ya da büyük yanıt `null` döner. */
export async function fetchEnvelope(
  url: string,
  fetchFn: typeof fetch,
): Promise<unknown> {
  try {
    const res = await fetchFn(url, {
      cache: "no-store",
      credentials: "omit",
      redirect: "error",
    });
    if (!res.ok) return null;
    const text = await res.text();
    if (text.length > MAX_ENVELOPE_BYTES * 2) return null;
    return JSON.parse(text) as unknown;
  } catch {
    return null;
  }
}
