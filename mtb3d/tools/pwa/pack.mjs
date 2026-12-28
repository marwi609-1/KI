// Macht aus einem fertigen Trunk-Build die PWA für den Webserver: schaltet den Offline-Speicher
// ein und schreibt `sw.js` mit der Liste aller Dateien samt Prüfsummen.
//
// Aufruf aus mtb3d/:  node tools/pwa/pack.mjs [dist-Verzeichnis]
// Meist über tools/webseite.sh. Danach darf sich im Verzeichnis nichts mehr ändern.

import { createHash } from "node:crypto";
import { readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { extname, join, relative, resolve, sep } from "node:path";

const dist = resolve(process.argv[2] ?? "dist");
const types = {
  ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".wasm": "application/wasm",
  ".json": "application/json", ".jpg": "image/jpeg", ".png": "image/png", ".webp": "image/webp",
  ".mp3": "audio/mpeg", ".glb": "model/gltf-binary", ".ttf": "font/ttf",
  ".txt": "text/plain; charset=utf-8", ".md": "text/plain; charset=utf-8",
};

rmSync(join(dist, ".trunk-lock"), { force: true });
rmSync(join(dist, "sw.js"), { force: true });

const page = join(dist, "index.html");
const html = readFileSync(page, "utf8");
const off = '<meta name="mtb3d-offline" content="no" />';
const on = off.replace("no", "yes");
if (!html.includes(off) && !html.includes(on)) throw new Error(`Schalter für den Offline-Speicher fehlt in ${page}`);
writeFileSync(page, html.replace(off, on));

const files = {};
for (const entry of readdirSync(dist, { recursive: true, withFileTypes: true })) {
  if (!entry.isFile()) continue;
  const path = join(entry.parentPath, entry.name);
  const data = readFileSync(path);
  const name = relative(dist, path).split(sep).join("/");
  files[name] = [createHash("sha256").update(data).digest("hex"), data.length, types[extname(name)] ?? "application/octet-stream"];
}
const template = readFileSync(new URL("sw.js", import.meta.url), "utf8");
const marker = "const FILES = {};";
if (!template.includes(marker)) throw new Error("Platz für die Dateiliste fehlt in sw.js");
const sorted = Object.fromEntries(Object.entries(files).sort(([a], [b]) => (a < b ? -1 : 1)));
writeFileSync(join(dist, "sw.js"), template.replace(marker, () => `const FILES = ${JSON.stringify(sorted)};`));
const total = Object.values(files).reduce((sum, [, size]) => sum + size, 0);
console.log(`PWA gepackt: ${Object.keys(files).length} Dateien, ${(total / 1e6).toFixed(1).replace(".", ",")} MB`);
