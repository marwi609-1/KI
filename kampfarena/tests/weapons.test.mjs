// Jede neue Waffe tut, was der Shop verspricht.
import test from 'node:test';
import assert from 'node:assert/strict';
import { START_LOADOUT, WEAPONS } from '../src/balance.js';
import { NO_INPUT, Round, STEP } from '../src/sim.js';
import { allLoadouts, runJobs } from '../tools/balance.mjs';

const pad = (o) => ({ ...NO_INPUT, ...o });
// Ruhiger Prüfstand ohne Deckung: KOBOLT steht still, Spieler blickt zu ihm.
function bench(id, { form = 1, gap = 200, live = false } = {}) {
  const { slot } = WEAPONS[id], round = new Round({ seed: 5, startForm: form, loadout: { ...START_LOADOUT, [slot]: id } });
  while (round.phase === 'countdown') round.step();
  round.covers = [];
  const p = round.player, r = round.robot;
  Object.assign(p, { x: 500, y: 500 });
  Object.assign(r, { x: 500 + gap, y: 500, booting: !live });
  if (!live) round.wakeRobot = () => {};
  round.step(pad({ slot, yaw: 0, pitch: aim(gap) }));
  for (let i = 0; i < 10; i++) round.step(pad({ yaw: 0, pitch: aim(gap) }));
  round.takeEvents();
  return round;
}
const aim = (d) => Math.atan2(60 - 82, d);
const run = (round, seconds, o = {}) => { for (let t = 0; t < seconds; t += STEP) round.step(pad({ yaw: 0, pitch: aim(round.robot.x - round.player.x), ...o })); };
const lost = (round) => round.robot.maxHp - round.robot.hp;

test('Bogen: länger spannen macht mehr Schaden, und KOBOLT hört ihn nicht', () => {
  const shot = (t) => { const b = bench('bow'); run(b, t, { aiming: true }); assert.equal(lost(b), 0); run(b, 0.6); assert.equal(b.robot.heard, null); return lost(b); };
  const quick = shot(0.3), full = shot(1);
  assert.ok(quick > 8 && full > quick * 2.5, `${quick} / ${full}`);
  assert.equal(shot(0.05), 0, 'kurzes Antippen schießt nicht');
  const loud = bench('rifle'); run(loud, 0.1, { aiming: true });
  assert.ok(loud.robot.heard);
});

test('Schrotflinte: nah stark, weit schwach', () => {
  const one = (gap) => { const b = bench('shotgun', { gap }); run(b, 0.05, { aiming: true }); run(b, 0.6); return lost(b); };
  assert.ok(one(90) > 38, `${one(90)}`);
  assert.ok(one(420) < one(90) * 0.3, `${one(420)}`);
});

test('Scharfschützengewehr: ein voller Schuss macht mehr als jede andere Waffe', () => {
  const b = bench('sniper', { gap: 700 });
  run(b, 0.9, { aiming: true }); run(b, 0.5);
  assert.ok(lost(b) >= 70, `${lost(b)}`);
});

test('Leuchtpistole: brennt nach, nicht durchs Schild', () => {
  const b = bench('flare');
  run(b, 0.05, { aiming: true }); run(b, 0.6);
  const hit = lost(b);
  assert.ok(b.robot.burn);
  run(b, 4);
  assert.ok(lost(b) > hit + 25 && !b.robot.burn);
  const s = bench('flare', { form: 3 });
  run(s, 0.05, { aiming: true }); run(s, 0.6);
  assert.equal(lost(s), 0);
  assert.equal(s.robot.burn, null);
});

test('Maschinenpistole streut, Revolver nicht: aus der Ferne kippt das Verhältnis', () => {
  const dps = (id, gap) => { const b = bench(id, { gap }); b.robot.hp = b.robot.maxHp = 9999; run(b, 15, { aiming: true }); return lost(b); };
  assert.ok(dps('smg', 100) > dps('revolver', 100));
  assert.ok(dps('smg', 520) < dps('revolver', 520));
});

test('Messer: Bonus von hinten, Kettensäge: Dauerschaden und langsam', () => {
  const k = bench('knife', { gap: 80 });
  run(k, 0.1, { aiming: true });
  const front = lost(k);
  k.robot.angle = 0;
  run(k, 0.35, { aiming: true });
  assert.ok(lost(k) - front > front * 2.5);
  const c = bench('chainsaw', { gap: 80 });
  run(c, 1, { aiming: true });
  assert.ok(lost(c) > 45, `${lost(c)}`);
  const walk = (id) => { const b = bench(id, { gap: 900 }); run(b, 1, { my: 1 }); return b.player.y; };
  assert.ok(walk('knife') > walk('scythe') && walk('scythe') > walk('chainsaw'));
});

test('Katana: halten wirft Schüsse von vorn zurück, von hinten nicht', () => {
  const shoot = (from) => {
    const b = bench('katana', { gap: 300 });
    run(b, 0.5, { aiming: true });
    assert.ok(b.player.guard);
    const s = b.makeBullet('robot', { x: 500 + from * 200, y: 500, z: 0 }, from > 0 ? Math.PI : 0, 470, 9, 8, 1000, 'burst');
    s.z = s.pz = 45; b.bullets.push(s);
    run(b, 1.4, { aiming: true });
    return b;
  };
  const front = shoot(1), back = shoot(-1);
  assert.equal(front.player.hp, 100);
  assert.ok(lost(front) > 5);
  assert.ok(back.player.hp < 100);
});

test('Rauch: KOBOLT sieht nichts mehr, Bomben-Schaden gibt es keinen', () => {
  const b = bench('smoke', { gap: 400, live: true });
  b.player.throwAim = { x: 700, y: 500, z: 0 };
  b.step(pad({ yaw: 0, pitch: aim(400) }));
  run(b, 0.9);
  assert.ok(b.hidden);
  const seen = { ...b.perceivedPlayer() };
  run(b, 1.2, { my: 1 });
  assert.equal(b.hidden, true);
  assert.equal(b.perceivedPlayer().y, seen.y, 'er schießt höchstens dorthin, wo du warst');
  assert.equal(lost(b), 0);
  run(b, 9);
  assert.equal(b.clouds.length, 0);
});

test('Medkit: heilt, macht wehrlos, lädt nach', () => {
  const b = bench('medkit');
  run(b, 0.2, { aiming: true });
  assert.equal(b.player.heal, null, 'bei voller Energie passiert nichts');
  b.player.hp = 30;
  run(b, 0.2, { aiming: true });
  assert.ok(b.player.heal);
  b.step(pad({ yaw: 0, pitch: 0, slot: 'primary' }));
  assert.equal(b.player.slot, 'gadget', 'kein Waffenwechsel beim Heilen');
  run(b, 1.5);
  assert.ok(Math.abs(b.player.hp - 80) < 1.5, `${b.player.hp}`);
  assert.equal(b.player.slot, 'primary');
  assert.ok(b.player.weapons.gadget.cooldown > 10);
});

test('Froststrahl: bremst auch durchs Schild, taut wieder auf', () => {
  const b = bench('frost', { form: 3, gap: 250 });
  run(b, 1, { aiming: true });
  assert.ok(b.robot.frost > 0.9 && b.robot.slow < 0.45);
  assert.equal(lost(b), 0, 'Schaden hält das Schild ab');
  run(b, 3.5);
  assert.equal(b.robot.slow, 1);
  const w = b.player.weapons.gadget;
  b.player.slot = 'gadget';
  run(b, 4, { aiming: true });
  assert.ok(w.cooldown > 0, 'leer: muss nachladen');
});

test('Zielfernrohr: an allen Schusswaffen und am Bogen, macht genauer und langsamer', () => {
  for (const [id, w] of Object.entries(WEAPONS)) assert.equal(!!w.scope, w.kind === 'gun' || w.kind === 'draw', id);
  const walk = (scope) => { const b = bench('pistol', { gap: 900 }); run(b, 1, { my: 1, scope }); return b.player.y - 500; };
  assert.ok(walk(true) < walk(false) * 0.6);
  // Streuung: seitliche Abweichung der Kugeln ohne Ziel im Weg
  const spread = (id, scope) => {
    const b = bench(id, { gap: 200 }), seen = [];
    b.robot.y = 100;
    for (let i = 0; i < 240; i++) { b.step(pad({ yaw: 0, pitch: 0, aiming: true, scope })); for (const e of b.takeEvents()) if (e.type === 'shot') seen.push(Math.abs(e.bullet.vy)); }
    return seen.reduce((x, y) => x + y, 0) / seen.length;
  };
  assert.ok(spread('smg', true) < spread('smg', false) * 0.75);
  assert.ok(Math.abs(spread('shotgun', true) / spread('shotgun', false) - 1) < 0.01, 'Schrot bleibt Schrot');
  const m = bench('knife');
  run(m, 0.3, { scope: true });
  assert.equal(m.player.scoped, false);
});

test('Jede der 256 Ausrüstungen schafft jeden der fünf Kämpfe', async () => {
  const list = allLoadouts();
  assert.equal(list.length, 256);
  const res = await runJobs(list.map((loadout) => ({ combo: true, skill: 'geuebt', difficulty: 'normal', loadout })));
  const bad = list.filter((_, i) => res[i].includes(0)).map((l) => Object.values(l).join('+'));
  assert.deepEqual(bad, []);
});
