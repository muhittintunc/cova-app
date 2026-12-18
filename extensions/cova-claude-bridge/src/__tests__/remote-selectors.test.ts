import { beforeAll, describe, expect, it } from "vitest";
import raw from "../../selectors.json";
import type { Selectors } from "../parse";
import {
  fetchEnvelope,
  pickSelectors,
  remoteConfig,
  verifyEnvelope,
} from "../remote-selectors";

const subtle = globalThis.crypto.subtle;
const bundled = raw as Selectors;

const b64 = (bytes: Uint8Array) => btoa(String.fromCharCode(...bytes));

let privateKey: CryptoKey;
let publicKey = "";

beforeAll(async () => {
  const pair = await subtle.generateKey({ name: "Ed25519" }, true, [
    "sign",
    "verify",
  ]);
  privateKey = pair.privateKey;
  publicKey = b64(
    new Uint8Array(await subtle.exportKey("raw", pair.publicKey)),
  );
});

async function envelope(json: unknown, key: CryptoKey = privateKey) {
  const payload = new TextEncoder().encode(JSON.stringify(json));
  const sig = new Uint8Array(
    await subtle.sign({ name: "Ed25519" }, key, payload),
  );
  return { payload: b64(payload), signature: b64(sig) };
}

const newer = (version: string) => ({ ...bundled, version });

describe("verifyEnvelope", () => {
  it("accepts a signed, newer, valid file", async () => {
    const r = await verifyEnvelope(
      await envelope(newer("2026.12.9")),
      publicKey,
      bundled.version,
      subtle,
    );
    expect(r.ok && r.selectors.version).toBe("2026.12.9");
  });

  it("rejects a file signed by another key", async () => {
    const other = await subtle.generateKey({ name: "Ed25519" }, true, [
      "sign",
      "verify",
    ]);
    const r = await verifyEnvelope(
      await envelope(newer("2026.12.9"), other.privateKey),
      publicKey,
      bundled.version,
      subtle,
    );
    expect(r).toEqual({ ok: false, reason: "bad_signature" });
  });

  it("rejects a payload changed after signing", async () => {
    const env = await envelope(newer("2026.12.9"));
    const tampered = {
      ...env,
      payload: b64(
        new TextEncoder().encode(JSON.stringify(newer("2026.12.99"))),
      ),
    };
    const r = await verifyEnvelope(tampered, publicKey, bundled.version, subtle);
    expect(r).toEqual({ ok: false, reason: "bad_signature" });
  });

  it("keeps the current file when the remote one is not newer", async () => {
    const r = await verifyEnvelope(
      await envelope(newer(bundled.version)),
      publicKey,
      bundled.version,
      subtle,
    );
    expect(r).toEqual({ ok: false, reason: "not_newer" });
  });

  it("rejects a signed but broken or unsupported file", async () => {
    const broken = { ...newer("2026.12.9"), usagePage: {} };
    const future = { ...newer("2026.12.9"), schema: 99 };
    for (const bad of [broken, future])
      expect(
        await verifyEnvelope(
          await envelope(bad),
          publicKey,
          bundled.version,
          subtle,
        ),
      ).toEqual({ ok: false, reason: "bad_selectors" });
  });

  it("rejects malformed envelopes", async () => {
    for (const bad of [null, {}, { payload: "x", signature: 1 }, { payload: "!!", signature: "!!" }])
      expect(
        await verifyEnvelope(bad, publicKey, bundled.version, subtle),
      ).toEqual({ ok: false, reason: "bad_envelope" });
  });
});

describe("pickSelectors", () => {
  it("uses a stored file only when valid and newer", () => {
    expect(pickSelectors(bundled, newer("2026.12.9")).version).toBe("2026.12.9");
    expect(pickSelectors(bundled, newer("2026.1.1")).version).toBe(
      bundled.version,
    );
    expect(pickSelectors(bundled, { version: "2099.1" }).version).toBe(
      bundled.version,
    );
    expect(pickSelectors(bundled, undefined)).toBe(bundled);
  });
});

describe("remoteConfig", () => {
  it("is off unless both an https address and a key are built in", () => {
    const key = "A".repeat(43) + "=";
    expect(remoteConfig("", "")).toBeNull();
    expect(remoteConfig("http://example.com/s.json", key)).toBeNull();
    expect(remoteConfig("https://example.com/s.json", "short")).toBeNull();
    expect(remoteConfig("https://example.com/s.json", key)).toEqual({
      url: "https://example.com/s.json",
      publicKey: key,
    });
  });
});

describe("fetchEnvelope", () => {
  it("returns null on network errors, bad status or bad JSON", async () => {
    const fail = (() => Promise.reject(new Error("offline"))) as typeof fetch;
    const notFound = (() =>
      Promise.resolve(new Response("", { status: 404 }))) as typeof fetch;
    const junk = (() =>
      Promise.resolve(new Response("not json"))) as typeof fetch;
    const good = (() =>
      Promise.resolve(new Response('{"payload":"","signature":""}'))) as typeof fetch;
    expect(await fetchEnvelope("https://x/s.json", fail)).toBeNull();
    expect(await fetchEnvelope("https://x/s.json", notFound)).toBeNull();
    expect(await fetchEnvelope("https://x/s.json", junk)).toBeNull();
    expect(await fetchEnvelope("https://x/s.json", good)).toEqual({
      payload: "",
      signature: "",
    });
  });
});
