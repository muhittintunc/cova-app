// İmzalı uzak seçici dosyası üretir (bkz. src/remote-selectors.ts).
//
//   node scripts/sign-selectors.mjs keygen <özel-anahtar.pem>
//     Yeni bir Ed25519 anahtar çifti yazar ve derlemede kullanılacak açık
//     anahtarı (COVA_SELECTORS_PUBKEY) ekrana basar. Özel anahtarı depoya koymayın.
//
//   node scripts/sign-selectors.mjs sign <özel-anahtar.pem> <selectors.json> <çıktı.json>
//     selectors.json'ı imzalar ve sunucuya konacak zarfı yazar.
//
// Yalnızca Node'un yerleşik crypto modülünü kullanır.
import { createPrivateKey, createPublicKey, generateKeyPairSync, sign } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";

const [cmd, ...args] = process.argv.slice(2);

function rawPublicKey(pub) {
  // SPKI DER'in son 32 baytı ham Ed25519 anahtarıdır.
  const der = pub.export({ type: "spki", format: "der" });
  return der.subarray(der.length - 32).toString("base64");
}

if (cmd === "keygen" && args.length === 1) {
  const { privateKey, publicKey } = generateKeyPairSync("ed25519");
  writeFileSync(args[0], privateKey.export({ type: "pkcs8", format: "pem" }), {
    mode: 0o600,
    flag: "wx",
  });
  console.log(`COVA_SELECTORS_PUBKEY=${rawPublicKey(publicKey)}`);
} else if (cmd === "sign" && args.length === 3) {
  const key = createPrivateKey(readFileSync(args[0]));
  const payload = readFileSync(args[1]);
  JSON.parse(payload.toString("utf8")); // bozuk JSON imzalanmasın
  const signature = sign(null, payload, key);
  writeFileSync(
    args[2],
    `${JSON.stringify({
      payload: payload.toString("base64"),
      signature: signature.toString("base64"),
    })}\n`,
  );
  console.log(`İmzalandı. Açık anahtar: ${rawPublicKey(createPublicKey(key))}`);
} else {
  console.error(
    "Kullanım:\n  sign-selectors.mjs keygen <özel.pem>\n  sign-selectors.mjs sign <özel.pem> <selectors.json> <çıktı.json>",
  );
  process.exit(2);
}
