// Prüft die App aus dist/: installierbar, Start ohne Netz, halbes und ganzes Update, Hilfe am iPad.
//   NODE_PATH=/pfad/zu/node_modules node e2e/pwa.mjs [webkit]   (vorher: npm run release)
import assert from 'node:assert/strict';
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { extname, join, normalize } from 'node:path';
import { gzipSync } from 'node:zlib';
import { pack } from '../tools/release.mjs';
import { GPU, TABLET, root, shots } from './helpers.mjs';

const engine = process.argv[2] === 'webkit' ? 'webkit' : 'chromium';
const site = mkdtempSync(join(tmpdir(), 'kampfarena-pwa-')); // Kopie, der Test ändert Dateien
cpSync(join(root, 'dist'), site, { recursive: true });

// Wie ein üblicher Webserver: Unterordner, gzip, ETag, Dateien dürfen eine Stunde im Browser liegen.
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.png': 'image/png', '.woff2': 'font/woff2' };
let down = false, sent = [];
const server = createServer((req, res) => {
  if (down) return req.socket.destroy();
  const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname));
  if (!path.startsWith('/arena/')) return res.writeHead(404).end();
  const name = path.slice(7) || 'index.html';
  try {
    const body = readFileSync(join(site, name)), etag = `"${createHash('sha256').update(body).digest('hex')}"`;
    const headers = { 'content-type': types[extname(name)] ?? 'application/octet-stream', etag, 'cache-control': 'max-age=3600' };
    if (req.headers['if-none-match'] === etag) return res.writeHead(304, headers).end();
    sent.push(name);
    if (/\.(js|css|html)$/.test(name)) return res.writeHead(200, { ...headers, 'content-encoding': 'gzip' }).end(gzipSync(body, { level: 1 }));
    return res.writeHead(200, headers).end(body);
  } catch { return res.writeHead(404).end(); }
});
await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
const url = `http://127.0.0.1:${server.address().port}/arena/?offline`;

const browser = await createRequire(import.meta.url)('playwright')[engine].launch(engine === 'chromium' ? GPU : {});
let failed = false;
const step = (text) => console.log(`ok    ${engine}: ${text}`);
try {
  const context = await browser.newContext({ ...TABLET, deviceScaleFactor: 1 });
  const page = await context.newPage(), problems = [];
  page.on('pageerror', (e) => problems.push(String(e)));
  const ready = () => page.waitForFunction(() => window.kampfarena && document.querySelector('#menuLine').textContent, null, { timeout: 30000 });
  await page.goto(url);
  await ready();
  await page.waitForSelector('#offline:not([hidden])', { timeout: 30000 });
  await page.waitForFunction(() => navigator.serviceWorker.controller);
  await page.waitForTimeout(500);
  assert.equal(await page.isVisible('#update'), false, 'beim ersten Besuch gibt es kein Update');
  if (engine === 'chromium') {
    // Chromes eigenes Urteil. Im Inkognito-Fenster des Tests ist nur dieser eine Einwand erlaubt.
    const cdp = await context.newCDPSession(page);
    const { installabilityErrors } = await cdp.send('Page.getInstallabilityErrors');
    assert.deepEqual(installabilityErrors.map((e) => e.errorId).filter((id) => id !== 'in-incognito'), []);
    const { errors } = await cdp.send('Page.getAppManifest');
    assert.deepEqual(errors, []);
    step('Chrome hält das Spiel für installierbar');
    await page.evaluate(() => { const e = new Event('beforeinstallprompt'); e.prompt = async () => { window.asked = true; }; dispatchEvent(e); });
    await page.tap('#install');
    assert.ok(await page.evaluate(() => window.asked));
    step('Knopf öffnet den Installier-Dialog (Dialog nachgestellt)');
  }

  await page.evaluate(() => { const s = window.kampfarena.saved; s.keys = 4; localStorage.setItem('peers-kampfarena', JSON.stringify({ ...s, tutorialDone: true })); });
  down = true;
  await page.reload();
  await ready();
  await page.tap('#start');
  await page.waitForFunction(() => window.kampfarena.round?.phase === 'fight', null, { timeout: 30000 });
  assert.ok(await page.evaluate(() => document.fonts.check('800 40px Barlow')));
  step('startet ohne Netz und spielt');
  down = false;

  // Halb hochgeladenes Update: Die Liste ist neu, eine Datei noch alt. Die alte Fassung läuft weiter.
  const file = join(site, 'src/texts.js'), old = readFileSync(file, 'utf8'), fresh = `${old}\nwindow.freshVersion = true;\n`;
  writeFileSync(file, fresh);
  pack(site);
  writeFileSync(file, old);
  sent = [];
  await page.reload();
  await ready();
  // Zweimal gefragt (einmal am Browser-Speicher vorbei), dann hat der Offline-Speicher aufgegeben.
  for (let i = 0; i < 100 && sent.filter((f) => f === 'src/texts.js').length < 1; i++) await page.waitForTimeout(200);
  await page.waitForTimeout(2500);
  assert.ok(sent.includes('sw.js') && sent.includes('src/texts.js'), `Update nicht versucht: ${sent}`);
  assert.equal(await page.isVisible('#update'), false);
  step('halbes Update wird nicht angeboten');

  // Jetzt vollständig: lädt nur die geänderte Datei und wechselt erst auf Knopfdruck.
  writeFileSync(file, fresh);
  sent = [];
  await page.reload();
  await ready();
  await page.waitForSelector('#update:not([hidden])', { timeout: 20000 });
  assert.equal(await page.evaluate(() => window.freshVersion), undefined);
  assert.ok(!sent.some((f) => /vendor|png|woff2/.test(f)), `Update lädt Unverändertes: ${sent}`);
  await page.screenshot({ path: join(shots, `pwa-update-${engine}.jpg`), type: 'jpeg', quality: 75 });
  await page.tap('#update');
  await page.waitForFunction(() => window.freshVersion && window.kampfarena, null, { timeout: 20000 });
  assert.equal(await page.evaluate(() => window.kampfarena.saved.keys), 4, 'Spielstand bleibt');
  const left = await page.evaluate(async () => (await (await caches.open('kampfarena-files')).keys()).length);
  assert.ok(left <= Object.keys(pack(site)).length, 'alte Dateien bleiben liegen');
  step('ganzes Update auf Knopfdruck, Spielstand bleibt');
  assert.deepEqual(problems, []);
  await context.close();

  // iPad: Safari verrät mit navigator.standalone, ob das Spiel vom Home-Bildschirm läuft.
  for (const standalone of [false, true]) {
    const pad = await browser.newContext({ ...TABLET, deviceScaleFactor: 1 });
    await pad.addInitScript((v) => Object.defineProperty(navigator, 'standalone', { value: v }), standalone);
    const p = await pad.newPage();
    await p.goto(url);
    await p.waitForFunction(() => window.kampfarena);
    await p.waitForSelector('#offline:not([hidden])', { timeout: 30000 });
    await p.waitForTimeout(500);
    assert.equal(await p.isVisible('#update'), false, 'beim ersten Besuch gibt es kein Update');
    assert.equal(await p.isVisible('#install'), !standalone);
    if (!standalone) {
      await p.screenshot({ path: join(shots, `pwa-menu-${engine}.jpg`), type: 'jpeg', quality: 75 });
      await p.tap('#install');
      assert.ok(await p.isVisible('#installHelp'));
      await p.screenshot({ path: join(shots, `pwa-hilfe-${engine}.jpg`), type: 'jpeg', quality: 75 });
      await p.tap('#installClose');
      assert.equal(await p.isVisible('#installHelp'), false);
    }
    await pad.close();
  }
  step('Anleitung am iPad, in der App ausgeblendet (iPad nachgestellt)');
} catch (e) { failed = true; console.log(`FEHLER ${engine}\n${e.message}`); }
await browser.close();
server.close();
rmSync(site, { recursive: true, force: true });
process.exit(failed ? 1 : 0);
