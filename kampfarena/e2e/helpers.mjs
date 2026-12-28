// Gemeinsames für die Browser-Tests: kleiner Webserver und echte Mehrfinger-Berührungen.
// Playwright muss auffindbar sein, z. B. NODE_PATH=/pfad/zu/node_modules node e2e/...
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { readFile, mkdir } from 'node:fs/promises';
import { extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';

export const { chromium } = createRequire(import.meta.url)('playwright');
export const root = fileURLToPath(new URL('..', import.meta.url));
export const shots = join(root, 'screenshots');
await mkdir(shots, { recursive: true });
const types = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.woff2': 'font/woff2', '.png': 'image/png', '.webmanifest': 'application/manifest+json' };

export async function serve(folder = root) {
  const server = createServer(async (req, res) => {
    const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname));
    const file = join(folder, path.endsWith('/') ? `${path}index.html` : path);
    try { res.writeHead(200, { 'content-type': types[extname(file)] ?? 'application/octet-stream' }).end(await readFile(file)); } catch { res.writeHead(404).end(); }
  });
  await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
  return { url: `http://127.0.0.1:${server.address().port}/`, close: () => { server.closeAllConnections(); server.close(); } };
}

export const TABLET = { viewport: { width: 1180, height: 820 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true };

export const GPU = { args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu-rasterization'] };

export async function openPage(browser, url, options = {}, memory = null) {
  const context = await browser.newContext({ ...TABLET, ...options });
  if (memory) await context.addInitScript((m) => { localStorage.getItem('peers-kampfarena') ?? localStorage.setItem('peers-kampfarena', JSON.stringify(m)); }, memory);
  const page = await context.newPage();
  page.problems = [];
  page.on('pageerror', (e) => page.problems.push(String(e)));
  page.on('console', (m) => m.type() === 'error' && page.problems.push(m.text()));
  await page.goto(url);
  await page.waitForFunction(() => window.kampfarena && !document.querySelector('#menu').hidden && document.querySelector('#menuLine').textContent);
  return page;
}

// Lässt den Testspieler mit zwei Daumen über echte Touch-Ereignisse spielen, bis `until` stimmt.
// Links laufen; rechts wischen zum Umschauen oder Feuer-Stick halten und dabei zielen.
export async function playByTouch(page, { skill = 'geuebt', seconds = 60, until = () => false, onTick = null }) {
  const cdp = await page.context().newCDPSession(page);
  await page.evaluate(async (s) => {
    const { Bot, SKILLS } = await import('/tools/bot.mjs');
    const { PLAYER } = await import('/src/balance.js');
    window.testBot = new Bot(SKILLS[s], 7);
    window.testEye = PLAYER.eye;
  }, skill);
  const fingers = new Map();
  const send = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
  // touchEnd nennt in Chromium genau die Finger, die losgelassen werden.
  const lift = (id) => { const p = fingers.get(id); fingers.delete(id); return p && send('touchEnd', [{ id, ...p }]); };
  const all = () => [...fingers].map(([id, p]) => ({ id, x: p.x, y: p.y }));
  const end = Date.now() + seconds * 1000;
  let done = false;
  while (Date.now() < end && !done) {
    const s = await page.evaluate(() => {
      const k = window.kampfarena;
      if (k.screen !== 'game') return { screen: k.screen };
      // Ein Gedankenschritt je Spielschritt, sonst reagiert er unmenschlich schnell.
      if (window.botRound !== k.round) {
        window.botRound = k.round;
        const step = k.round.step.bind(k.round);
        k.round.step = (pad) => { const w = window.testBot.input(k.round); w.slot ??= window.botWant?.slot; window.botWant = w; step(pad); };
      }
      const want = window.botWant ?? { mx: 0, my: 0, ax: 0, ay: 0, aiming: false }, { input } = k, p = k.round.player, r = k.round.robot;
      if (want.slot === p.slot) want.slot = null;
      // Weltrichtung in Stickrichtung umrechnen, gewünschten Blick in Fingerweg.
      const c = Math.cos(input.yaw), n = Math.sin(input.yaw), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));
      const def = p.weapons[p.slot].def, d = Math.hypot(r.x - p.x, r.y - p.y);
      const pitch = def.kind === 'throw' ? -Math.atan2(window.testEye, d) : Math.atan2(62 - window.testEye - p.z, d);
      const rad = { langsam: 0.0042, mittel: 0.0062, schnell: 0.0088 }[input.look] * input.friction;
      const slot = want.slot && document.querySelectorAll('#weapons button')[['primary', 'secondary', 'melee', 'gadget'].indexOf(want.slot)].getBoundingClientRect();
      return {
        screen: k.screen, aiming: want.aiming, phase: k.round.phase, score: k.round.score, w: innerWidth, h: innerHeight, r: input.radius,
        stick: { x: -want.mx * n + want.my * c, y: -(want.mx * c + want.my * n) }, moveHome: input.moveHome, fireHome: input.fireHome,
        look: { x: wrap((window.testBot.view ?? input.yaw) - input.yaw) / rad, y: -(pitch - input.pitch) / rad / 0.8 },
        tap: slot && { x: slot.x + slot.width / 2, y: slot.y + slot.height / 2 },
      };
    });
    if (s.screen !== 'game') break;
    if (s.tap && !fingers.has(2)) { fingers.set(2, s.tap); await send('touchStart', all()); await lift(2); }
    if (Math.hypot(s.stick.x, s.stick.y) > 0.1) {
      if (!fingers.has(0)) { fingers.set(0, { ...s.moveHome }); await send('touchStart', all()); }
      fingers.set(0, { x: s.moveHome.x + s.stick.x * s.r, y: s.moveHome.y + s.stick.y * s.r });
    } else await lift(0);
    const id = s.aiming ? 1 : 3;
    await lift(s.aiming ? 3 : 1);
    if (!fingers.has(id)) { fingers.set(id, s.aiming ? { ...s.fireHome } : { x: s.w * 0.7, y: s.h * 0.4 }); await send('touchStart', all()); }
    const limit = (v) => Math.max(-70, Math.min(70, v)), f = fingers.get(id), to = { x: f.x + limit(s.look.x), y: f.y + limit(s.look.y) };
    if (to.x < s.w * 0.46 || to.x > s.w - 4 || to.y < 4 || to.y > s.h - 4) await lift(id); // am Rand neu ansetzen
    else fingers.set(id, to);
    if (fingers.size) await send('touchMove', all());
    await page.waitForTimeout(8);
    await onTick?.(s);
    done = until(s);
  }
  for (const id of [...fingers.keys()]) await lift(id);
  await cdp.detach();
}
