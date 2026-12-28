import test from 'node:test';
import assert from 'node:assert/strict';
import { FORMS, PLAYER, ROUND, STEP_UP, WEAPONS } from '../src/balance.js';
import { topAt } from '../src/geometry.js';
import { NO_INPUT, Round, STEP } from '../src/sim.js';

const pad = (o) => ({ ...NO_INPUT, ...o });
function fight(options = {}) {
  const round = new Round({ seed: 5, ...options });
  while (round.phase === 'countdown') round.step();
  round.takeEvents();
  return round;
}
// Ruhiger Prüfstand: Roboter tut nichts, keine Deckung.
function bench(form = 1, at = { x: 700, y: 500 }) {
  const round = fight({ startForm: form });
  round.covers = [];
  Object.assign(round.player, { x: 500, y: 500 });
  Object.assign(round.robot, at, { booting: true });
  round.wakeRobot = () => {};
  return round;
}
const run = (round, seconds, input = NO_INPUT) => { for (let t = 0; t < seconds; t += STEP) round.step(input); };

test('Runde endet, sobald einer 5 Punkte hat', () => {
  const round = new Round({ seed: 1 });
  for (let i = 0; i < 60 * 600 && round.phase !== 'over'; i++) round.step();
  assert.equal(round.phase, 'over');
  assert.deepEqual(round.score, { player: 0, robot: ROUND.pointsToWin });
});

test('Nach einer Eliminierung: volle Energie, volle Munition, Startposition, Countdown, nächste Fassung', () => {
  const round = fight();
  run(round, 1, pad({ mx: 1, ax: 1, aiming: true }));
  round.player.hp = 12;
  round.player.weapons.gadget.cooldown = 8;
  round.hurtRobot(9999, 0, 500, 'rifle');
  run(round, ROUND.koPause + 0.1);
  assert.equal(round.phase, 'countdown');
  assert.equal(round.player.hp, PLAYER.hp);
  assert.equal(round.player.weapons.primary.ammo, WEAPONS.rifle.mag);
  assert.equal(round.player.weapons.gadget.cooldown, 0);
  assert.equal(round.player.x, 170);
  assert.equal(round.formNumber, 2);
});

test('Gewinnt der Roboter, bleibt seine Fassung gleich', () => {
  const round = fight({ startForm: 3 });
  round.hurtPlayer(9999, 0, 0, 'burst');
  run(round, 3);
  assert.deepEqual(round.score, { player: 2, robot: 1 });
  assert.equal(round.formNumber, 3);
});

test('Gleichzeitige Eliminierung zählt nur für den Spieler', () => {
  for (const delay of [0, ROUND.photoFinish - 0.05]) {
    const round = fight();
    round.hurtPlayer(9999, 0, 0, 'burst');
    run(round, delay);
    round.hurtRobot(9999, 0, 500, 'rifle');
    run(round, 0.1);
    assert.deepEqual(round.score, { player: 1, robot: 0 });
  }
});

test('Schild hält vorne alles ab, von hinten wirkt jeder Angriff', () => {
  const round = bench(3);
  const r = round.robot;
  r.angle = Math.PI; // blickt zum Spieler
  run(round, 1, pad({ ax: 1, aiming: true }));
  assert.equal(r.hp, r.maxHp);
  r.angle = 0; // Rücken zum Spieler
  run(round, 1, pad({ ax: 1, aiming: true }));
  assert.ok(r.hp < r.maxHp);
  const before = r.hp;
  Object.assign(r, { x: 590, y: 500, kx: 0 });
  run(round, 0.5, pad({ ax: 1, aiming: true, slot: 'melee' }));
  assert.ok(r.hp < before, 'Sense von hinten');
});

test('Bombe: zerstört Schild und Kisten, lädt nach, halber Schaden für den Spieler', () => {
  const round = bench(3);
  round.covers = [{ id: 0, x: 640, y: 560, w: 70, h: 70, height: 96, hp: 60, maxHp: 60, alive: true, solid: false, hurtT: 0 }];
  round.step(pad({ slot: 'gadget' }));
  run(round, 0.3, pad({ ax: 0.6, aiming: true }));
  round.step(pad({}));
  assert.ok(round.player.weapons.gadget.cooldown > 9);
  assert.equal(round.player.slot, 'primary', 'danach wieder die alte Waffe');
  run(round, 1);
  assert.equal(round.robot.shield, false);
  assert.equal(round.covers[0].alive, false);
  const p = round.player, hp = p.hp;
  round.explode(p.x, p.y, WEAPONS.bomb, 'bomb');
  assert.equal(hp - p.hp, WEAPONS.bomb.damage / 2);
});

test('Bombenwurf lässt sich abbrechen (Daumen zurück zur Mitte)', () => {
  const round = bench();
  round.step(pad({ slot: 'gadget' }));
  run(round, 0.2, pad({ ax: 0.8, aiming: true }));
  round.step(pad({ ax: 0.1, aiming: true }));
  round.step(pad({}));
  assert.equal(round.bombs.length, 0);
  assert.equal(round.player.weapons.gadget.cooldown, 0);
});

test('Starke Angriffe kündigt der Roboter mindestens 0,4 s vorher an', () => {
  for (const form of [3, 4, 5]) {
    const round = fight({ startForm: form, seed: form });
    let since = null, checked = 0;
    for (let i = 0; i < 60 * 40; i++) {
      round.player.hp = PLAYER.hp;
      round.step(pad({ mx: Math.sin(i / 50), my: Math.cos(i / 70) }));
      for (const e of round.takeEvents()) {
        if (e.type === 'telegraph') since = { attack: e.attack, at: round.time };
        const strong = (e.type === 'shot' && e.weapon === 'heavy') || e.type === 'charge' || (e.type === 'swing' && e.by === 'robot');
        if (strong) { assert.ok(round.time - since.at >= 0.4, `${since.attack} in Kampf ${form}`); checked++; }
      }
    }
    assert.ok(checked > 2, `Kampf ${form} hatte ${checked} starke Angriffe`);
  }
});

test('Jede Fassung kämpft anders', () => {
  const traits = FORMS.map((form, i) => {
    const seen = new Set();
    for (const seed of [1, 2, 3]) {
      const round = fight({ startForm: i + 1, seed });
      for (let k = 0; k < 60 * 25; k++) {
        round.player.hp = PLAYER.hp; round.robot.hp = form.hp;
        round.step(pad({ mx: Math.sin(k / 40), ax: Math.cos(k / 30), ay: Math.sin(k / 30), aiming: true }));
        for (const e of round.takeEvents()) {
          if (e.type === 'telegraph') seen.add(e.attack);
          if (['dodge', 'block'].includes(e.type)) seen.add(e.type);
        }
      }
    }
    return [...seen].sort().join(' ');
  });
  assert.equal(traits[0], 'burst');
  assert.match(traits[1], /dodge/);
  assert.match(traits[2], /block.*heavy/);
  assert.match(traits[3], /charge.*swing|swing.*charge/);
  assert.doesNotMatch(traits[3], /burst/);
  for (const t of ['burst', 'charge', 'dodge', 'heavy']) assert.match(traits[4], new RegExp(t));
  assert.equal(new Set(traits).size, 5);
});

test('Schwierigkeitsgrad ändert den Schaden, nicht Energie oder Fassungen', () => {
  const loss = ['leicht', 'normal', 'schwer'].map((difficulty) => {
    const round = fight({ difficulty });
    assert.equal(round.robot.hp, FORMS[0].hp);
    round.hurtPlayer(10, 0, 0, 'burst');
    return PLAYER.hp - round.player.hp;
  });
  assert.ok(loss[0] < loss[1] && loss[1] < loss[2]);
});

test('Einstieg: KOBOLT wartet, bis er geweckt oder getroffen wird', () => {
  const round = fight({ boot: true });
  run(round, 10);
  assert.equal(round.player.hp, PLAYER.hp);
  assert.equal(round.robot.x, 1330);
  round.hurtRobot(1, 0, 500, 'rifle');
  assert.equal(round.robot.booting, false);
});

test('Niemand steckt in Deckungen oder verlässt die Arena', () => {
  for (let seed = 1; seed <= 6; seed++) {
    const round = fight({ seed, startForm: ((seed - 1) % 5) + 1 });
    for (let i = 0; i < 60 * 30; i++) {
      round.player.hp = PLAYER.hp;
      round.step(pad({ mx: Math.cos(i / 35 + seed), my: Math.sin(i / 21) }));
      for (const o of [round.player, round.robot]) {
        assert.ok(o.x >= o.r - 0.01 && o.y >= o.r - 0.01 && o.x <= 1500 - o.r + 0.01 && o.y <= 1000 - o.r + 0.01);
        for (const c of round.covers) if (c.alive && topAt(c, o.x, o.y) > o.z + STEP_UP + 1) assert.ok(!(o.x > c.x && o.x < c.x + c.w && o.y > c.y && o.y < c.y + c.h));
      }
    }
  }
});
