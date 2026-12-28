// Kurzer Lauf in WebKit (Technik von Safari): Fehler, Kampf 1-5, Bild. Der Testspieler steuert direkt.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { TABLET, serve, shots } from './helpers.mjs';

const { webkit } = createRequire(import.meta.url)('playwright');
const server = await serve(), browser = await webkit.launch();
const sets = { 1: ['bow', 'flare', 'knife', 'smoke'], 3: ['shotgun', 'smg', 'katana', 'medkit'], 5: ['sniper', 'revolver', 'chainsaw', 'frost'] };
await Promise.all([1, 3, 5].map(async (form) => {
  const [primary, secondary, melee, gadget] = sets[form];
  const context = await browser.newContext({ ...TABLET, deviceScaleFactor: 1 });
  await context.addInitScript((m) => localStorage.setItem('peers-kampfarena', JSON.stringify(m)), { tutorialDone: true, difficulty: 'leicht', keys: 9, owned: sets[form], loadout: { primary, secondary, melee, gadget } });
  const page = await context.newPage(), problems = [];
  page.on('pageerror', (e) => problems.push(String(e)));
  await page.goto(`${server.url}#kampf${form}`);
  await page.waitForFunction(() => document.querySelector('#menuLine').textContent);
  await page.tap('#toShop');
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${shots}/webkit-shop${form}.jpg`, type: 'jpeg', quality: 70 });
  assert.equal(await page.locator('.card.worn').count(), 4);
  await page.tap('#shopStart');
  await page.evaluate(async () => {
    const { Bot, SKILLS } = await import('/tools/bot.mjs');
    const bot = new Bot(SKILLS.geuebt, 3), k = window.kampfarena;
    // Ein Gedankenschritt je Spielschritt, denn ohne GPU gibt es hier nur wenige Bilder.
    const step = k.round.step.bind(k.round);
    k.round.step = () => step(bot.input(k.round));
    k.speed = 4;
    window.used = new Set();
    setInterval(() => { const p = k.round.player; window.used.add(p.weapons[p.slot].id); }, 50);
  });
  await page.waitForFunction(() => window.kampfarena.round.phase === 'fight', null, { timeout: 20000 });
  // In Spielzeit warten, nicht in Uhrzeit: Ohne GPU läuft WebKit hier langsam.
  await page.waitForFunction(() => window.kampfarena.round.stats.shots > 0 && window.kampfarena.round.stats.fightTime > 25, null, { timeout: 60000 });
  await page.screenshot({ path: `${shots}/webkit${form}.jpg`, type: 'jpeg', quality: 70 });
  const s = await page.evaluate(() => ({ ...window.kampfarena.round.stats, byWeapon: null, deaths: null, used: [...window.used] }));
  assert.deepEqual(problems, []);
  assert.ok(s.shots > 3 && s.damage > 0, JSON.stringify(s));
  console.log(`ok WebKit Kampf ${form} mit ${sets[form].join(', ')}: ${s.shots} Angriffe, ${Math.round(s.damage)} Schaden, in der Hand: ${s.used.join(', ')}`);
}));
await browser.close();
server.close();
