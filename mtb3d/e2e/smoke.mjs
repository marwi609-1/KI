// Browser-Smoke-Test: lädt den WASM-Build in Headless-Chromium, wartet auf "mtb3d: bereit",
// fährt kurz und prüft auf Konsolenfehler. Ohne --gpu rechnet WebGL2 in Software, dann sind die
// Bildraten wertlos.
//
// Aufruf aus mtb3d/:  node e2e/smoke.mjs [dist-Verzeichnis] [--dev] [--bench]
//   --dev    Dev-Build: zusätzlich Regler (F2), Checkpoints und Testhang fotografieren und
//            einen Trail per Ziehen übergeben (einmal gültig, einmal fehlerhaft)
//   --gpu    echte GPU benutzen (Homeserver: integrierte AMD-Grafik), 1920 × 1080,
//            ohne Begrenzung auf die Bildwiederholrate, also mit sichtbarer Reserve
//   --bench  Dev-Build: Messfahrt (F6) komplett durchlaufen lassen
// Playwright muss auffindbar sein, z. B. über NODE_PATH=<ordner>/node_modules.
// Screenshots landen in e2e/screenshots/ (nicht versioniert).

import { createServer } from "node:http";
import { readFile, mkdir } from "node:fs/promises";
import { extname, join, normalize, resolve } from "node:path";
import { createRequire } from "node:module";

const { chromium } = createRequire(import.meta.url)("playwright");

const args = process.argv.slice(2);
const dev = args.includes("--dev");
const bench = args.includes("--bench");
const gpu = args.includes("--gpu");
const root = resolve(args.find((a) => !a.startsWith("--")) ?? "dist");
const shots = resolve("e2e/screenshots");
const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".wasm": "application/wasm",
  ".jpg": "image/jpeg",
  ".png": "image/png",
  ".json": "application/json",
};

const server = createServer(async (req, res) => {
  const path = normalize(decodeURIComponent(new URL(req.url, "http://x").pathname));
  const file = join(root, path.endsWith("/") ? path + "index.html" : path);
  if (!file.startsWith(root)) return res.writeHead(403).end();
  try {
    const body = await readFile(file);
    res.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream" });
    res.end(body);
  } catch {
    res.writeHead(404).end();
  }
}).listen(0, "127.0.0.1");
await new Promise((ok) => server.once("listening", ok));

const browser = await chromium.launch({
  args: gpu
    ? ["--use-gl=angle", "--use-angle=gl-egl", "--ignore-gpu-blocklist", "--enable-gpu", "--disable-gpu-vsync", "--disable-frame-rate-limit"]
    : ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"],
});
const page = await browser.newPage({ viewport: gpu ? { width: 1920, height: 1080 } : { width: 960, height: 540 } });
const errors = [];
const logs = [];
page.on("console", (msg) => {
  logs.push(`[${msg.type()}] ${msg.text()}`);
  if (msg.type() === "error") errors.push(msg.text());
});
page.on("pageerror", (err) => {
  if (!String(err).includes("Using exceptions for control flow")) errors.push(String(err));
});
page.on("response", (r) => r.status() >= 400 && errors.push(`${r.status()} ${r.url()}`));

const waitLog = (text, timeout) =>
  page.waitForEvent("console", { predicate: (m) => m.text().includes(text), timeout });
const shot = (name) => page.screenshot({ path: join(shots, `${name}.png`), timeout: 120_000 });

let failed = false;
try {
  await mkdir(shots, { recursive: true });
  const ready = waitLog("mtb3d: bereit", 120_000);
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await ready;
  await page.waitForTimeout(3_000);
  await shot("01-start");

  await page.locator("canvas#game").click();
  await page.keyboard.down("KeyW");
  await page.waitForTimeout(3_000);
  await page.keyboard.down("KeyD");
  await page.waitForTimeout(1_500);
  await shot("02-kurve");
  await page.keyboard.up("KeyD");
  await page.keyboard.up("KeyW");

  if (dev) {
    await page.keyboard.press("F2");
    await page.waitForTimeout(1_000);
    await shot("03-panel");
    await page.keyboard.press("F2");
    await page.keyboard.press("KeyR");
    // Jeder Checkpoint kurz nach dem Anlauf.
    for (let i = 2; i <= 6; i++) {
      await page.keyboard.press(`Digit${i}`);
      await page.waitForTimeout(1_600);
      await shot(`04-checkpoint-${i}`);
    }
    // Alle Strecken durchschalten, je zwei Blicke. Danach läuft der Testhang.
    for (const name of ["Flowtrail", "Steilhang", "Testhang"]) {
      const shown = waitLog(`Strecke ${name}`, 10_000);
      await page.keyboard.press("Digit9");
      await shown;
      await page.waitForTimeout(1_500);
      await shot(`05-${name.toLowerCase()}`);
      await page.keyboard.press("Digit5");
      await page.waitForTimeout(1_600);
      await shot(`05-${name.toLowerCase()}-5`);
    }

    // Dateien ins Fenster ziehen, wie nach einem Export aus Blender.
    const dropTrail = async (breakIt) => {
      const result = waitLog(breakIt ? "Trail abgelehnt" : "Trail übernommen", 30_000);
      await page.evaluate(async (broken) => {
        const get = (end) => fetch(`assets/tracks/abschnitt1.${end}`);
        const trail = await (await get("json")).json();
        trail.display_name = "Gezogener Trail";
        trail.features.find((f) => f.name === "Table").shape.top = 9;
        if (broken) trail.points[100].pos[1] += 6;
        const data = new DataTransfer();
        data.items.add(new File([JSON.stringify(trail)], "abschnitt1.json"));
        data.items.add(new File([await (await get("png")).blob()], "abschnitt1.png"));
        window.dispatchEvent(new DragEvent("drop", { dataTransfer: data, cancelable: true }));
      }, breakIt);
      await result;
      await page.waitForTimeout(1_500);
    };
    await dropTrail(true);
    await shot("06-trail-abgelehnt");
    await dropTrail(false);
    await shot("06-trail-uebernommen");
    await page.keyboard.press("Enter");
  }
  if (bench) {
    const done = waitLog("Messung: fertig", 180_000);
    await page.keyboard.press("F6");
    await done;
    await page.waitForTimeout(1_000);
    await shot("07-messung");
  }
} catch (err) {
  failed = true;
  console.error(`Fehler: ${err.message}`);
}

await browser.close();
server.close();

for (const l of logs.filter((l) => /mtb3d:|Messung:|warn/i.test(l))) console.log(l.slice(0, 400));
if (errors.length) {
  console.error(`Konsolenfehler (${errors.length}):\n  ${errors.slice(0, 10).join("\n  ")}`);
  failed = true;
}
if (failed) {
  console.error("Letzte Konsolenzeilen:\n  " + logs.slice(-12).join("\n  "));
  process.exit(1);
}
console.log(`OK: keine Konsolenfehler. Screenshots in ${shots}`);
