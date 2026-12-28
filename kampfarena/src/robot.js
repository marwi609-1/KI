// Verhalten von KOBOLT. Welche Bausteine aktiv sind, steht in FORMS (balance.js).
// Bewegung: Abstand halten, seitlich laufen, um Deckungen herum per Wegkarte suchen.
// Angriffe: Zustandsautomat mit sichtbarem Ausholen (windup), damit Treffer vermeidbar sind.
import { ARENA, ROBOT, STEP_UP, WEAPONS } from './balance.js';
import { angleDiff, circleHitsRect, clamp, dist, topAt, turnToward } from './geometry.js';

export const REACH_UP = 70; // Nahkampf trifft nur bei weniger Höhenunterschied
const CELL = 50;
const CLIMB = 35; // so viel darf der Boden von Zelle zu Zelle steigen: Rampen ja, Wände nein
const COLS = ARENA.w / CELL;
const ROWS = ARENA.h / CELL;

export function createRobot(form, number, start) {
  return {
    form, number, x: start.x, y: start.y, px: start.x, py: start.y, z: 0, pz: 0, vz: 0, floor: 0, grounded: true, vx: 0, vy: 0, kx: 0, ky: 0, r: ROBOT.radius,
    hp: form.hp, maxHp: form.hp, angle: Math.PI, dead: false, hurtT: 0, booting: false, moving: false,
    shield: !!form.shield, burn: null, frost: 0, slow: 1, action: null, restT: 0.5, strafe: 1, strafeT: 0, stunT: 0, chargeCd: 0,
    dodge: null, dodgeCd: 0, hitReactT: 0, seesT: 0, lastKnown: null, heard: null, searchT: 0, flow: null, flowKey: '',
  };
}

export function robotShieldUp(r) {
  // Für den dicken Schuss, den Sturmlauf und den Hieb nimmt er das Schild zur Seite.
  return r.shield && r.stunT <= 0 && (!r.action || r.action.type === 'burst');
}

export function robotShieldBlocks(r, fromAngle) {
  return robotShieldUp(r) && Math.abs(angleDiff(r.angle, fromAngle)) < ROBOT.shieldArc;
}

export function updateRobot(round, dt) {
  const r = round.robot, p = round.player, form = r.form;
  if (r.dead) return;
  for (const k of ['restT', 'strafeT', 'chargeCd', 'dodgeCd']) r[k] = Math.max(0, r[k] - dt);

  if (r.stunT > 0) {
    r.stunT = Math.max(0, r.stunT - dt);
    r.vx = r.vy = 0;
    r.moving = false;
    round.moveActor(r, 0, 0);
    return;
  }

  // Wahrnehmung: Er sieht den Spieler verzögert, hört aber laute Waffen.
  const visible = !p.dead && !round.hidden && round.lineOfSight(r, p);
  r.seesT = visible ? r.seesT + dt : 0;
  const sees = r.seesT > round.diff.reaction * 0.6;
  const seen = round.perceivedPlayer();
  if (sees) {
    r.lastKnown = { x: seen.x, y: seen.y, z: seen.z };
    r.searchT = 0;
  } else if (r.heard) {
    r.lastKnown = r.heard;
    r.searchT = 0;
  }
  r.heard = null;

  if (r.action) {
    runAction(round, r, seen, dt);
    return;
  }

  // Ausweichen (Turbo): vor schnellen Kugeln, nach Treffern, weg von Bomben.
  if (r.dodge) {
    r.dodge.t -= dt;
    const hit = round.moveActor(r, r.dodge.x * ROBOT.dodge.speed, r.dodge.y * ROBOT.dodge.speed);
    if (r.dodge.t <= 0 || hit) r.dodge = null;
    return;
  }
  if (r.hitReactT > 0) r.hitReactT -= dt;
  if (form.dodge && r.dodgeCd <= 0 && !r.burn) {
    const away = dodgeDirection(round, r);
    if (away) {
      r.dodge = { ...away, t: ROBOT.dodge.time };
      r.dodgeCd = ROBOT.dodge.cooldown;
      round.emit('dodge', { x: r.x, y: r.y, angle: Math.atan2(away.y, away.x) });
      return;
    }
  }

  // Blickrichtung
  const target = r.lastKnown ?? { x: ARENA.w / 2, y: ARENA.h / 2, z: round.groundAt(ARENA.w / 2, ARENA.h / 2) };
  const d = Math.hypot(target.x - r.x, target.y - r.y);
  const wish = moveWish(round, r, target, d, sees, dt);
  const face = sees ? Math.atan2(target.y - r.y, target.x - r.x) : Math.atan2(wish.y, wish.x);
  if (sees || wish.x || wish.y) r.angle = turnToward(r.angle, face, form.turn * dt);

  const k = 1 - Math.exp(-9 * dt);
  r.vx += (wish.x * form.speed - r.vx) * k;
  r.vy += (wish.y * form.speed - r.vy) * k;
  r.moving = Math.hypot(r.vx, r.vy) > 20;
  if (round.moveActor(r, r.vx, r.vy) && r.strafeT < 1) {
    r.strafe *= -1;
    r.strafeT = 1.2 + round.random();
  }

  if (sees && r.restT <= 0 && Math.abs(angleDiff(r.angle, face)) < 0.35) chooseAttack(round, r, d);
}

function chooseAttack(round, r, d) {
  const { form } = r;
  const { swing, charge } = ROBOT;
  if (form.melee && d < swing.reach && sameLevel(r, r.lastKnown)) return startAction(round, r, 'swing', swing.windup);
  const options = Object.entries(form.attacks).filter(([type]) => {
    if (type !== 'charge') return true;
    return r.chargeCd <= 0 && d > 130 && d < charge.distance && round.clearPath(r, r.lastKnown, 10);
  });
  let pick = round.random() * options.reduce((s, [, w]) => s + w, 0);
  for (const [type, weight] of options) {
    pick -= weight;
    if (pick <= 0) return startAction(round, r, type, ROBOT[type].windup);
  }
}

function startAction(round, r, type, windup) {
  r.action = { type, phase: 'windup', t: 0, windup, shots: 0, error: round.random.gauss() * round.diff.aimError };
  round.emit('telegraph', { attack: type, x: r.x, y: r.y });
}

function finishAction(round, r, extraRest = 0) {
  r.action = null;
  r.restT = round.random.range(...r.form.rest) + extraRest;
}

// Zielpunkt mit Vorhalt je nach Schwierigkeitsgrad.
function aimAngle(round, r, seen, speed) {
  const t = (Math.hypot(seen.x - r.x, seen.y - r.y) / speed + round.diff.reaction) * round.diff.lead;
  return Math.atan2(seen.y + seen.vy * t - r.y, seen.x + seen.vx * t - r.x);
}

// Er zielt auf Brusthöhe eines stehenden Spielers, auch nach oben. Wer springt, lässt Schüsse unter sich durch.
function fire(round, r, seen, angle, cfg, source) {
  const b = round.makeBullet('robot', r, angle, cfg.speed, cfg.damage, cfg.bulletRadius, cfg.range, source);
  b.vz = ((seen.z + (sameLevel(r, seen) ? 40 : 55) - r.z - ROBOT.muzzle) * cfg.speed) / Math.max(120, Math.hypot(seen.x - r.x, seen.y - r.y));
  round.bullets.push(b);
}

function runAction(round, r, seen, dt) {
  const a = r.action, p = round.player;
  const cfg = ROBOT[a.type];
  a.t += dt;
  let speedFactor = 0;

  if (a.type === 'burst') {
    // Beim Schießen dreht er kaum: Das ist das Fenster, um hinter ihn zu kommen.
    r.angle = turnToward(r.angle, aimAngle(round, r, seen, cfg.speed) + a.error, r.form.turn * dt * (r.shield ? 0.35 : 1));
    speedFactor = 0.45;
    if (a.t >= cfg.windup + a.shots * cfg.interval) {
      a.phase = 'fire';
      a.shots++;
      const angle = r.angle + round.random.gauss() * round.diff.aimError * 0.45;
      fire(round, r, seen, angle, cfg, 'burst');
      round.emit('shot', { by: 'robot', weapon: 'burst', x: r.x, y: r.y, angle });
      if (a.shots >= r.form.shots) finishAction(round, r);
    }
  } else if (a.type === 'heavy') {
    if (a.t < cfg.windup - cfg.lock) {
      r.angle = turnToward(r.angle, aimAngle(round, r, seen, cfg.speed) + a.error, r.form.turn * dt);
    } else a.phase = 'locked';
    if (a.t >= cfg.windup) {
      fire(round, r, seen, r.angle, cfg, 'heavy');
      round.emit('shot', { by: 'robot', weapon: 'heavy', x: r.x, y: r.y, angle: r.angle });
      r.kx -= Math.cos(r.angle) * 160;
      r.ky -= Math.sin(r.angle) * 160;
      finishAction(round, r, 0.3);
    }
  } else if (a.type === 'swing') {
    if (a.t < cfg.windup) {
      r.angle = turnToward(r.angle, Math.atan2(seen.y - r.y, seen.x - r.x), 2.5 * dt);
      speedFactor = 0.25;
    } else if (a.phase === 'windup') {
      a.phase = 'recover';
      round.emit('swing', { by: 'robot' });
      const toPlayer = Math.atan2(p.y - r.y, p.x - r.x);
      if (sameLevel(r, p) && dist(r, p) - p.r < cfg.reach && (dist(r, p) < r.r || Math.abs(angleDiff(r.angle, toPlayer)) < cfg.arc) && round.lineOfSight(r, p)) {
        round.hurtPlayer(cfg.damage, r.x, r.y, 'swing', 320);
      }
    } else if (a.t >= cfg.windup + cfg.recover) finishAction(round, r);
  } else if (a.type === 'charge') {
    if (a.phase === 'windup') {
      if (a.t < cfg.windup - cfg.lock) {
        r.angle = turnToward(r.angle, aimAngle(round, r, seen, cfg.speed) + a.error, 8 * dt);
      }
      if (a.t >= cfg.windup) {
        a.phase = 'dash';
        a.left = cfg.distance;
        a.hit = false;
        round.emit('charge', { x: r.x, y: r.y, angle: r.angle });
      }
    } else {
      r.vx = Math.cos(r.angle) * cfg.speed;
      r.vy = Math.sin(r.angle) * cfg.speed;
      const touched = round.moveActor(r, r.vx, r.vy);
      a.left -= cfg.speed * dt;
      if (!a.hit && !p.dead && sameLevel(r, p) && dist(r, p) < r.r + p.r + 6) {
        a.hit = true;
        round.hurtPlayer(cfg.damage, r.x, r.y, 'charge', 520);
      }
      if (touched && !touched.solid) round.hurtCover(touched, Infinity);
      else if (touched && blockedAhead(round, r)) {
        r.chargeCd = cfg.cooldown;
        r.stunT = cfg.stun;
        r.action = null;
        r.restT = 0.3;
        round.stats.crashes++;
        round.emit('crash', { x: r.x + Math.cos(r.angle) * r.r, y: r.y + Math.sin(r.angle) * r.r });
        return;
      }
      if (a.left <= 0) {
        r.chargeCd = cfg.cooldown;
        finishAction(round, r, 0.35);
      }
      return;
    }
  }
  r.moving = speedFactor > 0;
  const s = r.form.speed * speedFactor;
  if (r.action?.type === 'swing') round.moveActor(r, Math.cos(r.angle) * s, Math.sin(r.angle) * s);
  else {
    const side = r.angle + (Math.PI / 2) * r.strafe;
    r.vx = Math.cos(side) * s;
    r.vy = Math.sin(side) * s;
    round.moveActor(r, r.vx, r.vy);
  }
}

export const sameLevel = (a, b) => Math.abs(a.z - b.z) < REACH_UP;

// Frontal gegen Container oder Bande? Entlangschrammen zählt nicht.
function blockedAhead(round, r) {
  const x = r.x + Math.cos(r.angle) * 14, y = r.y + Math.sin(r.angle) * 14;
  if (x < r.r || y < r.r || x > ARENA.w - r.r || y > ARENA.h - r.r) return true;
  return round.covers.some((c) => c.alive && c.solid && topAt(c, x, y) > r.z + STEP_UP && circleHitsRect(x, y, r.r - 2, c));
}

function dodgeDirection(round, r) {
  const { reaction } = round.diff;
  const free = (dx, dy) => {
    const len = ROBOT.dodge.speed * ROBOT.dodge.time;
    const to = { x: r.x + dx * len, y: r.y + dy * len };
    return to.x > r.r && to.y > r.r && to.x < ARENA.w - r.r && to.y < ARENA.h - r.r && round.clearPath(r, { ...to, z: round.groundAt(to.x, to.y) }, r.r * 0.8);
  };
  const sideways = (angle) => {
    const x = -Math.sin(angle) * r.strafe, y = Math.cos(angle) * r.strafe;
    if (free(x, y)) return { x, y };
    if (free(-x, -y)) return { x: -x, y: -y };
    return null;
  };
  for (const b of round.bombs) {
    const def = WEAPONS[b.weapon];
    if (def.smoke || b.t < reaction || Math.hypot(b.x1 - r.x, b.y1 - r.y) > def.blast + r.r) continue;
    const a = Math.atan2(r.y - b.y1, r.x - b.x1);
    if (free(Math.cos(a), Math.sin(a))) return { x: Math.cos(a), y: Math.sin(a) };
  }
  for (const b of round.bullets) {
    if (b.owner !== 'player' || b.age < reaction * 0.5) continue;
    const dx = r.x - b.x, dy = r.y - b.y;
    const along = (dx * b.vx + dy * b.vy) / b.speed;
    const across = Math.abs(dx * b.vy - dy * b.vx) / b.speed;
    if (along < 0 || across > r.r + 12 || along / b.speed > 0.6) continue;
    if (robotShieldBlocks(r, b.angle + Math.PI)) continue;
    return sideways(b.angle);
  }
  // Nahkampf-Abstand mag er nicht: Satz nach hinten.
  const p = round.player;
  if (p.swing && dist(r, p) < 190 && r.seesT > reaction) {
    const a = Math.atan2(r.y - p.y, r.x - p.x);
    if (free(Math.cos(a), Math.sin(a))) return { x: Math.cos(a), y: Math.sin(a) };
    return sideways(a);
  }
  if (r.hitReactT < 0) {
    r.hitReactT = 0;
    return sideways(r.angle);
  }
  return null;
}

function moveWish(round, r, target, d, sees, dt) {
  const direct = { x: (target.x - r.x) / (d || 1), y: (target.y - r.y) / (d || 1) };
  const near70 = d < 70 && sameLevel(r, target);
  if (!sees) {
    if (near70 || !r.lastKnown) {
      // Spur verloren: kurz umsehen, dann hört er die Schritte des Spielers.
      r.searchT += dt;
      if (r.searchT > 0.8) {
        // Im Rauch hat er keine Ahnung und tapst irgendwohin.
        const x = clamp(r.x + (round.random() - 0.5) * 500, 60, ARENA.w - 60), y = clamp(r.y + (round.random() - 0.5) * 500, 60, ARENA.h - 60);
        r.lastKnown = round.hidden ? { x, y, z: round.groundAt(x, y) } : { x: round.player.x, y: round.player.y, z: round.player.floor };
        r.searchT = 0;
      }
      if (near70) return { x: 0, y: 0 };
    }
    return pathDirection(round, r, target) ?? direct;
  }
  if (r.strafeT <= 0) {
    r.strafe = round.random() < 0.5 ? -1 : 1;
    r.strafeT = 1 + round.random() * 1.6;
  }
  const [near, far] = r.form.keep;
  // Wer nur im Nahkampf trifft, muss auf dieselbe Höhe.
  if (near === 0 && !sameLevel(r, target)) return pathDirection(round, r, target) ?? direct;
  let toward = 0;
  if (d > far) toward = 1;
  else if (d < near) toward = -0.8;
  if (toward > 0 && !round.clearPath(r, target, r.r * 0.9)) return pathDirection(round, r, target) ?? direct;
  const strafe = r.form.melee && !r.form.shield ? 0 : 0.85 * r.strafe;
  const x = direct.x * toward - direct.y * strafe, y = direct.y * toward + direct.x * strafe;
  const len = Math.hypot(x, y) || 1;
  return { x: x / len, y: y / len };
}

// Wegkarte: Entfernung jeder Zelle zum Ziel (Breitensuche). Neu nur, wenn Ziel oder Deckungen wechseln.
export function pathDirection(round, r, target) {
  if (round.clearPath(r, target, r.r * 0.9)) return null;
  const col = (v) => Math.min(COLS - 1, Math.max(0, Math.floor(v / CELL)));
  const row = (v) => Math.min(ROWS - 1, Math.max(0, Math.floor(v / CELL)));
  const goal = row(target.y) * COLS + col(target.x);
  const key = `${goal}/${round.coverVersion}`;
  if (r.flowKey !== key) {
    r.flowKey = key;
    Object.assign(r, buildFlow(round, goal));
  }
  const c = col(r.x), w = row(r.y), { flow, heights } = r;
  // Auf einer Rampe zählt die Höhe der Zelle, sonst pendelt er zwischen zwei Zellen hin und her.
  const own = heights[w * COLS + c], z0 = Math.abs(own - r.z) < 40 ? Math.max(own, r.z) : r.z;
  const open = (i, z) => flow[i] >= 0 && heights[i] - z <= CLIMB;
  let best = null, bestValue = Infinity;
  for (let y = Math.max(0, w - 1); y <= Math.min(ROWS - 1, w + 1); y++) {
    for (let x = Math.max(0, c - 1); x <= Math.min(COLS - 1, c + 1); x++) {
      if (x === c && y === w) continue;
      const i = y * COLS + x, diagonal = x !== c && y !== w;
      if (!open(i, z0)) continue;
      // Schräg am besten nur, wenn beide Nachbarn frei und etwa gleich hoch sind. Sonst als Notausgang aus einer Ecke.
      const tight = diagonal && [w * COLS + x, y * COLS + c].some((n) => !open(n, z0) || Math.abs(heights[n] - heights[i]) > CLIMB);
      const cost = flow[i] + (diagonal ? 0.4 : 0) + (tight ? 1000 : 0);
      if (cost < bestValue) {
        bestValue = cost;
        best = { x: (x + 0.5) * CELL - r.x, y: (y + 0.5) * CELL - r.y };
      }
    }
  }
  if (!best) return null;
  const len = Math.hypot(best.x, best.y) || 1;
  return { x: best.x / len, y: best.y / len };
}

export function buildFlow(round, goal) {
  const flow = new Int16Array(COLS * ROWS).fill(-1), heights = new Float32Array(COLS * ROWS), free = new Uint8Array(COLS * ROWS);
  for (let i = 0; i < free.length; i++) {
    const x = ((i % COLS) + 0.5) * CELL, y = (Math.floor(i / COLS) + 0.5) * CELL;
    heights[i] = round.groundAt(x, y);
    free[i] = round.covers.some((c) => c.alive && circleHitsRect(x, y, ROBOT.radius * 0.8, c)
      && topAt(c, clamp(x, c.x, c.x + c.w), clamp(y, c.y, c.y + c.h)) > heights[i] + STEP_UP) ? 0 : 1;
  }
  // Rückwärts vom Ziel: n -> i geht, wenn i nicht zu hoch über n liegt. Hinunterspringen geht immer.
  const queue = [goal];
  flow[goal] = 0;
  for (let q = 0; q < queue.length; q++) {
    const i = queue[q], x = i % COLS;
    for (const [n, ok] of [[i - 1, x > 0], [i + 1, x < COLS - 1], [i - COLS, i >= COLS], [i + COLS, i + COLS < free.length]]) {
      if (ok && free[n] && flow[n] < 0 && heights[i] - heights[n] <= CLIMB) {
        flow[n] = flow[i] + 1;
        queue.push(n);
      }
    }
  }
  return { flow, heights };
}
