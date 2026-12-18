// Uzantıyı derler: her giriş noktası tek, kendi kendine yeten bir IIFE dosyası olur
// (MV3 içerik betikleri modül olamaz). Çıktı: extensions/cova-claude-bridge/dist/
import { cp, mkdir, rm } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "vite";

const root = dirname(fileURLToPath(import.meta.url));
const out = resolve(root, "dist");
const entries = ["background", "content-usage", "content-chat", "popup"];

// İsteğe bağlı imzalı uzak seçici güncellemesi (varsayılan: yok).
// İkisi de verilmezse açılır pencerede seçenek görünmez.
const define = {
  __COVA_SELECTORS_URL__: JSON.stringify(process.env.COVA_SELECTORS_URL ?? ""),
  __COVA_SELECTORS_PUBKEY__: JSON.stringify(
    process.env.COVA_SELECTORS_PUBKEY ?? "",
  ),
};

await rm(out, { recursive: true, force: true });
await mkdir(out, { recursive: true });

for (const name of entries) {
  await build({
    configFile: false,
    logLevel: "warn",
    root,
    define,
    build: {
      outDir: out,
      emptyOutDir: false,
      target: "chrome116",
      minify: false,
      sourcemap: false,
      lib: {
        entry: resolve(root, "src", `${name}.ts`),
        formats: ["iife"],
        name: `cova_${name.replace("-", "_")}`,
        fileName: () => `${name}.js`,
      },
    },
  });
}

for (const f of ["manifest.json", "popup.html", "selectors.json", "icons"]) {
  await cp(resolve(root, f), resolve(out, f), { recursive: true });
}
console.log(`Uzantı hazır: ${out}`);
