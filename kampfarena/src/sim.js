// Kampflogik ohne Grafik und Ton. Läuft in festen Schritten, meldet alles Sicht- und Hörbare
// über `events` und ist mit gleichem `seed` reproduzierbar (Tests, Balance-Läufe).
import {
  ARENA, ROUND, PLAYER, ROBOT, SCOPE, WEAPONS, SLOTS, START_LOADOUT, DIFFICULTY, FORMS, MAP, STEP_UP,
} from './balance.js';
import { angleDiff, circleHitsRect, clamp, dist, makeRandom, pushOutOfRect, segmentBlock, segmentRect, topAt } from './geometry.js';
import { REACH_UP, createRobot, updateRobot, robotShieldBlocks } from './robot.js';

export const STEP = 1 / 60;
export const NO_INPUT = Object.freeze({ mx: 0, my: 0, ax: 0, ay: 0, aiming: false, slot: null, jump: false, scope: false });
// Aus der Ego-Sicht kommen zusätzlich yaw und pitch (Blickrichtung in Rad). Ohne sie gilt ax/ay
// als Zielrichtung in der Ebene, so spielt der Testspieler.

const BODY = 62; // Körpermitte, für Sichtlinien
const HISTORY = 48; // Schritte Positionsgedächtnis für die Reaktionszeit des Roboters

export class Round {
  constructor({ difficulty = 'normal', loadout = START_LOADOUT, seed = 1, startForm = 1, boot = false } = {}) {
    this.difficultyId = difficulty;
    this.diff = DIFFICULTY[difficulty];
    this.loadout = { ...loadout };
    this.random = makeRandom(seed);
    this.score = { player: startForm - 1, robot: 0 };
    this.boot = boot; // Einstieg: Roboter startet erst, wenn die Steuerung sitzt
    this.events = [];
    this.time = 0;
    this.stats = {
      eliminations: 0, damage: 0, shots: 0, hits: 0, shieldsBroken: 0, crashes: 0,
      byWeapon: {}, deaths: [], bestForm: startForm, fightTime: 0,
      closest: 1, longest: 0, // knappster verlorener Kampf (Restenergie KOBOLT), längster Kampf
    };
    this.startFight();
  }

  get form() { return FORMS[Math.min(this.score.player, FORMS.length - 1)]; }
  get formNumber() { return Math.min(this.score.player, FORMS.length - 1) + 1; }

  emit(type, data = {}) { this.events.push({ type, ...data }); }

  takeEvents() {
    const list = this.events;
    this.events = [];
    return list;
  }

  startFight() {
    this.phase = 'countdown';
    this.phaseT = this.shownForm === this.formNumber ? 0 : -ROUND.reveal;
    this.shownForm = this.formNumber;
    this.fightT = 0;
    this.lastCount = 0;
    this.photoT = null;
    this.covers = MAP.covers.map((c, id) => ({ ...c, id, alive: true, maxHp: c.hp ?? Infinity, hurtT: 0 }));
    this.coverVersion = (this.coverVersion ?? 0) + 1;
    this.bullets = [];
    this.bombs = [];
    this.clouds = [];
    this.hidden = false; // Rauch zwischen KOBOLT und Spieler
    const s = MAP.playerStart;
    this.player = {
      x: s.x, y: s.y, px: s.x, py: s.y, vx: 0, vy: 0, kx: 0, ky: 0, r: PLAYER.radius, z: 0, floor: 0, grounded: true, pz: 0, vz: 0, pitch: 0,
      hp: PLAYER.hp, maxHp: PLAYER.hp, angle: 0, dead: false, hurtT: 0, moving: false,
      slot: 'primary', previousSlot: 'primary', switchT: 0, fireT: 0, swing: null, throwAim: null, scoped: false,
      draw: 0, drawAngle: 0, holdT: 0, guard: false, heal: null, beam: null, // Spannen, Blocken, Heilen, Strahl
      weapons: Object.fromEntries(SLOTS.map((slot) => {
        const id = this.loadout[slot];
        return [slot, { id, def: WEAPONS[id], ammo: WEAPONS[id].mag ?? 1, cooldown: 0, reloadT: 0, idleT: 0, fuel: 1 }];
      })),
    };
    this.robot = createRobot(this.form, this.formNumber, MAP.robotStart);
    this.robot.booting = this.boot;
    this.history = Array.from({ length: HISTORY }, () => ({ x: s.x, y: s.y, z: 0, vx: 0, vy: 0 }));
    this.stats.bestForm = Math.max(this.stats.bestForm, this.formNumber);
    this.emit('intro', { form: this.formNumber });
  }

  wakeRobot() {
    if (!this.robot.booting) return;
    this.robot.booting = false;
    this.boot = false;
    this.emit('wake');
  }

  // Wo hat der Roboter den Spieler vor seiner Reaktionszeit gesehen?
  perceivedPlayer() {
    const back = clamp(Math.round(this.diff.reaction / STEP), 0, HISTORY - 1);
    return this.history[this.history.length - 1 - back];
  }

  step(input = NO_INPUT) {
    this.phaseT += STEP;
    for (const o of [this.player, this.robot, ...this.bullets]) { o.px = o.x; o.py = o.y; o.pz = o.z; }
    this.player.hurtT = Math.max(0, this.player.hurtT - STEP);
    this.robot.hurtT = Math.max(0, this.robot.hurtT - STEP);
    for (const c of this.covers) if (c.hurtT > 0) c.hurtT -= STEP;

    if (this.phase === 'countdown') {
      if (this.phaseT < 0) return;
      const beat = Math.min(3, Math.floor(this.phaseT / (ROUND.countdown / 3)) + 1);
      if (beat !== this.lastCount && this.phaseT < ROUND.countdown) {
        this.lastCount = beat;
        this.emit('count', { n: 4 - beat });
      }
      this.selectSlot(input.slot);
      if (this.phaseT >= ROUND.countdown) {
        this.phase = 'fight';
        this.phaseT = 0;
        this.emit('go');
      }
      return;
    }
    if (this.phase === 'ko') {
      if (this.phaseT >= ROUND.koPause) {
        const { player, robot } = this.score;
        if (player >= ROUND.pointsToWin || robot >= ROUND.pointsToWin) {
          this.phase = 'over';
          this.emit('over', { won: player >= ROUND.pointsToWin });
        } else this.startFight();
      }
      return;
    }
    if (this.phase === 'over') return;

    this.time += STEP;
    this.stats.fightTime += STEP;
    this.fightT += STEP;
    this.updatePlayer(this.player.dead ? NO_INPUT : input);
    this.updateClouds();
    this.updateBurn();
    const r = this.robot;
    // Kälte bremst alles an ihm: Laufen, Drehen, Ausholen.
    r.frost = Math.max(0, r.frost - STEP / WEAPONS.frost.thaw);
    r.slow = 1 - WEAPONS.frost.slow * r.frost;
    if (!r.booting) updateRobot(this, STEP * r.slow);
    this.settle(this.robot);
    this.updateBullets();
    this.updateBombs();
    this.checkElimination();
  }

  // ---------- Spieler ----------

  selectSlot(slot) {
    const p = this.player;
    if (!slot || slot === p.slot || p.dead || p.heal) return;
    p.previousSlot = p.slot === 'gadget' ? p.previousSlot : p.slot;
    p.slot = slot;
    p.switchT = 0.12;
    p.swing = null;
    p.throwAim = p.beam = null;
    p.draw = p.holdT = 0;
    p.guard = false;
    this.emit('switch', { slot });
  }

  updatePlayer(input) {
    const p = this.player;
    this.selectSlot(input.slot);
    const weapon = p.weapons[p.slot];
    const def = weapon.def;
    const aimMag = Math.min(1, Math.hypot(input.ax, input.ay));
    const firstPerson = input.yaw !== undefined;
    const attacking = input.aiming && !p.heal && (firstPerson || aimMag >= PLAYER.fireThreshold);

    p.scoped = !!input.scope && !!def.scope && !p.dead && p.switchT === 0;

    // Laufen
    const mag = Math.min(1, Math.hypot(input.mx, input.my));
    const factor = p.guard ? def.guard.moveFactor : attacking || p.heal ? def.moveFactor : def.carry ?? 1;
    const speed = PLAYER.speed * (p.scoped ? Math.min(factor, SCOPE.moveFactor) : factor);
    const dir = Math.atan2(input.my, input.mx);
    const tx = Math.cos(dir) * mag * speed;
    const ty = Math.sin(dir) * mag * speed;
    const k = 1 - Math.exp(-PLAYER.accel * STEP);
    p.vx += (tx - p.vx) * k;
    p.vy += (ty - p.vy) * k;
    p.moving = mag > 0.1;
    this.moveActor(p, p.vx, p.vy);
    if (input.jump && p.grounded && !p.dead) {
      p.vz = PLAYER.jump;
      p.grounded = false;
      this.emit('jump');
    }
    if (this.settle(p) > 90) this.emit('landed');

    // Zielen
    if (firstPerson) { p.angle = input.yaw; p.pitch = input.pitch; } else if (input.aiming && aimMag > 0.12) p.angle = this.assistedAngle(Math.atan2(input.ay, input.ax), def);
    else if (p.moving) p.angle += angleDiff(p.angle, dir) * Math.min(1, 12 * STEP);

    // Waffen pflegen: auch weggesteckte Waffen laden nach.
    p.switchT = Math.max(0, p.switchT - STEP);
    for (const slot of SLOTS) {
      const w = p.weapons[slot];
      const waiting = w.cooldown > 0;
      w.cooldown = Math.max(0, w.cooldown - STEP);
      if (w.def.kind === 'beam') {
        if (waiting) { if (w.cooldown === 0) w.fuel = 1; } else if (!attacking || slot !== p.slot) w.fuel = Math.min(1, w.fuel + STEP / w.def.recharge);
      }
      if (!w.def.mag) continue;
      w.idleT += STEP;
      if (w.reloadT > 0) {
        w.reloadT -= STEP;
        if (w.reloadT <= 0) {
          w.reloadT = 0;
          w.ammo = w.def.mag;
          if (slot === p.slot) this.emit('reloaded');
        }
      } else if (w.ammo < w.def.mag && (w.ammo === 0 || slot !== p.slot || w.idleT > 0.9)) {
        w.reloadT = w.def.reload;
        if (slot === p.slot) this.emit('reload');
      }
    }

    const ready = p.switchT === 0 && weapon.cooldown === 0 && !p.dead;
    p.holdT = attacking ? p.holdT + STEP : 0;
    if (def.kind === 'gun') {
      if (attacking && ready && weapon.ammo > 0) this.shoot(weapon, def.damage, firstPerson);
    } else if (def.kind === 'draw') {
      if (attacking && ready && weapon.ammo > 0) {
        if (p.draw === 0) this.emit('draw', { weapon: weapon.id });
        weapon.reloadT = weapon.idleT = 0;
        p.draw = Math.min(1, p.draw + STEP / def.draw);
        p.drawAngle = p.angle;
      } else if (p.draw > 0) {
        const power = p.draw;
        p.draw = 0;
        if (!firstPerson) p.angle = p.drawAngle;
        if (!input.cancel && !p.dead && power >= def.minDraw) this.shoot(weapon, def.damage[0] + (def.damage[1] - def.damage[0]) * power ** 1.5, firstPerson, power);
      }
    } else if (def.kind === 'melee') {
      p.guard = !!def.guard && attacking && !p.swing && p.holdT > def.guard.after;
      if (def.saw) {
        if (attacking && ready) {
          weapon.cooldown = 1 / def.rate;
          this.emit('saw');
          this.playerStrike(def, weapon.id);
          if (def.loud) this.robot.heard = { x: p.x, y: p.y, z: p.floor };
        }
      } else if (attacking && ready && !p.swing && !p.guard) {
        weapon.cooldown = 1 / def.rate;
        p.swing = { t: def.windup, weapon: weapon.id };
        this.emit('swing', { by: 'player', weapon: weapon.id });
      }
    } else if (def.kind === 'heal') {
      if (attacking && ready && p.hp < p.maxHp) {
        p.heal = { t: def.use };
        this.emit('heal');
      }
      if (p.heal && !p.dead) {
        p.hp = Math.min(p.maxHp, p.hp + (def.heal / def.use) * STEP);
        p.heal.t -= STEP;
        if (p.heal.t <= 0) {
          p.heal = null;
          weapon.cooldown = def.recharge;
          this.emit('healed');
          this.selectSlot(p.previousSlot);
        }
      }
    } else if (def.kind === 'beam') {
      p.beam = null;
      if (attacking && ready && weapon.fuel > 0) {
        this.fireBeam(def, weapon.id, firstPerson);
        weapon.fuel -= STEP / def.drain;
        if (weapon.fuel <= 0) {
          weapon.cooldown = def.recharge;
          p.beam = null;
          this.selectSlot(p.previousSlot);
        }
      }
    } else if (def.kind === 'throw') {
      // Ziehen zeigt das Ziel, Loslassen wirft, zurück in die Mitte bricht ab.
      if (input.cancel) p.throwAim = null;
      else if (attacking) {
        const f = (aimMag - PLAYER.fireThreshold) / (1 - PLAYER.fireThreshold);
        const reach = firstPerson ? clamp(this.throwDistance(), def.minRange, def.range) : def.minRange + f * (def.range - def.minRange);
        p.throwAim = {
          x: clamp(p.x + Math.cos(p.angle) * reach, 20, ARENA.w - 20),
          y: clamp(p.y + Math.sin(p.angle) * reach, 20, ARENA.h - 20),
        };
        p.throwAim.z = this.groundAt(p.throwAim.x, p.throwAim.y);
      } else if (input.aiming) p.throwAim = null;
      else if (p.throwAim) {
        if (weapon.cooldown === 0) {
          this.bombs.push({
            x0: p.x, y0: p.y, z0: p.z, x1: p.throwAim.x, y1: p.throwAim.y, z1: p.throwAim.z, t: 0, landed: false, weapon: weapon.id,
          });
          weapon.cooldown = def.recharge;
          this.emit('throw', { x: p.x, y: p.y });
          p.throwAim = null;
          this.selectSlot(p.previousSlot);
        } else p.throwAim = null;
      }
    }

    if (p.swing) {
      p.swing.t -= STEP;
      if (p.swing.t <= 0) {
        this.playerStrike(WEAPONS[p.swing.weapon], p.swing.weapon);
        p.swing = null;
      }
    }
    // Im Rauch bleibt sein letztes Bild vom Spieler stehen.
    this.hidden = this.smokeBetween(this.robot, p);
    this.history.push(this.hidden ? { ...this.history.at(-1), vx: 0, vy: 0 } : { x: p.x, y: p.y, z: p.floor, vx: p.vx, vy: p.vy });
    this.history.shift();
  }

  // Ein Schuss der gehaltenen Waffe, bei Schrot mit mehreren Kugeln.
  shoot(weapon, damage, firstPerson, power = 1) {
    const p = this.player, r = this.robot, { def } = weapon;
    // Schießen bricht ein noch laufendes Nachladen mit Restmunition ab.
    weapon.reloadT = weapon.idleT = 0;
    if (def.mag) weapon.ammo--;
    weapon.cooldown = 1 / def.rate;
    const aim = firstPerson ? this.assistedView(def) : { angle: p.angle, pitch: 0 }, n = def.pellets ?? 1;
    const spread = def.spread * (p.scoped && n === 1 ? SCOPE.spread : 1);
    let bullet = null;
    for (let i = 0; i < n; i++) {
      const a = aim.angle + this.random.gauss() * spread, up = aim.pitch + (firstPerson ? this.random.gauss() * spread * 0.6 : 0);
      bullet = this.makeBullet('player', p, a, def.speed, damage, def.bulletRadius, def.range, weapon.id);
      bullet.share = 1 / n;
      bullet.z = bullet.pz = p.z + (firstPerson ? PLAYER.eye : 60);
      // Ohne Blickhöhe (Testspieler) gleicht der Schuss den Höhenunterschied selbst aus.
      bullet.vz = (firstPerson ? Math.tan(up) : (r.z - p.z) / Math.max(60, dist(p, r))) * def.speed;
      this.bullets.push(bullet);
    }
    this.stats.shots++;
    this.emit('shot', { by: 'player', weapon: weapon.id, x: p.x, y: p.y, angle: p.angle, bullet, power });
    if (def.loud) r.heard = { x: p.x, y: p.y, z: p.floor };
  }

  // Froststrahl: trifft sofort, wirkt auch durchs Schild (nur der kleine Schaden prallt ab).
  fireBeam(def, id, firstPerson) {
    const p = this.player, r = this.robot, aim = firstPerson ? this.assistedView(def) : { angle: p.angle, pitch: 0 }, d = dist(p, r);
    const height = firstPerson ? p.z + PLAYER.eye + Math.tan(aim.pitch) * d : r.z + 60;
    const hit = !r.dead && d < def.range && Math.abs(angleDiff(aim.angle, Math.atan2(r.y - p.y, r.x - p.x))) < Math.atan((r.r + 8) / d)
      && height > r.z - 8 && height < r.z + ROBOT.height + 8 && this.lineOfSight(p, r);
    const slope = firstPerson ? Math.tan(aim.pitch) : (r.z - p.z) / Math.max(60, d);
    p.beam = { angle: aim.angle, slope, hit, length: hit ? d : this.rayLength(p.x, p.y, p.z + PLAYER.eye - 12, aim.angle, slope, def.range) };
    if (p.beamT === undefined || (p.beamT -= STEP) <= 0) {
      p.beamT = 0.2;
      this.emit('beam', { hit });
      if (hit) this.hurtRobot(def.dps * 0.2, p.x, p.y, id);
    }
    if (hit) r.frost = Math.min(1, r.frost + STEP / def.freeze + STEP / def.thaw);
  }

  // Im vergrößerten Bild sähe die volle Zielhilfe aus wie ein Treffer weit daneben.
  get aimAssist() { return PLAYER.aimAssist * (this.player.scoped ? SCOPE.spread : 1); }

  // Zieht den Schuss sanft zum Roboter. Alles zwischen "direkt drauf" und "richtig vorgehalten"
  // bleibt unverändert, damit gutes Vorhalten nicht bestraft wird.
  assistedAngle(raw, def) {
    const p = this.player, r = this.robot;
    if (def.kind === 'throw' || r.dead || !this.lineOfSight(p, r)) return raw;
    const direct = Math.atan2(r.y - p.y, r.x - p.x);
    const t = def.speed ? dist(p, r) / def.speed : 0;
    const lead = angleDiff(direct, Math.atan2(r.y + r.vy * t - p.y, r.x + r.vx * t - p.x));
    const off = angleDiff(direct, raw);
    const nearest = clamp(off, Math.min(0, lead), Math.max(0, lead));
    return Math.abs(off - nearest) <= this.aimAssist + Math.atan(r.r / dist(p, r)) ? direct + nearest : raw;
  }

  // Dasselbe für die Ego-Sicht, zusätzlich in der Höhe. Die Kamera bleibt dabei unberührt.
  assistedView(def) {
    const p = this.player, angle = this.assistedAngle(p.angle, def);
    if (angle === p.angle) return { angle, pitch: p.pitch };
    const d = dist(p, this.robot), eye = PLAYER.eye + p.z;
    const pitch = clamp(p.pitch, Math.atan2(this.robot.z + 14 - eye, d), Math.atan2(this.robot.z + ROBOT.height - 10 - eye, d));
    return Math.abs(pitch - p.pitch) <= this.aimAssist ? { angle, pitch } : { angle: p.angle, pitch: p.pitch };
  }

  // Wohin die Bombe fliegt: Steht KOBOLT im Fadenkreuz, vor seine Füße. Sonst dorthin, wo der Blick
  // von oben auf Boden, Rampe oder Container trifft. Über Seitenwände wird hinweggeworfen.
  throwDistance() {
    const p = this.player, r = this.robot, eye = PLAYER.eye + p.z, d = dist(p, r), slope = Math.tan(p.pitch);
    const onRobot = !r.dead && Math.abs(angleDiff(p.angle, Math.atan2(r.y - p.y, r.x - p.x))) < Math.atan(r.r / d) && eye + slope * d > r.z && eye + slope * d < r.z + ROBOT.height;
    if (onRobot && this.lineOfSight(p, r)) return d;
    let inside = false;
    for (let t = 10; t < 700; t += 10) {
      const z = eye + slope * t, ground = this.groundAt(p.x + Math.cos(p.angle) * t, p.y + Math.sin(p.angle) * t);
      if (z <= 0) return t;
      if (z > ground) inside = false;
      else if (!inside) { if (ground - z <= 14 - slope * 10) return t; inside = true; }
    }
    return Infinity;
  }

  playerStrike(def, id) {
    const p = this.player, r = this.robot;
    this.stats.shots++;
    const inArc = (x, y) => Math.abs(angleDiff(p.angle, Math.atan2(y - p.y, x - p.x))) <= def.arc / 2;
    if (!r.dead && dist(p, r) - r.r < def.range && Math.abs(p.z - r.z) < REACH_UP && inArc(r.x, r.y) && this.lineOfSight(p, r)) {
      const back = def.backBonus && Math.abs(angleDiff(r.angle, Math.atan2(p.y - r.y, p.x - r.x))) > 1.9;
      this.hurtRobot(def.damage * (back ? def.backBonus : 1), p.x, p.y, id, def.knock);
    }
    for (const c of this.covers) {
      if (!c.alive || c.solid || p.z > c.height || !circleHitsRect(p.x, p.y, def.range - 10, c)) continue;
      if (inArc(c.x + c.w / 2, c.y + c.h / 2)) this.hurtCover(c, def.damage);
    }
  }

  // ---------- Bewegung und Sicht ----------

  moveActor(o, vx, vy) {
    const slow = o.slow ?? 1;
    o.x += (vx * slow + o.kx) * STEP;
    o.y += (vy * slow + o.ky) * STEP;
    const damp = Math.exp(-7 * STEP);
    o.kx *= damp;
    o.ky *= damp;
    let touched = null;
    for (const c of this.covers) {
      // Was höchstens eine Stufe höher ist, betritt man. Der Rest ist Wand.
      if (!c.alive || topAt(c, clamp(o.x, c.x, c.x + c.w), clamp(o.y, c.y, c.y + c.h)) <= o.z + STEP_UP) continue;
      const x = o.x, y = o.y;
      if (!pushOutOfRect(o, o.r, c)) continue;
      touched = c;
      // Wer gerade von der Kante fällt, wird sanft weggeschoben statt versetzt.
      const d = Math.hypot(o.x - x, o.y - y);
      if (!o.grounded && d > 5) { o.x = x + ((o.x - x) / d) * 5; o.y = y + ((o.y - y) / d) * 5; }
    }
    const x = clamp(o.x, o.r, ARENA.w - o.r), y = clamp(o.y, o.r, ARENA.h - o.r);
    if (x !== o.x || y !== o.y) touched = touched ?? { solid: true, edge: true };
    o.x = x;
    o.y = y;
    return touched;
  }

  // Höhe des Bodens an einem Punkt. `z`: nur was man von dort aus betreten kann.
  groundAt(x, y, z = Infinity) {
    let top = 0;
    for (const c of this.covers) {
      if (!c.alive || x < c.x || y < c.y || x > c.x + c.w || y > c.y + c.h) continue;
      const h = topAt(c, x, y);
      if (h > top && h <= z + STEP_UP) top = h;
    }
    return top;
  }

  // Setzt eine Figur auf den Boden oder lässt sie fallen. Liefert beim Aufkommen die Geschwindigkeit.
  settle(o) {
    o.floor = this.groundAt(o.x, o.y, o.z);
    if (o.grounded && o.z - o.floor < 10) {
      o.z = Math.min(o.floor, o.z + 9); // Stufen hinauf weich nehmen
      o.vz = 0;
      return 0;
    }
    o.grounded = false;
    o.z += o.vz * STEP;
    o.vz -= PLAYER.gravity * STEP;
    if (o.z > o.floor || o.vz > 0) return 0;
    const speed = -o.vz;
    o.z = o.floor;
    o.vz = 0;
    o.grounded = true;
    return speed;
  }

  // Freie Sicht und Schusslinie zwischen zwei Figuren, mit Höhe.
  lineOfSight(a, b) {
    const az = a.z + BODY, bz = b.z + BODY;
    for (const c of this.covers) if (c.alive && segmentBlock(a.x, a.y, az, b.x, b.y, bz, c) !== Infinity) return false;
    return true;
  }

  // Kann eine Figur geradeaus dorthin laufen? Hinunterspringen ist erlaubt, Wände hinauf nicht.
  clearPath(a, b, pad = 0) {
    if (a.z < 1 && (b.z ?? 0) < 1) {
      for (const c of this.covers) if (c.alive && segmentRect(a.x, a.y, b.x, b.y, c, pad) !== Infinity) return false;
      return true;
    }
    const d = dist(a, b), n = Math.ceil(d / 25), ux = (b.x - a.x) / (d || 1), uy = (b.y - a.y) / (d || 1);
    for (const side of pad ? [-pad, 0, pad] : [0]) {
      let z = a.z;
      for (let i = 1; i <= n; i++) {
        const t = (d * i) / n, g = this.groundAt(a.x + ux * t - uy * side, a.y + uy * t + ux * side);
        if (g > z + STEP_UP) return false;
        z = g;
      }
      if (side === 0 && Math.abs(z - (b.z ?? 0)) > STEP_UP) return false;
    }
    return true;
  }

  // Länge eines Strahls bis zur ersten Deckung (für Ziellinien). slope: Steigung.
  rayLength(x, y, z, angle, slope, max) {
    const bx = x + Math.cos(angle) * max, by = y + Math.sin(angle) * max;
    let t = 1;
    for (const c of this.covers) if (c.alive) t = Math.min(t, segmentBlock(x, y, z, bx, by, z + slope * max, c));
    return t * max;
  }

  // ---------- Geschosse ----------

  makeBullet(owner, from, angle, speed, damage, r, range, source) {
    return {
      owner, x: from.x, y: from.y, px: from.x, py: from.y, vx: Math.cos(angle) * speed, vy: Math.sin(angle) * speed,
      z: from.z + ROBOT.muzzle, pz: from.z + ROBOT.muzzle, vz: 0, angle, speed, damage, r, range, source, age: 0, travelled: 0, dead: false,
    };
  }

  updateBullets() {
    const p = this.player, r = this.robot;
    for (const b of this.bullets) {
      b.x += b.vx * STEP;
      b.y += b.vy * STEP;
      b.z += b.vz * STEP;
      b.age += STEP;
      b.travelled += b.speed * STEP;
      if (b.travelled > b.range || b.z < 0 || b.x < 0 || b.y < 0 || b.x > ARENA.w || b.y > ARENA.h) {
        b.dead = true;
        this.emit('spark', { x: b.x, y: b.y, z: b.z, angle: b.angle });
        continue;
      }
      const cover = this.covers.find((c) => c.alive && b.z < c.height && b.z < topAt(c, b.x, b.y) && circleHitsRect(b.x, b.y, b.r * 0.6, c));
      if (cover) {
        b.dead = true;
        this.emit('coverHit', { x: b.x, y: b.y, z: b.z, angle: b.angle, solid: cover.solid });
        if (!cover.solid) this.hurtCover(cover, b.damage);
        continue;
      }
      if (b.owner === 'player') {
        if (!r.dead && b.z > r.z - b.r && b.z < r.z + ROBOT.height + b.r && Math.hypot(b.x - r.x, b.y - r.y) < r.r + b.r) {
          b.dead = true;
          const { knock, falloff, burn } = WEAPONS[b.source];
          const far = falloff ? clamp((b.travelled - falloff[0]) / (falloff[1] - falloff[0]), 0, 1) * (1 - falloff[2]) : 0;
          const through = this.hurtRobot(b.damage * (1 - far), b.x - b.vx, b.y - b.vy, b.source, knock, b);
          if (burn && through) { r.burn = { ...burn, tick: 0.4 }; this.emit('burn'); }
        }
      } else if (!p.dead && b.z > p.z - b.r * 0.5 && b.z < p.z + PLAYER.height && Math.hypot(b.x - p.x, b.y - p.y) < p.r + b.r * 0.7) {
        if (this.deflect(b)) continue;
        b.dead = true;
        this.hurtPlayer(b.damage, b.x - b.vx, b.y - b.vy, b.source, b.source === 'heavy' ? 220 : 60);
      }
    }
    this.bullets = this.bullets.filter((b) => !b.dead);
  }

  // Katana: Schüsse von vorn fliegen beim Blocken zurück.
  deflect(b) {
    const p = this.player, r = this.robot, guard = p.guard && p.weapons[p.slot].def.guard;
    if (!guard || Math.abs(angleDiff(p.angle, Math.atan2(-b.vy, -b.vx))) > guard.arc) return false;
    const d = Math.max(60, dist(b, r)), a = Math.atan2(r.y - b.y, r.x - b.x) + this.random.gauss() * 0.04;
    Object.assign(b, { owner: 'player', source: p.weapons[p.slot].id, damage: b.damage * guard.returns, angle: a, vx: Math.cos(a) * b.speed, vy: Math.sin(a) * b.speed, vz: ((r.z + 60 - b.z) / d) * b.speed, travelled: 0, age: 0, share: 0 });
    this.emit('deflect', { x: b.x, y: b.y, z: b.z, angle: a });
    return true;
  }

  updateClouds() {
    for (const c of this.clouds) c.t += STEP;
    this.clouds = this.clouds.filter((c) => c.t < c.life);
  }

  // Liegt Rauch auf der Sichtlinie? Ganz aus der Nähe sieht KOBOLT trotzdem etwas.
  smokeBetween(a, b) {
    const dx = b.x - a.x, dy = b.y - a.y, d2 = dx * dx + dy * dy;
    if (d2 < 95 * 95) return false;
    return this.clouds.some((c) => {
      const t = clamp(((c.x - a.x) * dx + (c.y - a.y) * dy) / d2, 0, 1);
      return c.t > 0.15 && Math.hypot(a.x + dx * t - c.x, a.y + dy * t - c.y) < c.r * 0.85;
    });
  }

  updateBurn() {
    const r = this.robot, { burn } = r;
    if (!burn || r.dead) return;
    burn.time -= STEP;
    if ((burn.tick -= STEP) <= 0) {
      burn.tick += 0.4;
      this.damageRobot(burn.dps * 0.4, 'flare');
      this.emit('hit', { x: r.x, y: r.y, z: r.z + 70, angle: 0, damage: burn.dps * 0.4, weapon: 'flare', burn: true });
    }
    if (burn.time <= 0) r.burn = null;
  }

  updateBombs() {
    for (const b of this.bombs) {
      const def = WEAPONS[b.weapon];
      b.t += STEP;
      if (!b.landed && b.t >= def.flight) {
        b.landed = true;
        this.emit('bombLand', { x: b.x1, y: b.y1 });
      }
      if (b.t >= def.flight + def.fuse) {
        b.done = true;
        if (def.smoke) {
          this.clouds.push({ x: b.x1, y: b.y1, z: b.z1, r: def.blast, t: 0, life: def.smoke });
          this.emit('smoke', { x: b.x1, y: b.y1, z: b.z1, r: def.blast });
        } else this.explode(b.x1, b.y1, def, b.weapon, b.z1);
      }
    }
    this.bombs = this.bombs.filter((b) => !b.done);
  }

  explode(x, y, def, id, z = 0) {
    this.emit('explode', { x, y, z, r: def.blast });
    this.robot.heard = { x, y, z };
    this.stats.shots++;
    for (const c of this.covers) if (c.alive && !c.solid && z - c.height < def.blast * 0.5 && circleHitsRect(x, y, def.blast, c)) this.hurtCover(c, Infinity);
    const r = this.robot, p = this.player;
    if (!r.dead && Math.hypot(r.x - x, r.y - y, r.z - z) < def.blast + r.r * 0.6) {
      if (r.shield) {
        r.shield = false;
        this.stats.shieldsBroken++;
        this.emit('shieldBreak', { x: r.x, y: r.y });
      }
      this.hurtRobot(def.damage, x, y, id, def.knock);
    }
    if (!p.dead && Math.hypot(p.x - x, p.y - y, p.z - z) < def.blast + p.r * 0.6) {
      this.hurtPlayer(def.damage * def.selfFactor, x, y, 'ownBomb', def.knock);
    }
  }

  // ---------- Schaden ----------

  hurtCover(c, damage) {
    c.hp -= damage;
    c.hurtT = 0.12;
    if (c.hp > 0) return;
    c.alive = false;
    this.coverVersion++;
    this.emit('coverBreak', { id: c.id, x: c.x + c.w / 2, y: c.y + c.h / 2, w: c.w, h: c.h });
  }

  hurtRobot(damage, fromX, fromY, weapon, knock = 0, bullet = null) {
    const r = this.robot;
    const from = Math.atan2(fromY - r.y, fromX - r.x);
    if (r.booting) this.wakeRobot();
    if (robotShieldBlocks(r, from)) {
      this.emit('block', { x: r.x + Math.cos(from) * (r.r + 14), y: r.y + Math.sin(from) * (r.r + 14), z: bullet?.z ?? r.z + 60, angle: from });
      return false;
    }
    this.damageRobot(damage, weapon);
    this.stats.hits += bullet?.share ?? 1;
    r.hitReactT = r.hitReactT > 0 ? r.hitReactT : this.diff.reaction;
    r.kx -= Math.cos(from) * knock;
    r.ky -= Math.sin(from) * knock;
    this.emit('hit', { x: bullet?.x ?? r.x + Math.cos(from) * r.r, y: bullet?.y ?? r.y + Math.sin(from) * r.r, z: bullet?.z ?? r.z + 60, angle: from, damage, weapon });
    return true;
  }

  damageRobot(damage, weapon) {
    const r = this.robot, dealt = Math.min(damage, r.hp);
    r.hp -= damage;
    r.hurtT = 0.12;
    this.stats.damage += dealt;
    this.stats.byWeapon[weapon] = (this.stats.byWeapon[weapon] ?? 0) + dealt;
    if (r.hp <= 0) r.dead = true;
  }

  hurtPlayer(baseDamage, fromX, fromY, source, knock = 0) {
    const p = this.player;
    if (p.dead) return;
    const damage = source === 'ownBomb' ? baseDamage : baseDamage * this.diff.damage;
    const from = Math.atan2(fromY - p.y, fromX - p.x);
    p.hp -= damage;
    p.hurtT = 0.2;
    p.kx -= Math.cos(from) * knock;
    p.ky -= Math.sin(from) * knock;
    this.emit('playerHit', { x: p.x, y: p.y, angle: from, damage, source });
    if (p.hp <= 0) {
      p.dead = true;
      p.killedBy = source;
      p.swing = p.throwAim = p.heal = p.beam = null;
      p.draw = 0;
      p.guard = false;
      this.emit('playerDown', { x: p.x, y: p.y });
    }
  }

  checkElimination() {
    const p = this.player, r = this.robot;
    if (r.dead) {
      this.score.player++;
      this.stats.eliminations++;
      this.endFight('player', p.dead);
    } else if (p.dead) {
      this.photoT = (this.photoT ?? 0) + STEP;
      // Ein knapper Moment Aufschub: Fliegende Schüsse können noch den Gleichstand retten.
      if (this.photoT >= ROUND.photoFinish) {
        this.score.robot++;
        this.stats.deaths.push({ form: this.formNumber, cause: p.killedBy });
        this.endFight('robot', false);
      }
    }
  }

  endFight(winner, both) {
    if (winner === 'robot') this.stats.closest = Math.min(this.stats.closest, this.robot.hp / this.robot.maxHp);
    this.stats.longest = Math.max(this.stats.longest, this.fightT);
    this.phase = 'ko';
    this.phaseT = 0;
    this.bullets = [];
    this.bombs = [];
    this.clouds = [];
    this.emit('ko', { winner, both, x: this.robot.x, y: this.robot.y, score: { ...this.score } });
  }
}
