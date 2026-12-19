// Browser-Smoke-Test: lädt den WASM-Build aus dist/ in Headless-Chromium (WebGL2),
// wartet auf die Meldung "trucks: bereit", fährt kurz und prüft auf Konsolenfehler.
//
// Aufruf aus trucks/:  trunk build --release && node e2e/smoke.mjs [dist-Verzeichnis] [--dev]
// Mit --dev (Build mit Feature `dev`) werden zusätzlich Collider-Gizmos (F1), das
// Tuning-Panel (F2) und der Strecken-Editor (F3, mit eingefügtem Punkt) eingeblendet
// und fotografiert.
// Screenshots landen in e2e/screenshots/ (nicht versioniert).

import { createServer } from "node:http";
import { readFile, mkdir } from "node:fs/promises";
import { extname, join, normalize, resolve } from "node:path";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const args = process.argv.slice(2);
const dev = args.includes("--dev");
const root = resolve(args.find((a) => !a.startsWith("--")) ?? "dist");
const shots = resolve("e2e/screenshots");
const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".wasm": "application/wasm",
  ".css": "text/css",
  ".png": "image/png",
};

const server = createServer(async (req, res) => {
  const path = normalize(decodeURIComponent(new URL(req.url, "http://x").pathname));
  const file = join(root, path.endsWith("/") ? path + "index.html" : path);
  if (!file.startsWith(root)) {
    res.writeHead(403).end();
    return;
  }
  try {
    const body = await readFile(file);
    res.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream" });
    res.end(body);
  } catch {
    res.writeHead(404).end();
  }
}).listen(0);
const url = `http://127.0.0.1:${server.address().port}/`;

const browser = await chromium.launch({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"],
});
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
const errors = [];
const logs = [];
page.on("console", (msg) => {
  logs.push(`[${msg.type()}] ${msg.text()}`);
  if (msg.type() === "error") errors.push(msg.text());
});
page.on("pageerror", (err) => errors.push(String(err)));

let failed = false;
try {
  await page.goto(url);
  await page.waitForEvent("console", {
    predicate: (m) => m.text().includes("trucks: bereit"),
    timeout: 180_000,
  });
  await mkdir(shots, { recursive: true });
  await page.waitForTimeout(2_500);
  await page.screenshot({ path: join(shots, "01-start.png") });

  // 2 s Gas, dann 1 s Gas und rechts lenken.
  await page.locator("canvas#game").click();
  await page.keyboard.down("KeyW");
  await page.waitForTimeout(2_000);
  await page.keyboard.down("KeyD");
  await page.waitForTimeout(1_000);
  await page.keyboard.up("KeyD");
  await page.keyboard.up("KeyW");
  await page.screenshot({ path: join(shots, "02-gefahren.png") });

  // Nitro zünden.
  await page.keyboard.down("KeyW");
  await page.keyboard.press("Space");
  await page.waitForTimeout(800);
  await page.screenshot({ path: join(shots, "03-nitro.png") });
  await page.keyboard.up("KeyW");

  if (dev) {
    await page.keyboard.press("F1");
    await page.keyboard.press("F2");
    await page.waitForTimeout(1_500);
    await page.screenshot({ path: join(shots, "04-dev-werkzeuge.png") });

    // Strecken-Editor: öffnen, einzoomen, mit Shift+Klick einen Punkt einfügen, schließen.
    await page.keyboard.press("F1");
    await page.keyboard.press("F2");
    await page.keyboard.press("F3");
    await page.waitForTimeout(3_000);
    await page.screenshot({ path: join(shots, "05-editor.png") });
    await page.mouse.move(420, 360);
    await page.keyboard.down("Shift");
    await page.mouse.down();
    await page.waitForTimeout(600);
    await page.mouse.up();
    await page.keyboard.up("Shift");
    await page.waitForTimeout(6_000);
    await page.screenshot({ path: join(shots, "06-editor-punkt.png") });
    await page.keyboard.press("F3");
    await page.waitForTimeout(3_000);
    await page.screenshot({ path: join(shots, "07-nach-editor.png") });
  }

  const hud = await page.evaluate(() => document.title);
  console.log(`Titel: ${hud}`);
} catch (err) {
  failed = true;
  console.error(`Fehler: ${err.message}`);
}

await browser.close();
server.close();

if (errors.length) {
  console.error(`Konsolenfehler (${errors.length}):\n  ${errors.join("\n  ")}`);
  failed = true;
}
if (failed) {
  console.error("Letzte Konsolenzeilen:\n  " + logs.slice(-15).join("\n  "));
  process.exit(1);
}
console.log(`OK: keine Konsolenfehler. Screenshots in ${shots}`);
