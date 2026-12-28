// Browsertest für das Zeitfahren: Der Autopilot (F8, nur Dev-Build) fährt einen Trail vom
// Countdown bis ins Ziel. Prüft Pause, Ergebnis, Bestzeit und ob sie ein Neuladen übersteht.
//
// Aufruf aus mtb3d/:  node e2e/race.mjs <dist-Verzeichnis> [Nummer des Trails, sonst 1]
// Nutzt die echte GPU. Playwright muss auffindbar sein, siehe smoke.mjs.

import { createServer } from "node:http";
import { readFile, mkdir } from "node:fs/promises";
import { extname, join, normalize, resolve } from "node:path";
import { createRequire } from "node:module";

const { chromium } = createRequire(import.meta.url)("playwright");
const root = resolve(process.argv[2] ?? "dist");
const track = Number(process.argv[3] ?? 1);
const shots = resolve("e2e/screenshots");
const types = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".wasm": "application/wasm" };

const server = createServer(async (req, res) => {
  const path = normalize(decodeURIComponent(new URL(req.url, "http://x").pathname));
  const file = join(root, path === "/" ? "index.html" : path);
  if (!file.startsWith(root)) return res.writeHead(403).end();
  try {
    const body = await readFile(file);
    res.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream" }).end(body);
  } catch {
    res.writeHead(404).end();
  }
}).listen(0, "127.0.0.1");
await new Promise((ok) => server.once("listening", ok));

const browser = await chromium.launch({
  args: ["--use-gl=angle", "--use-angle=gl-egl", "--ignore-gpu-blocklist", "--enable-gpu", "--mute-audio"],
});
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
const errors = [];
page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
page.on("pageerror", (e) => String(e).includes("control flow") || errors.push(String(e)));
const check = (ok, text) => ok || errors.push(text);
const shot = (name) => page.screenshot({ path: join(shots, `${name}.png`) });
const waitLog = (text, timeout) =>
  page.waitForEvent("console", { predicate: (m) => m.text().includes(text), timeout });
const menu = (kind, timeout = 10_000) =>
  page.waitForSelector(kind ? `#menu[data-kind="${kind}"]` : "#menu:not([data-kind])", { state: "attached", timeout });
const textOf = (selector) => page.textContent(selector);
const bestShown = () => textOf(`#panel button:nth-of-type(${track}) b`);

const open = async () => {
  const ready = waitLog("mtb3d: bereit", 60_000);
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await ready;
  await page.mouse.click(1, 1);
  await page.waitForSelector('#title[data-state="menu"]', { state: "attached" });
};

try {
  await mkdir(shots, { recursive: true });
  await open();
  check((await bestShown()) === "", "Bestzeit steht schon vor der ersten Fahrt da");
  await page.keyboard.press(`Digit${track}`);
  await page.waitForSelector("#title.gone", { state: "attached" });
  await page.keyboard.press("F8");
  await page.waitForTimeout(500);
  await shot(`20-countdown-${track}`);
  await page.waitForTimeout(8_000);

  // In der Pause steht alles, auch die Uhr: zweimal dasselbe Bild.
  await page.keyboard.press("Escape");
  await menu("pause");
  await page.waitForTimeout(600);
  await shot(`21-pause-${track}`);
  // Ohne den Streifen links oben, dort zählt im Dev-Build die Bildrate weiter.
  const clip = { x: 0, y: 60, width: 1280, height: 660 };
  const clock = { x: 1000, y: 0, width: 280, height: 60 };
  const still = async () => [await page.screenshot({ clip }), await page.screenshot({ clip: clock })];
  const before = await still();
  await page.waitForTimeout(2_000);
  const after = await still();
  check(before.every((part, i) => part.equals(after[i])), "In der Pause bewegt sich etwas");
  await page.keyboard.press("Escape");
  await menu("");
  // Anderes Fenster im Vordergrund: Pause von selbst.
  await page.evaluate(() => dispatchEvent(new Event("blur")));
  await menu("pause");
  await page.keyboard.press("Enter");
  await menu("");

  // Autopilot: rund 13 m/s, der längste Trail dauert 4:33.
  const limit = { 5: 330_000, 6: 240_000 }[track] ?? 130_000;
  const timed = waitLog("mtb3d: Zeit", limit);
  timed.catch(() => {});
  await menu("result", limit);
  const time = /Zeit (\d+:\d\d,\d\d)/.exec((await timed).text())?.[1];
  await page.waitForTimeout(300);
  await shot(`22-ziel-${track}`);
  console.log(`Trail ${track}: ${time}, ${(await page.$$("#menu tr")).length} Zeiten`);
  check((await textOf("#menu .time")) === time, "Ergebnis zeigt eine andere Zeit");
  check((await textOf("#menu h2")).includes("erste Bestzeit"), "Erste Fahrt ist keine Bestzeit");
  check((await textOf("#menu .hint")) === "", "Bestzeit wurde nicht gespeichert");
  check((await textOf("#menu tr:last-child td:nth-child(2)")) === time, "Letzte Zwischenzeit ist nicht die Zielzeit");

  // Die Bestzeit steht in der Auswahl, auch nach dem Neuladen.
  await page.waitForTimeout(700);
  await page.keyboard.press("Escape");
  await page.waitForSelector("#title:not(.gone)");
  await page.waitForTimeout(700);
  check((await bestShown()) === time, `Auswahl zeigt „${await bestShown()}“ statt ${time}`);
  await open();
  check((await bestShown()) === time, "Bestzeit ist nach dem Neuladen weg");
  await shot(`23-auswahl-${track}`);

  // Versetzt fährt man ohne Wertung ins Ziel.
  await page.keyboard.press(`Digit${track}`);
  await page.waitForSelector("#title.gone", { state: "attached" });
  await page.waitForTimeout(500);
  await page.keyboard.press("Digit0");
  await menu("result", 30_000);
  check((await textOf("#menu h2")).includes("ohne Wertung"), "Abkürzung wurde gewertet");
  await shot(`24-ohne-wertung-${track}`);
  await page.waitForTimeout(700);
  await page.keyboard.press("Enter");
  await menu("");
} catch (error) {
  errors.push(error.message);
  await shot("29-fehler").catch(() => {});
}
await browser.close();
server.close();
if (errors.length) {
  console.error(`Fehler (${errors.length}):\n  ${errors.slice(0, 10).join("\n  ")}`);
  process.exit(1);
}
console.log("OK: Zeitfahren");
