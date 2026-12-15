// Uzantıyı derler: her giriş noktası tek, kendi kendine yeten bir IIFE dosyası olur
// (MV3 içerik betikleri modül olamaz). Çıktı: extensions/cova-claude-bridge/dist/
import { cp, mkdir, rm } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "vite";

const root = dirname(fileURLToPath(import.meta.url));
const out = resolve(root, "dist");
const entries = ["background", "content-usage", "content-chat", "popup"];

await rm(out, { recursive: true, force: true });
await mkdir(out, { recursive: true });

for (const name of entries) {
  await build({
    configFile: false,
    logLevel: "warn",
    root,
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
