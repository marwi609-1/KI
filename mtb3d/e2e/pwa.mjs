// Prüft die Fassung für die Webseite: Offline-Speicher füllen, ohne Netz starten und fahren,
// ein Update mit nur einer geänderten Datei, ein halb hochgeladenes Update.
//
// Aufruf aus mtb3d/:  node e2e/pwa.mjs [dist-Verzeichnis]   (vorher tools/webseite.sh)
// Nutzt die echte GPU. Playwright muss auffindbar sein, siehe smoke.mjs.

import { execFileSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { readFile, mkdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { extname, join, normalize, resolve } from "node:path";
import { createRequire } from "node:module";
import { gzipSync } from "node:zlib";

const { chromium } = createRequire(import.meta.url)("playwright");
const shots = resolve("e2e/screenshots");
await mkdir(shots, { recursive: true });
// Mit einer Kopie arbeiten, der Test ändert Dateien.
const root = mkdtempSync(join(tmpdir(), "mtb3d-pwa-"));
cpSync(resolve(process.argv[2] ?? "dist"), root, { recursive: true });

// Wie ein üblicher Webserver: Unterordner, Passwort, gzip, Dateien dürfen im Browser liegen.
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm", ".json": "application/json", ".png": "image/png" };
const login = { username: "test", password: "test" };
const expected = "Basic " + Buffer.from(`${login.username}:${login.password}`).toString("base64");
const zipped = new Map();
let down = false;
let full = []; // Dateien, die ganz übertragen wurden
const server = createServer(async (req, res) => {
  if (down) return req.socket.destroy();
  if (req.headers.authorization !== expected) return res.writeHead(401, { "www-authenticate": 'Basic realm="Test"' }).end();
  const path = normalize(decodeURIComponent(new URL(req.url, "http://x").pathname)).replace(/^\/bike\//, "") || "index.html";
  const file = join(root, path);
  if (!req.url.startsWith("/bike/") || !file.startsWith(root)) return res.writeHead(404).end();
  try {
    let body = await readFile(file);
    const etag = `"${createHash("sha256").update(body).digest("hex")}"`;
    const headers = { "content-type": types[extname(file)] ?? "application/octet-stream", etag, "cache-control": "max-age=3600" };
    if (req.headers["if-none-match"] === etag) return res.writeHead(304, headers).end();
    full.push(path);
    if (/\.(wasm|js|json|html)$/.test(file)) {
      if (!zipped.has(etag + path)) zipped.set(etag + path, gzipSync(body, { level: 1 }));
      body = zipped.get(etag + path);
      headers["content-encoding"] = "gzip";
    }
    res.writeHead(200, { ...headers, "content-length": body.length }).end(body);
  } catch {
    res.writeHead(404).end();
  }
}).listen(0, "127.0.0.1");
await new Promise((ok) => server.once("listening", ok));

const browser = await chromium.launch({
  args: ["--use-gl=angle", "--use-angle=gl-egl", "--ignore-gpu-blocklist", "--enable-gpu", "--mute-audio"],
});
const context = await browser.newContext({ viewport: { width: 1194, height: 834 }, httpCredentials: login });
const page = await context.newPage();
const errors = [];
let quiet = false; // Bei Absicht getrenntem Netz sind Fehlermeldungen normal.
page.on("console", (m) => m.type() === "error" && !quiet && errors.push(m.text()));
page.on("pageerror", (e) => String(e).includes("control flow") || errors.push(String(e)));
const check = (ok, text) => ok || errors.push(text);
const state = (value) => page.waitForSelector(`#title[data-state="${value}"]`, { state: "attached", timeout: 60000 });
const offline = (text, timeout = 60000) =>
  page.waitForFunction((t) => document.getElementById("offline").textContent.includes(t), text, { timeout });
const pack = () => execFileSync(process.execPath, ["tools/pwa/pack.mjs", root]);

try {
  await page.goto(`http://127.0.0.1:${server.address().port}/bike/`);
  await state("press");
  const manifest = await page.evaluate(async () => {
    const m = await (await fetch(document.querySelector('link[rel="manifest"]').href)).json();
    const icons = await Promise.all(m.icons.map(async (i) => (await fetch(i.src)).ok));
    return { name: m.name, display: m.display, icons: icons.every(Boolean) };
  });
  check(manifest.name && manifest.display === "standalone" && manifest.icons, "Manifest oder Symbole fehlen");
  await offline("Offline spielbar");
  await page.screenshot({ path: join(shots, "pwa-bereit.png") });

  // Ohne Netz neu starten und losfahren.
  down = true;
  quiet = true;
  await page.reload();
  await state("press");
  await page.mouse.click(600, 300);
  await state("menu");
  await page.locator('[data-track="talschuss"]').click();
  await page.waitForSelector("#title.gone", { state: "attached", timeout: 20000 });
  await page.keyboard.down("KeyW");
  await page.waitForTimeout(5000);
  await page.keyboard.up("KeyW");
  await page.screenshot({ path: join(shots, "pwa-offline.png") });
  check((await page.evaluate(async () => (await fetch("assets/music/steilhang.mp3")).headers.get("content-type"))) === "audio/mpeg", "Musik fehlt ohne Netz");
  down = false;

  // Halb hochgeladenes Update: Die Liste ist neu, eine Datei noch nicht. Es gilt die alte Fassung.
  const licenses = join(root, "assets/LICENSES.md");
  const before = readFileSync(licenses);
  writeFileSync(licenses, before + "\nTest\n");
  pack();
  writeFileSync(licenses, before);
  full = [];
  await page.reload();
  await state("press");
  await page.waitForTimeout(3000);
  check(full.includes("sw.js") && full.includes("assets/LICENSES.md"), `Halbes Update wurde gar nicht versucht: ${full}`);
  check(!(await page.locator("#update").isVisible()), "Unvollständiges Update wird angeboten");
  quiet = false;

  // Jetzt vollständig: Nur die geänderte Datei wird geladen.
  writeFileSync(licenses, before + "\nTest\n");
  full = [];
  await page.reload();
  await page.locator("#update").waitFor({ timeout: 60000 });
  check(!full.some((f) => /wasm|mp3|jpg/.test(f)), `Update lädt unveränderte Dateien: ${full}`);
  await page.locator("#update").click();
  await page.waitForFunction(async () => (await (await fetch("assets/LICENSES.md")).text()).includes("\nTest"), null, { timeout: 60000 }).catch(() => {});
  await state("press");
  check((await page.evaluate(async () => (await fetch("assets/LICENSES.md")).text())).includes("\nTest"), "Update kommt nicht an");
  await offline("Offline spielbar");
  const kept = await page.evaluate(async () => (await (await caches.open("mtb3d-files")).keys()).length);
  const listed = Object.keys(JSON.parse(/const FILES = (\{.*\});/.exec(readFileSync(join(root, "sw.js"), "utf8"))[1])).length;
  check(kept <= listed, `Alte Dateien bleiben liegen: ${kept} statt ${listed}`);
} catch (e) {
  errors.push(e.message);
  await page.screenshot({ path: join(shots, "pwa-fehler.png") });
}
await browser.close();
server.close();
rmSync(root, { recursive: true, force: true });
console.log(errors.length ? "FEHLER:\n" + errors.join("\n") : "OK: PWA");
process.exit(errors.length ? 1 : 0);
