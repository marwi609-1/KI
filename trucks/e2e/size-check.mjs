// Prüft die Downloadgröße des Veröffentlichungs-Builds (Brotli, wie ein Server ihn ausliefert).
//
// Aufruf aus trucks/:  trunk build --release && node e2e/size-check.mjs
// Budget laut PLAN.md (Phase 1, Messung): Fehler, wenn das Budget überschritten wird.

import { readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { brotliCompressSync, constants } from "node:zlib";

/** Budget für WASM + JS zusammen, Brotli-komprimiert, in Bytes. */
const BUDGET_BYTES = 6_000_000;

const dist = resolve(process.argv[2] ?? "dist");
const files = readdirSync(dist).filter((f) => f.endsWith(".wasm") || f.endsWith(".js"));
if (files.length === 0) {
  console.error(`Keine .wasm/.js-Dateien in ${dist}. Zuerst: trunk build --release`);
  process.exit(1);
}

const mb = (n) => (n / 1_000_000).toFixed(2).replace(".", ",") + " MB";
let total = 0;
for (const f of files) {
  const raw = readFileSync(join(dist, f));
  const br = brotliCompressSync(raw, {
    params: { [constants.BROTLI_PARAM_QUALITY]: 11, [constants.BROTLI_PARAM_SIZE_HINT]: raw.length },
  }).length;
  total += br;
  console.log(`${f}: roh ${mb(raw.length)}, Brotli ${mb(br)}`);
}
console.log(`Gesamt (Brotli): ${mb(total)} von ${mb(BUDGET_BYTES)} Budget`);
if (total > BUDGET_BYTES) {
  console.error("Budget überschritten.");
  process.exit(1);
}
