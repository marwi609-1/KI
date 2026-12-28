// Misst Bildrate und Rechenzeit je Bild bei voller iPad-Auflösung (2360 x 1640), im wildesten Kampf.
//   node e2e/speed.mjs [CPU-Bremse, Vorgabe 4] [rauch: ständig zwei Rauchwolken im Bild]   Ersetzt keinen Test auf einem echten Tablet.
import { GPU, chromium, openPage, serve } from './helpers.mjs';

const slow = Number(process.argv[2] ?? 4), smoke = process.argv[3] === 'rauch', server = await serve();
const browser = await chromium.launch(GPU);
const page = await openPage(browser, `${server.url}#kampf5`, {}, { tutorialDone: true, difficulty: 'normal', ...(smoke && { owned: ['smoke', 'shotgun'], loadout: { primary: 'shotgun', gadget: 'smoke' } }) });
const gpu = await page.evaluate(() => { const g = document.createElement('canvas').getContext('webgl'); const i = g?.getExtension('WEBGL_debug_renderer_info'); return i ? g.getParameter(i.UNMASKED_RENDERER_WEBGL) : 'unbekannt'; });
await page.tap('#start');
await page.evaluate(async (smoky) => {
  const { Bot, SKILLS } = await import('/tools/bot.mjs');
  const bot = new Bot(SKILLS.mittel, 3), k = window.kampfarena;
  k.input.read = () => {
    const { round } = k, p = round.player, r = round.robot;
    p.hp = 100;
    if (smoky) round.clouds = [0.35, 0.8].map((f) => ({ x: p.x + (r.x - p.x) * f, y: p.y + (r.y - p.y) * f, z: 0, r: 190, t: 2, life: 7 }));
    return bot.input(round);
  };
}, smoke);
await page.waitForFunction(() => window.kampfarena.round.phase === 'fight', null, { timeout: 20000 });
const cdp = await page.context().newCDPSession(page);
await cdp.send('Emulation.setCPUThrottlingRate', { rate: slow });
const r = await page.evaluate(() => new Promise((done) => {
  const k = window.kampfarena, gaps = [], work = [];
  const render = k.view.render.bind(k.view);
  k.view.render = (...a) => { const t = performance.now(); render(...a); work.push(performance.now() - t); };
  let last = performance.now(); const start = last;
  const tick = (t) => {
    gaps.push(t - last); last = t;
    if (t - start < 12000) return requestAnimationFrame(tick);
    const q = (l, p) => l.sort((a, b) => a - b)[Math.floor(l.length * p)].toFixed(1);
    done({ bilderProSekunde: Math.round((1000 * gaps.length) / (t - start)), abstandMedian: q(gaps, 0.5), abstand95: q(gaps, 0.95), zeichnenMedian: q(work, 0.5), zeichnen95: q(work, 0.95), schaerfe: k.view.dpr });
  };
  requestAnimationFrame(tick);
}));
console.log(`GPU: ${gpu}\nCPU ${slow}x gebremst:`, r);
await browser.close();
server.close();
