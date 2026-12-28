// Prüft die Größenbudgets aus PLAN.md, Abschnitt 6.
//
// Aufruf aus mtb3d/:  node e2e/size-check.mjs [dist-Verzeichnis] [--artifact]
//   ohne Schalter  Download des Veröffentlichungs-Builds (Code Brotli-komprimiert)
//   --artifact     Grenzen für den Test-Link: größte Datei und Summe, unkomprimiert

import { readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { brotliCompress, constants } from "node:zlib";
import { promisify } from "node:util";

const args = process.argv.slice(2);
const artifact = args.includes("--artifact");
const dist = resolve(args.find((a) => !a.startsWith("--")) ?? "dist");
const MB = 1_000_000;
const MIB = 1024 * 1024;
const mb = (n) => (n / MB).toFixed(2).replace(".", ",") + " MB";

const files = readdirSync(dist, { recursive: true, withFileTypes: true })
  .filter((e) => e.isFile())
  .map((e) => {
    const path = join(e.parentPath, e.name);
    return { name: path.slice(dist.length + 1), raw: readFileSync(path) };
  });
if (!files.some((f) => f.name.endsWith(".wasm"))) {
  console.error(`Keine .wasm-Datei in ${dist}. Zuerst: trunk build --release`);
  process.exit(1);
}

let ok = true;
const check = (label, size, budget) => {
  ok &&= size <= budget;
  console.log(`${size <= budget ? "ok  " : "ZU VIEL"} ${label}: ${mb(size)} von ${mb(budget)}`);
};
const sum = (list) => list.reduce((s, f) => s + f.raw.length, 0);

if (artifact) {
  const largest = files.reduce((a, b) => (a.raw.length > b.raw.length ? a : b));
  check(`Größte Datei (${largest.name})`, largest.raw.length, 30 * MIB);
  check("Summe aller Dateien", sum(files), 60 * MIB);
} else {
  const compress = promisify(brotliCompress);
  const code = files.filter((f) => /\.(wasm|js)$/.test(f.name));
  const sizes = await Promise.all(
    code.map(async (f) => {
      const params = {
        [constants.BROTLI_PARAM_QUALITY]: 11,
        [constants.BROTLI_PARAM_SIZE_HINT]: f.raw.length,
      };
      return (await compress(f.raw, { params })).length;
    }),
  );
  const codeSize = sizes.reduce((a, b) => a + b, 0);
  const assets = (re) => sum(files.filter((f) => re.test(f.name)));
  const textures = assets(/^assets\/(textures|env)\//);
  const models = assets(/^assets\/(models|tracks|bikes)\//);
  const audio = assets(/^assets\/audio\//);
  check("Code (Brotli)", codeSize, 6.5 * MB);
  check("Texturen und Himmel", textures, 8 * MB);
  check("Modelle, Gelände, Masken", models, 4 * MB);
  check("Ton", audio, 1.5 * MB);
  check("Download gesamt", codeSize + textures + models + audio, 20 * MB);
}
process.exit(ok ? 0 : 1);
