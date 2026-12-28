// Browser-Tests, laufen gleichzeitig. Aufruf aus kampfarena/:
//   NODE_PATH=/pfad/zu/node_modules node e2e/run.mjs   (vorher: npm run release)
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { GPU, chromium, openPage, playByTouch, root, serve, shots } from './helpers.mjs';

const browser = await chromium.launch(GPU);
const server = await serve(), site = await serve(join(root, 'dist'));
const shot = (page, name) => page.screenshot({ path: join(shots, `${name}.jpg`), type: 'jpeg', quality: 75, scale: 'css' });
// Browserfenster nebeneinander, mehr bremst die Grafikkarte.
const AT_ONCE = 7;
const known = { tutorialDone: true, difficulty: 'normal', sound: true, music: true, losses: 0 };

const tests = {
  async 'Ganze Runde per Touch vom Start bis zum Ergebnis'() {
    const page = await openPage(browser, server.url, { deviceScaleFactor: 1 }, { ...known, difficulty: 'leicht' });
    await page.tap('#start');
    await page.evaluate(() => { window.kampfarena.speed = 2.5; });
    await playByTouch(page, { seconds: 100 });
    await page.waitForSelector('#result:not([hidden])', { timeout: 8000 });
    const score = await page.evaluate(() => window.kampfarena.round.score);
    assert.ok(Math.max(score.player, score.robot) === 5, JSON.stringify(score));
    await page.waitForTimeout(300);
    await shot(page, 'ergebnis-touch');
    await page.tap('#again');
    await page.waitForFunction(() => window.kampfarena.screen === 'game');
    return { page, note: `${score.player}:${score.robot}` };
  },
  async 'Sieg über KOBOLT 5.0 in Echtzeit, zwei Daumen'() {
    const page = await openPage(browser, `${server.url}#kampf5`, { deviceScaleFactor: 1 }, { ...known, difficulty: 'leicht' });
    await page.tap('#start');
    await playByTouch(page, { seconds: 80 });
    await page.waitForSelector('#result.won:not([hidden])', { timeout: 5000 });
    await page.waitForTimeout(300);
    await shot(page, 'ergebnis-sieg');
    const s = await page.evaluate(() => window.kampfarena.round.score);
    return { page, note: `${s.player}:${s.robot}` };
  },
  async 'Einstieg erklärt Schritt für Schritt, KOBOLT wartet'() {
    const page = await openPage(browser, server.url, { deviceScaleFactor: 1 });
    await page.tap('#start');
    const says = (text) => page.waitForFunction((t) => document.querySelector('#coach').textContent.includes(t), text, { timeout: 15000 });
    await says('Linker Daumen');
    assert.equal(await page.evaluate(() => window.kampfarena.round.robot.booting), true);
    const cdp = await page.context().newCDPSession(page);
    const touch = (type, ...points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
    await shot(page, 'einstieg-laufen');
    const home = await page.evaluate(() => window.kampfarena.input.fireHome);
    const left = { id: 0, x: 170, y: 650 }, look = { id: 1, x: 760, y: 330 }, fire = { id: 2, ...home };
    await touch('touchStart', left);
    await touch('touchMove', { ...left, y: 570 });
    await says('umzuschauen');
    await touch('touchEnd', { ...left, y: 570 });
    await touch('touchStart', look);
    for (let i = 1; i <= 8; i++) await touch('touchMove', { ...look, x: 760 + i * 20 });
    assert.ok(await page.evaluate(() => window.kampfarena.input.yaw > 0.5), 'nach rechts wischen dreht nach rechts');
    await says('Feuer-Stick');
    await touch('touchEnd', { ...look, x: 920 });
    assert.equal(await page.evaluate(() => window.kampfarena.round.stats.shots), 0, 'Umschauen schießt nicht');
    await touch('touchStart', fire);
    await touch('touchMove', { ...fire, x: fire.x - 40 });
    await page.waitForFunction(() => !window.kampfarena.round.robot.booting, null, { timeout: 8000 });
    await touch('touchEnd', { ...fire, x: fire.x - 40 });
    await page.evaluate(() => { setInterval(() => { window.kampfarena.round.player.hp = 100; }, 100); });
    await says('Andere Waffe');
    await shot(page, 'einstieg-waffe');
    await page.tap('#weapons button:nth-child(2)');
    await page.waitForFunction(() => window.kampfarena.round.player.slot === 'secondary');
    await says('Bombe antippen');
    await page.tap('#weapons button:nth-child(4)');
    await touch('touchStart', fire);
    await touch('touchMove', { ...fire, y: fire.y + 25 });
    await page.waitForFunction(() => window.kampfarena.round.player.throwAim);
    await shot(page, 'einstieg-bombe');
    await touch('touchEnd', { ...fire, y: fire.y + 25 });
    await page.waitForFunction(() => window.kampfarena.round.player.weapons.gadget.cooldown > 0 && window.kampfarena.round.player.slot === 'secondary');
    return { page };
  },
  async 'Zwei Niederlagen: Ergebnis macht Mut, leichtere Stufe wird angeboten'() {
    const page = await openPage(browser, server.url, { deviceScaleFactor: 1 }, known);
    for (let i = 0; i < 2; i++) {
      await page.tap(i ? '#again' : '#start');
      await page.evaluate(() => { window.kampfarena.speed = 14; });
      await page.waitForSelector('#result:not([hidden])', { timeout: 60000 });
      assert.match(await page.textContent('#tip'), /Tipp gegen KOBOLT/);
      assert.equal(await page.isVisible('#offer'), i === 1);
    }
    await page.waitForTimeout(300);
    await shot(page, 'ergebnis-niederlage');
    assert.equal(await page.evaluate(() => window.kampfarena.saved.difficulty), 'normal', 'nicht heimlich ändern');
    await page.tap('#easier');
    assert.equal(await page.evaluate(() => window.kampfarena.round.difficultyId), 'leicht');
    return { page };
  },
  async 'Offline: startet nach dem ersten Laden ohne Netz, merkt sich Einstellungen'() {
    const page = await openPage(browser, `${site.url}?offline`, { deviceScaleFactor: 1 });
    await page.tap('[data-level=schwer]');
    await page.evaluate(() => navigator.serviceWorker.ready);
    await page.waitForFunction(() => navigator.serviceWorker.controller);
    site.close();
    await page.context().setOffline(true);
    await page.reload();
    await page.waitForFunction(() => window.kampfarena && document.querySelector('[data-level=schwer]')?.getAttribute('aria-checked') === 'true');
    assert.ok(await page.evaluate(() => document.fonts.check('800 40px Barlow')));
    await page.tap('#start');
    await page.waitForFunction(() => window.kampfarena.round?.phase === 'fight', null, { timeout: 15000 });
    return { page };
  },
  async 'Mit dem linken Daumen die Rampe hoch auf den Container und wieder hinunter'() {
    const page = await openPage(browser, server.url, { deviceScaleFactor: 1 }, known);
    await page.tap('#start');
    await page.waitForFunction(() => window.kampfarena.round.phase === 'fight', null, { timeout: 15000 });
    await page.evaluate(() => { setInterval(() => { window.kampfarena.round.player.hp = 100; window.kampfarena.round.player.ky = 0; }, 15); });
    const cdp = await page.context().newCDPSession(page);
    const touch = (type, ...points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
    await touch('touchStart', { id: 0, x: 170, y: 650 });
    await touch('touchMove', { id: 0, x: 170, y: 560 });
    await page.waitForFunction(() => window.kampfarena.round.player.z === 115, null, { timeout: 12000 });
    await shot(page, 'oben');
    await touch('touchMove', { id: 0, x: 80, y: 650 });
    await page.waitForFunction(() => window.kampfarena.round.player.z === 0, null, { timeout: 12000 });
    await touch('touchEnd', { id: 0, x: 80, y: 650 });
    return { page };
  },
  async 'Springen, Bombe abbrechen, Blick-Tempo'() {
    const page = await openPage(browser, server.url, { deviceScaleFactor: 1 }, known);
    await page.tap('#menu [data-look]');
    assert.equal(await page.evaluate(() => window.kampfarena.saved.look), 'schnell');
    await page.tap('#start');
    await page.waitForFunction(() => window.kampfarena.round.phase === 'fight', null, { timeout: 15000 });
    await page.tap('#jump');
    await page.waitForFunction(() => window.kampfarena.round.player.z > 10);
    const cdp = await page.context().newCDPSession(page), home = await page.evaluate(() => window.kampfarena.input.fireHome);
    await page.tap('#weapons button:nth-child(4)');
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ id: 1, ...home }] });
    await page.waitForFunction(() => window.kampfarena.round.player.throwAim);
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchCancel', touchPoints: [] });
    await page.waitForFunction(() => !window.kampfarena.round.player.throwAim);
    assert.equal(await page.evaluate(() => window.kampfarena.round.player.weapons.gadget.cooldown), 0, 'abgebrochen heißt nicht geworfen');
    return { page };
  },
  async 'Zielfernrohr: Knopf zoomt, bremst den Blick, geht beim Waffenwechsel aus'() {
    const page = await openPage(browser, server.url, { deviceScaleFactor: 1 }, known);
    await page.tap('#start');
    await page.waitForFunction(() => window.kampfarena.round.phase === 'fight', null, { timeout: 15000 });
    await page.evaluate(() => {
      const { round, input } = window.kampfarena, p = round.player, r = round.robot, step = round.step.bind(round);
      round.covers = [];
      round.step = (pad) => { r.booting = true; Object.assign(p, { x: 300, y: 560, z: 0 }); Object.assign(r, { x: 900, y: 560, z: 0, hp: Math.max(r.hp, 60) }); step(pad); };
      input.yaw = 0.3; input.pitch = -0.03;
    });
    const cdp = await page.context().newCDPSession(page);
    const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
    const swipe = async () => {
      const from = await page.evaluate(() => window.kampfarena.input.yaw);
      await touch('touchStart', [{ id: 1, x: 700, y: 300 }]);
      for (let i = 1; i <= 5; i++) await touch('touchMove', [{ id: 1, x: 700 - i * 8, y: 300 }]);
      await touch('touchEnd', []);
      return from - await page.evaluate(() => window.kampfarena.input.yaw);
    };
    const wide = await swipe();
    await page.tap('#scope');
    await page.waitForFunction(() => window.kampfarena.round.player.scoped && window.kampfarena.view.camera.fov < 27);
    await page.evaluate(() => { window.kampfarena.input.yaw = 0.3; });
    await page.waitForTimeout(150);
    const close = await swipe();
    assert.ok(close > 0 && close < wide * 0.6, `Blick ${close} statt ${wide}`);
    await page.evaluate(() => { window.kampfarena.input.yaw = 0; });
    const home = await page.evaluate(() => window.kampfarena.input.fireHome);
    await touch('touchStart', [{ id: 2, ...home }]);
    await page.waitForFunction(() => window.kampfarena.round.stats.damage > 10, null, { timeout: 6000 });
    await shot(page, 'zielfernrohr');
    await touch('touchEnd', []);
    await page.tap('#scope');
    await page.waitForFunction(() => !window.kampfarena.round.player.scoped && window.kampfarena.view.camera.fov > 57);
    await shot(page, 'zielfernrohr-aus');
    await page.tap('#scope');
    await page.waitForFunction(() => window.kampfarena.round.player.scoped);
    await page.tap('#weapons button:nth-child(3)');
    await page.waitForFunction(() => window.kampfarena.round.player.slot === 'melee' && window.kampfarena.view.camera.fov > 57);
    assert.equal(await page.isVisible('#scope'), false);
    await page.tap('#weapons button:nth-child(2)');
    await page.waitForFunction(() => window.kampfarena.round.player.slot === 'secondary');
    await page.waitForTimeout(300);
    assert.equal(await page.evaluate(() => window.kampfarena.round.player.scoped), false);
    // Auf keinem Schirm liegt der Knopf auf einem anderen Bedienteil.
    for (const [width, height] of [[1180, 820], [1024, 700], [844, 390]]) {
      await page.setViewportSize({ width, height });
      await page.waitForTimeout(400);
      const hit = await page.evaluate(() => {
        const box = (e) => { const b = e.getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2, r: b.width / 2 }; };
        const a = box(document.querySelector('#scope')), { fireHome, radius } = window.kampfarena.input;
        const others = [box(document.querySelector('#jump')), { ...fireHome, r: radius * 1.35 }];
        return others.some((o) => Math.hypot(o.x - a.x, o.y - a.y) < o.r + a.r) || document.querySelector('#health').getBoundingClientRect().right > a.x - a.r && document.querySelector('#health').getBoundingClientRect().top < a.y + a.r;
      });
      assert.equal(hit, false, `Überschneidung bei ${width}x${height}`);
    }
    await shot(page, 'zielfernrohr-handy');
    return { page };
  },
  async 'Pause, Hochformat-Hinweis und kleine Schirme'() {
    const page = await openPage(browser, server.url, { viewport: { width: 1024, height: 700 }, deviceScaleFactor: 1 }, known);
    await page.tap('#start');
    await page.tap('#pause');
    const t = await page.evaluate(() => window.kampfarena.round.phaseT);
    await page.waitForTimeout(400);
    assert.equal(await page.evaluate(() => window.kampfarena.round.phaseT), t);
    await shot(page, 'pause');
    await page.tap('#resume');
    await page.setViewportSize({ width: 700, height: 1024 });
    await page.waitForSelector('#rotate', { state: 'visible' });
    await page.waitForSelector('#paused:not([hidden])', { timeout: 3000 });
    await page.setViewportSize({ width: 844, height: 390 });
    await page.waitForTimeout(400);
    await page.evaluate(() => document.querySelector('#resume').click());
    await page.waitForTimeout(500);
    await shot(page, 'handy');
    return { page };
  },
  async 'Schlüssel verdienen, Waffe kaufen, tauschen, neu laden, damit spielen'() {
    const page = await openPage(browser, server.url, { deviceScaleFactor: 1 }, { ...known, tasks: { eliminations: 10, wins: 1, rounds: 3 } });
    assert.match(await page.textContent('#toShop'), /0/);
    await page.tap('#start');
    // KOBOLT fünfmal umfallen lassen
    await page.evaluate(() => { const k = window.kampfarena; k.speed = 4; k.win = setInterval(() => { const { round } = k; if (round.phase === 'fight') round.damageRobot(999, 'rifle'); }, 30); });
    await page.waitForSelector('#result.won:not([hidden])', { timeout: 40000 });
    await page.evaluate(() => { clearInterval(window.kampfarena.win); window.kampfarena.speed = 1; });
    assert.equal(await page.locator('#resultTasks .got').count(), 2, 'zwei Aufgaben geschafft');
    assert.match(await page.textContent('#resultTasks [data-task=rounds]'), /4\/5/);
    await page.waitForTimeout(300);
    await shot(page, 'ergebnis-schluessel');
    await page.tap('#resultShop');
    assert.equal(await page.evaluate(() => window.kampfarena.saved.keys), 5);
    await page.tap('[data-weapon=sniper]');
    assert.ok(await page.isDisabled('#deal'));
    assert.match(await page.textContent('#deal'), /Dir fehlen noch 10 Schlüssel/);
    await page.tap('[data-weapon=bow]');
    await shot(page, 'shop');
    await page.tap('#deal');
    await page.reload();
    await page.waitForFunction(() => window.kampfarena && document.querySelector('#menuLine').textContent);
    const kept = await page.evaluate(() => { const { keys, owned, loadout, tasks } = window.kampfarena.saved; return { keys, bow: owned.includes('bow'), primary: loadout.primary, tasks }; });
    assert.deepEqual(kept, { keys: 0, bow: true, primary: 'bow', tasks: { eliminations: 0, wins: 0, rounds: 4 } });
    await page.tap('#toShop');
    await page.tap('[data-weapon=rifle]');
    assert.equal(await page.evaluate(() => window.kampfarena.saved.loadout.primary), 'rifle');
    await page.tap('[data-weapon=bow]');
    await page.tap('#shopStart');
    assert.equal(await page.evaluate(() => window.kampfarena.round.loadout.primary), 'bow');
    return { page };
  },
  ...Object.fromEntries([
    ['rifle', 'pistol', 'scythe', 'bomb'], ['bow', 'flare', 'knife', 'smoke'], ['shotgun', 'smg', 'katana', 'medkit'], ['sniper', 'revolver', 'chainsaw', 'frost'],
  ].map((set) => [`Waffen per Touch: ${set.join(', ')}`, async () => {
    const page = await openPage(browser, server.url, { deviceScaleFactor: 1 }, { ...known, owned: set, loadout: { primary: set[0], secondary: set[1], melee: set[2], gadget: set[3] } });
    await page.tap('#start');
    await page.waitForFunction(() => window.kampfarena.round.phase === 'fight', null, { timeout: 15000 });
    // KOBOLT als Zielscheibe vor der Nase
    await page.evaluate(() => {
      const k = window.kampfarena, { round } = k, p = round.player, r = round.robot;
      window.gap = 200;
      const step = round.step.bind(round);
      round.step = (pad) => { r.booting = true; Object.assign(p, { x: 300, y: 560, z: 0 }); Object.assign(r, { x: 300 + window.gap, y: 560, z: 0, hp: Math.max(r.hp, 90) }); step(pad); };
      round.covers = [];
      k.input.yaw = 0;
      k.input.pitch = -0.1;
    });
    const cdp = await page.context().newCDPSession(page), home = await page.evaluate(() => window.kampfarena.input.fireHome);
    const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
    for (const [i, id] of set.entries()) {
      await page.evaluate(([melee, heal]) => { window.gap = melee ? 80 : 200; if (heal) window.kampfarena.round.player.hp = 30; window.before = window.kampfarena.round.stats.damage; }, [i === 2, id === 'medkit']);
      await page.tap(`#weapons button:nth-child(${i + 1})`);
      await page.waitForTimeout(500);
      await touch('touchStart', [{ id: 1, ...home }]);
      await page.waitForTimeout(['bow', 'sniper', 'frost'].includes(id) ? 1100 : 250);
      await touch('touchEnd', []);
      await page.waitForFunction((w) => {
        const { round } = window.kampfarena;
        return w === 'smoke' ? round.clouds.length > 0 : w === 'medkit' ? round.player.hp >= 79 : round.stats.damage > window.before && (w !== 'frost' || round.robot.frost > 0.5);
      }, id, { timeout: 6000 }).catch(() => { throw new Error(`${id} wirkt nicht`); });
    }
    return { page };
  }])),
};

const wanted = process.argv[2];
let failed = 0;
const queue = Object.entries(tests).filter(([n]) => !wanted || n.includes(wanted));
await Promise.all(Array.from({ length: AT_ONCE }, async () => {
  while (queue.length) {
    const [name, run] = queue.shift(), t = Date.now();
    try {
      const { page, note = '' } = await run();
      assert.deepEqual(page.problems.filter((p) => !/ERR_INTERNET|Failed to load resource/.test(p)), []);
      await page.context().close();
      console.log(`ok    ${name} ${note} (${((Date.now() - t) / 1000).toFixed(0)} s)`);
    } catch (e) { failed++; console.log(`FEHLER ${name}\n${e.message}`); }
  }
}));
await browser.close();
server.close();
site.close();
process.exit(failed ? 1 : 0);
