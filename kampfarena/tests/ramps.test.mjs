// Rampen und Container: hinauflaufen, oben kämpfen, hinunterspringen. Auch KOBOLT kommt hoch.
import test from 'node:test';
import assert from 'node:assert/strict';
import { ARENA, MAP, PLAYER, STEP_UP, TOP, WEAPONS } from '../src/balance.js';
import { NO_INPUT, Round, STEP } from '../src/sim.js';
import { buildFlow } from '../src/robot.js';

const pad = (o) => ({ ...NO_INPUT, ...o });
function fight(options = {}) {
  const round = new Round({ seed: 5, ...options });
  while (round.phase === 'countdown') round.step();
  round.takeEvents();
  return round;
}
const run = (round, seconds, input = NO_INPUT, each = () => {}) => { for (let t = 0; t < seconds; t += STEP) { round.step(input); each(); } };
const place = (o, x, y, z = 0) => Object.assign(o, { x, y, z, px: x, py: y, pz: z, floor: z, vx: 0, vy: 0, vz: 0, kx: 0, ky: 0, grounded: true });
const still = (round) => { round.robot.booting = true; round.wakeRobot = () => {}; return round; };
const ramps = MAP.covers.filter((c) => c.up);
const DIR = { '+x': [1, 0], '-x': [-1, 0], '+y': [0, 1], '-y': [0, -1] };

test('Über jede Rampe läuft man bis auf den Container, ohne Ruck', () => {
  for (const c of ramps) {
    const round = still(fight()), p = round.player, [dx, dy] = DIR[c.up];
    place(p, c.x + c.w / 2 - dx * (c.w / 2 + 40), c.y + c.h / 2 - dy * (c.h / 2 + 40));
    let last = 0, jolt = 0;
    run(round, 1.35, pad({ mx: dx, my: dy }), () => { jolt = Math.max(jolt, Math.abs(p.z - last)); last = p.z; });
    assert.equal(p.z, TOP, `${c.up} bei ${c.x},${c.y}: ${p.z}`);
    assert.ok(jolt <= 9.01, `Ruck ${jolt}`);
  }
});

test('Jeder Container hat eine Rampe, Wände bleiben Wände', () => {
  for (const c of MAP.covers.filter((q) => q.solid && !q.up)) {
    assert.ok(ramps.some((r) => r.x <= c.x + c.w && r.x + r.w >= c.x && r.y <= c.y + c.h && r.y + r.h >= c.y), `Container ${c.x},${c.y}`);
  }
  const round = still(fight()), p = round.player;
  place(p, 750, 380); // Seitenwand des mittleren Containers
  run(round, 1.5, pad({ my: 1, jump: true }));
  assert.ok(p.y <= 450 - PLAYER.radius + 0.01 && p.z < 60);
  place(p, 630, 380); // hohe Seite der Rampe
  run(round, 1.5, pad({ my: 1 }));
  assert.ok(p.y <= 450 - PLAYER.radius + 0.01 && p.z === 0);
});

test('Von der Kante springt man weich hinunter und landet auf dem Boden', () => {
  const round = still(fight()), p = round.player;
  place(p, 750, 500, TOP);
  let shift = 0, y = p.y;
  run(round, 1.6, pad({ my: 1 }), () => { shift = Math.max(shift, Math.abs(p.y - y)); y = p.y; });
  assert.equal(p.z, 0);
  assert.ok(p.y > 574 && shift < 8, `Versatz ${shift}`);
  assert.ok(round.takeEvents().some((e) => e.type === 'landed'));
});

test('Von oben sieht und trifft man über Deckungen, die unten verdecken', () => {
  const round = still(fight()), p = round.player, r = round.robot;
  place(p, 400, 380); place(r, 400, 120); // Container 350,200 dazwischen
  assert.equal(round.lineOfSight(p, r), false);
  place(p, 400, 250, TOP);
  assert.equal(round.lineOfSight(p, r), true);
  run(round, 0.8, pad({ yaw: -Math.PI / 2, pitch: -Math.atan2(TOP + PLAYER.eye - 60, 130), aiming: true }));
  assert.ok(r.hp < r.maxHp, 'Schuss schräg nach unten');
  round.bullets = [];
  const hp = r.hp;
  place(p, 400, 230, TOP); place(r, 400, 165);
  run(round, 0.6, pad({ yaw: -Math.PI / 2, pitch: -0.5, aiming: true, slot: 'melee' }));
  assert.equal(r.hp, hp, 'Sense reicht nicht vom Container zum Boden');
});

test('Bombe landet oben, wenn man oben hinzielt, und trifft KOBOLT dort', () => {
  const round = still(fight()), p = round.player, r = round.robot;
  place(p, 500, 500); // auf der Rampe, Blick zum Container
  p.z = p.floor = round.groundAt(500, 500);
  place(r, 750, 500, TOP);
  const look = { yaw: 0, pitch: Math.atan2(r.z + 60 - p.z - PLAYER.eye, 250) };
  run(round, 0.4, pad({ ...look, slot: 'gadget' }));
  run(round, 0.3, pad({ ...look, aiming: true }));
  assert.equal(p.throwAim.z, TOP);
  assert.ok(Math.abs(p.throwAim.x - r.x) < 5);
  run(round, WEAPONS.bomb.flight + WEAPONS.bomb.fuse + 0.2, pad(look));
  assert.ok(r.hp < r.maxHp);
});

test('KOBOLT findet von überall auf jeden Container und wieder herunter', () => {
  const round = fight(), cells = (f) => { let n = 0; for (const v of f) n += v >= 0; return n; };
  const cell = (x, y) => Math.floor(y / 50) * (ARENA.w / 50) + Math.floor(x / 50);
  const ground = cells(buildFlow(round, cell(170, 500)).flow);
  for (const c of MAP.covers.filter((q) => q.solid && !q.up)) {
    const { flow } = buildFlow(round, cell(c.x + 60, c.y + 60));
    assert.ok(flow[cell(170, 500)] > 0 && flow[cell(1330, 500)] > 0);
    assert.ok(Math.abs(cells(flow) - ground) <= 12, `${cells(flow)} / ${ground}`);
  }
});

test('Alle Fassungen erwischen jemanden, der oben stehen bleibt', () => {
  for (const startForm of [1, 2, 3, 4, 5]) for (const [x, y] of [[750, 500], [450, 250], [1150, 175]]) {
    const round = fight({ startForm });
    place(round.player, x, y, TOP);
    let t = 0;
    while (!round.player.dead && t < 40) { round.step(); t += STEP; }
    assert.ok(round.player.dead, `KOBOLT ${startForm}.0 kommt nicht an ${x},${y} heran`);
  }
});

test('KOBOLT bleibt auf der Suche nicht hängen', () => {
  for (let k = 0; k < 15; k++) {
    const round = fight({ seed: k + 1, startForm: (k % 5) + 1 }), r = round.robot, p = round.player;
    let x = 0, y = 0, t = 0;
    for (let i = 0; i < 60 * 25; i++) {
      p.hp = 100;
      round.step(pad({ mx: Math.sin(i / 50 + k), my: Math.cos(i / 70) }));
      if (Math.hypot(r.x - x, r.y - y) > 25 || round.lineOfSight(r, p) || r.stunT > 0) { x = r.x; y = r.y; t = 0; } else t += STEP;
      assert.ok(t < 4, `Fassung ${r.form.version} steht bei ${r.x | 0},${r.y | 0},${r.z | 0}`);
    }
  }
});

test('Niemand steckt im Container oder schwebt', () => {
  for (let seed = 1; seed <= 5; seed++) {
    const round = fight({ seed, startForm: seed });
    for (let i = 0; i < 1500 && round.phase === 'fight'; i++) {
      const a = Math.sin(i * 0.011 + seed) * 3 + i * 0.004;
      round.step(pad({ mx: Math.cos(a), my: Math.sin(a), jump: i % 70 === 0 }));
      round.player.hp = 100;
      for (const o of [round.player, round.robot]) {
        assert.ok(round.groundAt(o.x, o.y) <= o.z + STEP_UP + 1, `im Bauteil bei ${o.x},${o.y},${o.z}`);
        if (o.grounded) assert.ok(o.z - round.groundAt(o.x, o.y) < 10, 'schwebt');
      }
    }
  }
});
