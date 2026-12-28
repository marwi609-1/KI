// Stellt das iPad mit Controller nach: Touch ohne Maus, Größe eines iPads, simuliertes Gamepad.
// Prüft Tippen, Ton, Hinweise, Belegung, Auswahl, Fahren, Pause und die Meldung nach einem
// Neuladen.
// Chromium ist nicht Safari: Speicher, Bildrate und Belegung zeigt nur das echte Gerät.
//
// Aufruf aus mtb3d/:  node e2e/ipad.mjs <dist-Verzeichnis>
// Nutzt die echte GPU. Playwright muss auffindbar sein, siehe smoke.mjs.

import { createServer } from "node:http";
import { readFile, mkdir } from "node:fs/promises";
import { extname, join, normalize, resolve } from "node:path";
import { createRequire } from "node:module";

const { chromium } = createRequire(import.meta.url)("playwright");
const root = resolve(process.argv[2] ?? "dist");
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
const context = await browser.newContext({
  viewport: { width: 1194, height: 834 }, deviceScaleFactor: 1, hasTouch: true, isMobile: true,
});
const page = await context.newPage();
const errors = [];
page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
page.on("pageerror", (e) => String(e).includes("control flow") || errors.push(String(e)));
const check = (ok, text) => ok || errors.push(text);

// Controller, der erst nach `connect()` da ist. `press(Nummer, an)` drückt einen Knopf.
await page.addInitScript(() => {
  Object.defineProperty(navigator, "standalone", { value: false }); // Safari, nicht vom Home-Bildschirm
  window.audio = [];
  const Original = AudioContext;
  window.AudioContext = class extends Original {
    constructor(...args) {
      super(...args);
      window.audio.push(this);
    }
  };
  const state = Array.from({ length: 17 }, () => ({ pressed: false, value: 0 }));
  const buttons = state.map((s) => Object.create(GamepadButton.prototype, {
    pressed: { get: () => s.pressed }, touched: { get: () => s.pressed }, value: { get: () => s.value },
  }));
  const pad = Object.create(Gamepad.prototype, {
    id: { value: "Joy-Con (L/R) Extended Gamepad" }, index: { value: 0 }, connected: { value: true }, mapping: { value: "standard" },
    axes: { value: [0, 0, 0, 0] }, buttons: { value: buttons }, timestamp: { get: () => performance.now() },
    vibrationActuator: { value: null },
  });
  let connected = false;
  navigator.getGamepads = () => [connected ? pad : null, null, null, null];
  window.connect = (on) => {
    connected = on;
    const event = new Event(on ? "gamepadconnected" : "gamepaddisconnected");
    Object.defineProperty(event, "gamepad", { value: pad });
    dispatchEvent(event);
  };
  window.press = (i, on) => Object.assign(state[i], { pressed: on, value: on ? 1 : 0 });
});
const push = async (i, ms = 150) => {
  await page.evaluate((i) => press(i, true), i);
  await page.waitForTimeout(ms);
  await page.evaluate((i) => press(i, false), i);
  await page.waitForTimeout(150);
};
const text = (selector) => page.locator(selector).first().textContent();
const shot = (name) => page.screenshot({ path: join(shots, `${name}.png`) });
const kind = () => page.evaluate(() => document.getElementById("menu").dataset.kind ?? "");
const loaded = () => page.waitForSelector('#title[data-state="press"]', { state: "attached", timeout: 90000 });
await mkdir(shots, { recursive: true });

try {
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await loaded();
  await page.waitForTimeout(700);
  check((await text(".press")) === "Einmal auf den Bildschirm tippen", "Aufforderung zum Tippen fehlt");
  check((await text(".keys")).includes("Bluetooth"), "Hinweis auf den Controller fehlt");
  check(await page.locator("#home").isVisible(), "Hinweis auf den Home-Bildschirm fehlt");
  await page.evaluate(() => connect(true));
  await push(0);
  check((await page.getAttribute("#title", "data-state")) === "press", "Knopf überspringt das Tippen, das Spiel bliebe stumm");
  await page.touchscreen.tap(600, 300);
  await page.waitForSelector('#title[data-state="menu"]', { state: "attached", timeout: 5000 });
  await page.waitForTimeout(700);
  check((await page.evaluate(() => audio[0]?.state)) === "running", "Ton läuft nach dem Tippen nicht");
  check((await text(".keys")).startsWith("Controller verbunden"), "Controller wird nicht gemeldet");
  await shot("ipad-auswahl");

  // Safari meldet Joy-Con nach dem Buchstaben: A = 0, B = 1. Im Spiel gilt die Lage.
  const seen = () => page.evaluate(() =>
    navigator.getGamepads()[0].buttons.flatMap((b, i) => (b.pressed ? [i] : [])).join());
  const reported = async (i) => {
    await page.evaluate((i) => press(i, true), i);
    const roles = await seen();
    await page.evaluate((i) => press(i, false), i);
    return roles;
  };
  // Hier zählt nur die Umrechnung. Ohne Pause dazwischen sieht die Auswahl den Druck nicht.
  const swapped = await page.evaluate(() => [0, 1, 2, 3].map((i) => {
    press(i, true);
    const role = navigator.getGamepads()[0].buttons.findIndex((b) => b.pressed);
    press(i, false);
    return role;
  }).join());
  check(swapped === "1,0,3,2", `A/B und X/Y falsch zugeordnet: ${swapped}`);

  // Einrichten mit einem Controller, der ZR als Start meldet (9) und Plus als 16.
  await page.locator("#setup-open").tap();
  // Taste, die das iPad zu einem Knopfdruck mitschickt: darf das Einrichten nicht schließen.
  await page.evaluate(() => {
    press(9, true);
    dispatchEvent(new KeyboardEvent("keydown", { code: "Escape", key: "Escape" }));
  });
  await page.waitForTimeout(150);
  await page.evaluate(() => press(9, false));
  await page.waitForTimeout(150);
  check((await text("#setup h2")).includes("Bremsen"), "Mitgeschickte Taste stört das Einrichten");
  await push(9);
  check((await text("#setup small")).includes("schon"), "Doppelt vergebener Knopf wird nicht gemeldet");
  for (const i of [6, 1, 0, 2, 16]) await push(i);
  check((await text("#setup h2")).includes("eingerichtet"), "Einrichten endet nicht");
  await shot("ipad-einrichten");
  // Übersprungene Funktionen behalten ihren üblichen Knopf.
  await page.locator('[data-setup="restart"]').tap();
  await push(9);
  await push(6);
  for (let i = 0; i < 4; i++) await page.locator('[data-setup="skip"]').tap();
  check((await text("#setup h2")).includes("eingerichtet"), "Überspringen endet nicht");
  check((await reported(1)) === "0", "Übersprungene Funktion verliert ihren Knopf");
  await page.waitForTimeout(400);
  await page.locator('[data-setup="restart"]').tap();
  for (const i of [9, 6, 1, 0, 2, 16]) await push(i);
  const taught = [];
  for (const i of [9, 6, 1, 0, 2, 16, 7]) taught.push(await reported(i));
  check(taught.join(" ") === "7 6 0 1 3 9 ", `Eigene Belegung falsch: ${taught.join(" ")}`);
  // Ein Tipp direkt nach einem Knopfdruck zählt absichtlich nicht.
  await page.waitForTimeout(400);
  await page.locator('[data-setup="close"]').tap();
  await page.waitForTimeout(300);

  await push(1);
  await page.waitForSelector("#title.gone", { state: "attached", timeout: 20000 });
  await page.waitForTimeout(1500);
  await shot("ipad-start");
  // Zum Druck auf den Trigger kommen Tipp, Taste, Fokuswechsel und ein kurzer Aussetzer.
  await page.evaluate(() => {
    press(9, true);
    const game = document.getElementById("game");
    game.dispatchEvent(new PointerEvent("pointerup", { bubbles: true, pointerType: "mouse" }));
    game.dispatchEvent(new KeyboardEvent("keydown", { code: "Escape", key: "Escape", bubbles: true }));
    dispatchEvent(new Event("blur"));
    dispatchEvent(new Event("gamepaddisconnected"));
  });
  await page.waitForTimeout(5000);
  // Fokuswechsel ohne gemeldeten Knopf, so kommt er auf dem echten iPad an.
  await page.evaluate(() => {
    document.getElementById("game").blur();
    dispatchEvent(new Event("blur"));
  });
  await page.waitForTimeout(1000);
  check(await page.evaluate(() => document.activeElement?.id === "game"), "Fokus kommt nicht zurück");
  await shot("ipad-fahrt");
  await page.evaluate(() => press(9, false));
  check((await kind()) === "", "Unterwegs ist ein Menü offen");
  await push(16);
  check((await kind()) === "pause", "Start-Knopf hält nicht an");
  await push(16);
  check((await kind()) === "", "Start-Knopf setzt nicht fort");
  await page.touchscreen.tap(600, 300);
  await page.waitForTimeout(300);
  check((await kind()) === "pause", "Tippen hält nicht an");
  await page.locator("#menu button").first().tap();
  await page.waitForTimeout(300);
  check((await kind()) === "", "Tippen auf „Weiter“ setzt nicht fort");
  await page.evaluate(() => connect(false));
  await page.waitForTimeout(1000);
  check((await kind()) === "pause", "Verlorener Controller hält nicht an");

  // Ein Absturz meldet kein `pagehide`, deshalb bleibt der Merker stehen. Hier von Hand gesetzt.
  await page.reload();
  await loaded();
  check(!(await text(".press")).includes("neu geladen"), "Meldung trotz normalem Neuladen");
  await page.evaluate(() => connect(true));
  check((await reported(9)) === "7", "Eigene Belegung übersteht das Neuladen nicht");
  await page.evaluate(() => addEventListener("pagehide", () => sessionStorage.setItem("mtb3d.riding", "1")));
  await page.reload();
  await loaded();
  check((await text(".press")).includes("neu geladen"), "Meldung nach Absturz fehlt");
} catch (e) {
  errors.push(e.message);
  await shot("ipad-fehler");
}
await browser.close();
server.close();
console.log(errors.length ? "FEHLER:\n" + errors.join("\n") : "OK: iPad nachgestellt");
process.exit(errors.length ? 1 : 0);
