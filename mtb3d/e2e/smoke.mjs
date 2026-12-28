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
import { existsSync } from "node:fs";
import { readFile, mkdir, writeFile } from "node:fs/promises";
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
// Ohne Offline-Speicher: Der Test hält unten die Musik zurück, aus dem Speicher käme sie trotzdem.
const page = await browser.newPage({
  viewport: gpu ? { width: 1920, height: 1080 } : { width: 960, height: 540 },
  serviceWorkers: "block",
});
// Merkt sich die Länge jedes einzeln gespielten Tons. Daran sind Landung und Sturz zu erkennen.
await page.addInitScript(() => {
  window.played = [];
  // Der Freilauf ist die einzige Schleife von 1,5 s. Hinter ihr liegen Filter und Lautstärke.
  window.freewheel = () => window.ratchet?.next.next.gain.value ?? 0;
  const start = AudioBufferSourceNode.prototype.start;
  AudioBufferSourceNode.prototype.start = function (...when) {
    if (!this.loop) window.played.push(this.buffer.duration);
    else if (Math.abs(this.buffer.duration - 1.5) < 0.001) window.ratchet = this;
    return start.apply(this, when);
  };
});
const played = () => page.evaluate(() => window.played.splice(0));
// Hört am Ausgang des Spiels mit: Lautstärke gesamt und getrennt nach tief und hell.
await page.addInitScript(() => {
  const connect = AudioNode.prototype.connect;
  AudioNode.prototype.connect = function (target, ...rest) {
    this.next = target;
    if (target instanceof AudioDestinationNode) {
      const tap = new AnalyserNode(this.context, { fftSize: 2048, smoothingTimeConstant: 0 });
      connect.call(this, tap);
      window.soundLevels = () => {
        const wave = new Float32Array(tap.fftSize);
        const bins = new Float32Array(tap.frequencyBinCount);
        tap.getFloatTimeDomainData(wave);
        tap.getFloatFrequencyData(bins);
        const hz = this.context.sampleRate / tap.fftSize;
        const band = (from, to) => {
          let sum = 0;
          for (let i = Math.ceil(from / hz); i < to / hz; i++) sum += 10 ** (bins[i] / 10);
          return Math.sqrt(sum);
        };
        return {
          state: this.context.state,
          rms: Math.sqrt(wave.reduce((a, v) => a + v * v, 0) / wave.length),
          peak: wave.reduce((a, v) => Math.max(a, Math.abs(v)), 0),
          low: band(20, 250),
          mid: band(250, 1000),
          high: band(1500, 6000),
          clicks: window.freewheel(),
        };
      };
    }
    return connect.call(this, target, ...rest);
  };
});
/// Mittelt den Ton über eine Weile und liefert auch jede Einzelmessung.
const listen = (ms) =>
  page.evaluate(async (ms) => {
    if (!window.soundLevels) return null;
    const all = [];
    for (const end = performance.now() + ms; performance.now() < end; ) {
      all.push({ t: performance.now(), ...window.soundLevels() });
      await new Promise((ok) => setTimeout(ok, 25));
    }
    const mean = (key) => all.reduce((a, s) => a + s[key], 0) / all.length;
    return {
      state: all.at(-1).state,
      rms: mean("rms"),
      peak: Math.max(...all.map((s) => s.peak)),
      low: mean("low"), mid: mean("mid"), high: mean("high"),
      all,
    };
  }, ms);
const expect = (ok, text) => {
  if (!ok) errors.push(`Ton: ${text}`);
};
const levels = {};
// Musik, Töne und Titelbild liegen nicht im öffentlichen Repo. Ohne sie muss das Spiel genauso laufen.
const has = (file) => existsSync(join(root, "assets", file));
const music = has("music/title.mp3") && has("music/abschnitt1.mp3");
const sounds = has("sounds/crash_tumble.mp3") && has("sounds/landing_soft.mp3") && has("sounds/forest.mp3");
const isLanding = (seconds) => seconds > 0.4 && seconds < 0.7;
const isCrash = (seconds) => seconds > 0.95 && seconds < 2;
const isCheer = (seconds) => seconds > 3;
const isJingle = (seconds) => Math.abs(seconds - 2.4) < 0.01;
const allowed = (url) => url.endsWith("/title/title.webp") && !has("title/title.webp");
const errors = [];
const logs = [];
page.on("console", (msg) => {
  logs.push(`[${msg.type()}] ${msg.text()}`);
  if (msg.type() === "error" && !allowed(msg.location().url)) errors.push(msg.text());
});
page.on("pageerror", (err) => {
  if (!String(err).includes("Using exceptions for control flow")) errors.push(String(err));
});
page.on("response", (r) => r.status() >= 400 && !allowed(r.url()) && errors.push(`${r.status()} ${r.url()}`));
// Die Musik der Trails wartet, bis die Fahrgeräusche gemessen sind.
let playMusic;
const musicAllowed = new Promise((ok) => (playMusic = ok));
await page.route("**/assets/music/*", async (route) => {
  if (!route.request().url().endsWith("/title.mp3")) await musicAllowed;
  await route.continue().catch(() => {});
});

// Der Wald wartet, bis Stille und Countdown gemessen sind.
let playForest;
const forestAllowed = new Promise((ok) => (playForest = ok));
await page.route("**/assets/sounds/forest.mp3", async (route) => {
  await forestAllowed;
  await route.continue().catch(() => {});
});

const waitLog = (text, timeout) =>
  page.waitForEvent("console", { predicate: (m) => m.text().includes(text), timeout });
// Während des Ladens verweigert Chromium das Bild manchmal, dann bis zu zweimal neu versuchen.
const shot = async (name) => {
  for (let left = 2; ; left--) {
    try {
      return await page.screenshot({ path: join(shots, `${name}.png`), timeout: 120_000 });
    } catch (error) {
      if (left === 0 || !error.message.includes("Unable to capture screenshot")) throw error;
      console.log(`Hinweis: Bild ${name} noch einmal`);
      await new Promise((ok) => setTimeout(ok, 500));
    }
  }
};

const titleState = (state) =>
  page.waitForSelector(`#title[data-state="${state}"]`, { state: "attached", timeout: 30_000 });

let failed = false;
try {
  await mkdir(shots, { recursive: true });
  const ready = waitLog("mtb3d: bereit", 120_000);
  // Der Ladebalken darf nur vorwärts laufen und muss Download und Dateien zeigen.
  await page.addInitScript(() => {
    window.loadSteps = [];
    for (const name of ["mtb3d-download", "mtb3d-progress"]) {
      addEventListener(name, (e) => window.loadSteps.push([name, Number(e.detail)]));
    }
  });
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await shot("00-laden");
  await ready;
  await titleState("press");
  const steps = await page.evaluate(() => window.loadSteps);
  for (const name of ["mtb3d-download", "mtb3d-progress"]) {
    const shares = steps.filter(([n]) => n === name).map(([, share]) => share);
    const rising = shares.every((share, i) => i === 0 || share >= shares[i - 1]);
    if (shares.length < 3 || !rising || shares.at(-1) !== 1) errors.push(`Ladebalken ${name}: ${shares.length} Schritte bis ${shares.at(-1)}`);
  }
  expect((await listen(50)) === null, "läuft schon vor der ersten Eingabe");
  await shot("00-titel");

  // Titelbild: Der erste Klick bringt Musik und Auswahl. Bis dahin steht das Bike.
  await page.mouse.click(1, 1);
  await titleState("menu");
  await page.waitForTimeout(2_500);
  levels.titel = await listen(1_500);
  expect(!music || levels.titel?.rms > 0.015, "keine Titelmusik");
  await page.keyboard.press("ArrowDown");
  await shot("00-auswahl");
  // Der Schriftzug im Titelbild reicht bis ein Drittel der Höhe.
  const top = await page.evaluate(() => document.querySelector("#panel .menu").getBoundingClientRect().top / innerHeight);
  if (top < 0.33) errors.push(`Auswahl verdeckt den Schriftzug, sie beginnt bei ${(top * 100).toFixed(0)} %`);
  // Zweiter Eintrag, denn an Abschnitt 1 hängen die Checks unten.
  await page.keyboard.press("Enter");
  await page.waitForSelector("#title.gone", { state: "attached", timeout: 10_000 });
  // Die Titelmusik blendet aus, und der Startton des Countdowns verklingt.
  await page.waitForTimeout(4_000);
  await shot("01-start");
  levels.stand = await listen(500);
  // Freilauf: Beim Anfahren greift er und schweigt, ohne Treten klickt er.
  await page.keyboard.down("KeyW");
  await page.waitForTimeout(1_200);
  const pedalling = await page.evaluate(() => window.freewheel());
  await page.keyboard.up("KeyW");
  await page.waitForTimeout(400);
  const coasting = await page.evaluate(() => window.freewheel());
  console.log(`Freilauf: beim Treten ${pedalling.toFixed(3)}, beim Rollen ${coasting.toFixed(3)}`);
  expect(pedalling < 0.02 && coasting > 0.1, "Freilauf klickt falsch");
  await page.keyboard.down("KeyW");
  await page.waitForTimeout(1_800);
  levels.fahrt = await listen(800);
  await page.keyboard.press("KeyM");
  await page.waitForTimeout(400);
  levels.stumm = await listen(300);
  await page.keyboard.press("KeyM");
  expect(levels.fahrt?.state === "running", "läuft nach dem Klick nicht");
  expect(levels.fahrt?.rms > 0.0005, "beim Fahren zu leise");
  expect(levels.stand?.rms < levels.fahrt?.rms * 0.3, "im Stand zu laut");
  expect(levels.stumm?.rms < 0.00005, "Taste M schaltet nicht stumm");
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
    // Table bei 168 m: am Boden rollt es, in der Luft bleibt nur der Wind.
    await page.keyboard.press("Digit2");
    levels.sprung = await listen(8_000);
    const lows = levels.sprung.all.map((s) => s.low);
    // Leiseste Viertelsekunde im tiefen Bereich. Ganz still wird es dort nicht, der Wind bleibt.
    const quiet = lows.slice(0, -10).map((_, i) => lows.slice(i, i + 10).reduce((x, v) => x + v) / 10);
    expect(Math.min(...quiet) < levels.sprung.low * 0.35, "Rollen verstummt im Sprung nicht");
    const inAir = quiet.indexOf(Math.min(...quiet));
    expect(levels.sprung.all[inAir + 5].clicks > 0.1, "Freilauf schweigt im Sprung");
    expect(levels.sprung.rms > levels.fahrt.rms, "wird mit dem Tempo nicht lauter");
    // Backflip am Table mit dem Autopiloten (F8) und gehaltener Taste E. Danach misslingt einer
    // an den Wellen, und der Controller vibriert. Er ist nachgebildet und nur in diesem Moment da,
    // denn das Spiel selbst verlangt einen echten.
    await page.evaluate(() => {
      window.rumbles = [];
      const vibrationActuator = { playEffect: async (...effect) => window.rumbles.push(effect) };
      const real = navigator.getGamepads.bind(navigator);
      navigator.getGamepads = () =>
        window.event?.type === "mtb3d-crash" ? [{ vibrationActuator }, null] : real();
    });
    // Checkpoint 2 führt zum Table, Checkpoint 5 zum Drop, der für eine Drehung zu klein ist.
    const flip = async (checkpoint, approach) => {
      await page.keyboard.press(`Digit${checkpoint}`);
      await page.keyboard.press("F8");
      await page.waitForTimeout(approach);
      await page.keyboard.down("KeyE");
      for (let i = 0; i < 5; i++) {
        await page.waitForTimeout(300);
        await shot(`09-flip-${checkpoint}-${i}`);
      }
      await page.waitForTimeout(500);
      await page.keyboard.up("KeyE");
      await page.keyboard.press("F8");
      return page.evaluate(() => window.rumbles.splice(0));
    };
    await played();
    const landed = await flip(2, 4_000);
    if (landed.length) errors.push("Backflip am Table misslingt");
    let heardSounds = await played();
    console.log(`Töne am Table: ${heardSounds.map((d) => d.toFixed(2))}`);
    expect(heardSounds.some(isLanding) === sounds, `Landung klingt falsch: ${heardSounds}`);
    expect(!heardSounds.some(isCrash), "Sturzton ohne Sturz");
    expect(!heardSounds.some(isJingle), "Jingle schon beim einfachen Backflip");
    const falls = await flip(5, 2_300);
    const [effect] = falls;
    if (effect?.[0] !== "dual-rumble" || !(effect[1].strongMagnitude >= 0.7 && effect[1].weakMagnitude >= 0.7)) errors.push("Controller vibriert beim Sturz nicht");
    heardSounds = await played();
    // Je Sturz ein Ton und eine Vibration.
    expect(heardSounds.filter(isCrash).length === (sounds ? falls.length : 0), `${falls.length} Stürze klingen falsch: ${heardSounds}`);
    // Jubel: kurz vor dem Ziel einmal und an der Ziellinie noch einmal.
    await page.keyboard.press("Digit0");
    await page.keyboard.press("F8");
    levels.jubel = await listen(8_000);
    await page.keyboard.press("F8");
    heardSounds = await played();
    console.log(`Töne am Ziel: ${heardSounds.map((d) => d.toFixed(2))}`);
    expect(heardSounds.filter(isCheer).length === (sounds ? 2 : 0), `Jubel klingt falsch: ${heardSounds}`);
    // Musik: Am Start steht das Bike, zu hören ist nur das Stück. Jeder Trail hat ein eigenes.
    await page.keyboard.press("Enter");
    // Countdown: drei Schläge und ein langer Ton zum Start, noch ohne Musik.
    levels.countdown = await listen(3_400);
    const heard = levels.countdown.all.map((s) => s.rms > levels.countdown.peak * 0.12);
    const tones = heard.filter((on, i) => on && !heard[i - 1] && !heard[i - 2]).length;
    expect(tones === 4, `Countdown hat ${tones} statt 4 Töne`);
    playMusic();
    await page.waitForTimeout(2_500);
    levels.musik = await listen(2_000);
    expect(!music || levels.musik.rms > 0.015, "keine Musik");
    await page.keyboard.press("KeyM");
    await page.waitForTimeout(800);
    levels.musikStumm = await listen(300);
    expect(levels.musikStumm.rms < 1e-4, "M schaltet die Musik nicht stumm");
    await page.keyboard.press("KeyM");
    // Doppelter Backflip an der ersten Schanze nach Checkpoint 3: Der Autopilot (F8) fährt, dazu
    // Absprung und zweimal E. Das Zeitfenster ist rund 0,13 s breit, deshalb bis zu vier Versuche.
    const doubleFlip = async () => {
      await page.keyboard.press("F8");
      let jingles = [];
      for (let i = 0; i < 4 && !jingles.length; i++) {
        await played();
        await page.keyboard.press("Digit3");
        await page.waitForTimeout(4_200);
        await page.keyboard.down("Space");
        await page.waitForTimeout(830);
        await page.keyboard.up("Space");
        await page.waitForTimeout(70);
        await page.keyboard.down("KeyE");
        await page.waitForTimeout(330);
        await page.keyboard.up("KeyE");
        await page.waitForTimeout(100);
        await page.keyboard.down("KeyE");
        await page.waitForTimeout(1_600);
        await shot("10-doppel");
        await page.keyboard.up("KeyE");
        jingles = (await played()).filter(isJingle);
        console.log(`Doppelter Backflip, Versuch ${i + 1}: ${jingles.length} Jingle`);
      }
      await page.keyboard.press("F8");
      expect(jingles.length === 1, `${jingles.length} Jingles beim doppelten Backflip`);
    };
    // Alle Strecken durchschalten, je zwei Blicke. Danach läuft der Testhang.
    for (const name of ["Flowtrail", "Steilhang", "Große Abfahrt", "Luftlinie", "Talschuss", "Testhang", "Pumptrack"]) {
      const shown = waitLog(`Strecke ${name}`, 10_000);
      await page.keyboard.press("Digit9");
      await shown;
      // Erst nach den Tönen des Countdowns messen.
      await page.waitForTimeout(3_400);
      if (levels.musik) {
        const l = (levels[`musik ${name}`] = await listen(1_000));
        if (music) expect(l.rms > 0.015 === (name !== "Testhang"), `falsche Musik auf ${name}`);
      }
      if (name === "Testhang") {
        // Ohne Musik und in der Pause bleibt nur der Wald.
        await page.keyboard.press("Escape");
        await page.waitForTimeout(1_000);
        levels.ohneWald = await listen(300);
        playForest();
        await page.waitForTimeout(2_500);
        levels.wald = await listen(2_000);
        await page.keyboard.press("Escape");
        expect(levels.ohneWald.rms < 1e-3, "in der Pause nicht still");
        expect(levels.wald.rms > 0.003 === sounds, "Wald klingt falsch");
      }
      const file = `05-${name.toLowerCase().replace(" ", "-")}`;
      await shot(file);
      await page.keyboard.press("Digit5");
      await page.waitForTimeout(1_600);
      await shot(`${file}-5`);
      if (name === "Luftlinie") await doubleFlip();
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
  // Über die Pause zurück zum Titelbild und mit der Taste 3 auf den Flowtrail.
  playMusic();
  playForest();
  await page.keyboard.down("KeyW");
  await page.waitForTimeout(1_000);
  await page.keyboard.up("KeyW");
  await page.keyboard.press("Escape");
  await page.waitForSelector('#menu[data-kind="pause"]', { state: "attached", timeout: 10_000 });
  await shot("08-pause");
  await page.keyboard.press("KeyT");
  await page.waitForSelector("#title:not(.gone)", { timeout: 10_000 });
  await page.waitForTimeout(700);
  await shot("08-zurueck");
  const chosen = waitLog("Strecke Flowtrail", 15_000);
  await page.keyboard.press("Digit3");
  await chosen;
  await page.waitForSelector("#title.gone", { state: "attached", timeout: 10_000 });
  await page.waitForTimeout(1_500);
  await shot("08-flowtrail");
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

for (const [name, l] of Object.entries(levels)) {
  if (!l) continue;
  const n = (v) => v.toFixed(5);
  console.log(
    `Ton ${name}: gesamt ${n(l.rms)}, Spitze ${n(l.peak)}, tief ${n(l.low)}, mittel ${n(l.mid)}, hell ${n(l.high)}`,
  );
  expect(l.peak < 0.95, `${name} übersteuert`);
}
if (levels.sprung) await writeFile(join(shots, "ton-sprung.json"), JSON.stringify(levels.sprung.all));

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
