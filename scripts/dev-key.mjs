#!/usr/bin/env node
/**
 * Cova geliştirici anahtarı aracı (ARCHITECTURE.md §12.4). Bağımlılığı yoktur,
 * yalnızca Node'un yerleşik Ed25519 desteğini kullanır.
 *
 *   node scripts/dev-key.mjs keygen <gizli-tohum-dosyası>
 *       Yeni bir anahtar çifti üretir. Tohumu (gizli) dosyaya yazar, açık
 *       anahtarı ekrana basar. Açık anahtar derlemede COVA_DEV_PUBKEY olur.
 *
 *   node scripts/dev-key.mjs sign <gizli-tohum-dosyası> "<Sahip adı>" [gün]
 *       O tohumla bir COVA-DEV- anahtarı imzalar. Gün verilmezse süresizdir.
 *
 *   node scripts/dev-key.mjs sign --test "<Sahip adı>" [gün]
 *       Hata ayıklama derlemelerine gömülü test tohumuyla imzalar. Bu anahtar
 *       sürüm derlemelerinde çalışmaz.
 */
import { createPrivateKey, createPublicKey, randomBytes, sign } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";

// src-tauri/src/license.rs içindeki TEST_SEED ile aynı olmalı.
const TEST_SEED = Buffer.from("cova-dev-test-seed-do-not-ship!!", "utf8");
// Ham 32 baytlık Ed25519 tohumunu PKCS#8'e saran sabit DER öneki.
const PKCS8_PREFIX = Buffer.from("302e020100300506032b657004220420", "hex");

function privateKeyFromSeed(seed) {
  if (seed.length !== 32) fail("Tohum 32 bayt olmalı.");
  return createPrivateKey({
    key: Buffer.concat([PKCS8_PREFIX, seed]),
    format: "der",
    type: "pkcs8",
  });
}

function publicHex(priv) {
  const der = createPublicKey(priv).export({ format: "der", type: "spki" });
  return der.subarray(der.length - 32).toString("hex");
}

function readSeed(path) {
  if (!existsSync(path)) fail(`Tohum dosyası yok: ${path}`);
  return Buffer.from(readFileSync(path, "utf8").trim(), "hex");
}

function fail(msg) {
  console.error(msg);
  process.exit(1);
}

const [cmd, ...args] = process.argv.slice(2);

if (cmd === "keygen") {
  const [out] = args;
  if (!out) fail("Kullanım: dev-key.mjs keygen <gizli-tohum-dosyası>");
  if (existsSync(out)) fail(`${out} zaten var; üzerine yazmıyorum.`);
  const seed = randomBytes(32);
  writeFileSync(out, seed.toString("hex") + "\n", { mode: 0o600 });
  console.log(`Gizli tohum: ${out} (depoya koyma)`);
  console.log(`COVA_DEV_PUBKEY=${publicHex(privateKeyFromSeed(seed))}`);
} else if (cmd === "sign") {
  const [src, holder, days] = args;
  if (!src || !holder) {
    fail('Kullanım: dev-key.mjs sign <tohum-dosyası|--test> "<Sahip>" [gün]');
  }
  const name = holder.trim();
  if (name === "" || name.includes("|") || [...name].length > 64) {
    fail("Sahip adı boş olamaz, '|' içeremez ve en fazla 64 karakter olur.");
  }
  let exp = 0;
  if (days !== undefined) {
    const n = Number(days);
    if (!Number.isInteger(n) || n <= 0) fail("Gün pozitif bir tam sayı olmalı.");
    exp = Math.floor(Date.now() / 1000) + n * 86400;
  }
  const seed = src === "--test" ? TEST_SEED : readSeed(src);
  const priv = privateKeyFromSeed(seed);
  const payload = Buffer.from(`v1|${name}|${exp}`, "utf8");
  const sig = sign(null, payload, priv);
  console.log(`COVA-DEV-${payload.toString("hex")}.${sig.toString("hex")}`);
  if (src === "--test") {
    console.error("Not: test anahtarı yalnızca hata ayıklama derlemelerinde geçer.");
  }
} else {
  fail("Komutlar: keygen, sign. Ayrıntı için dosyanın başındaki açıklamaya bak.");
}
