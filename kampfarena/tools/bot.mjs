// Künstlicher Testspieler. Reagiert verzögert und zielt ungenau wie ein Mensch, damit
// Balance-Läufe etwas über echte Spieler aussagen. Er spielt über dieselben Eingaben.
import { ARENA, ROBOT, TOP } from '../src/balance.js';
import { angleDiff, dist, makeRandom, turnToward } from '../src/geometry.js';
import { pathDirection, robotShieldUp } from '../src/robot.js';
import { STEP } from '../src/sim.js';

// delay: Reaktionszeit, aim: Zielfehler (Rad), evade: Anteil der Angriffe, auf die er ausweicht,
// turn: wie schnell er sich in der Ego-Sicht umdrehen kann (Rad/s),
// pause: Anteil der Zeit, in der er stehen bleibt (Neulinge zielen oft im Stand),
// tactic: Anteil der Zeit, in der er die passende Waffe wählt (sonst nimmt er das Gewehr).
export const SKILLS = {
  neuling: { turn: 2.2, delay: 0.45, aim: 0.2, evade: 0.25, tactic: 0.35, lead: 0.2, pause: 0.35 },
  mittel: { turn: 3.8, delay: 0.32, aim: 0.11, evade: 0.65, tactic: 0.75, lead: 0.6, pause: 0.12 },
  geuebt: { turn: 6.5, delay: 0.22, aim: 0.06, evade: 0.9, tactic: 1, lead: 0.9, pause: 0 },
};

// Wunschabstand je Waffe, sonst je Bedienart.
const PREFERRED = {
  gun: [240, 430], draw: [260, 460], melee: [0, 40], throw: [200, 380], heal: [500, 900], beam: [170, 330],
  shotgun: [70, 165], smg: [130, 260], sniper: [360, 640], flare: [200, 400],
};

export class Bot {
  // only: Waffenplatz, auf den er sich beschränkt ('primary' ...), sonst wechselt er passend.
  // ban: Waffenplatz, den er nie benutzt. camp: Er bleibt die ganze Zeit oben auf dem mittleren Container.
  // scope: Zielfernrohr ab dieser Entfernung (Infinity = nie), damit zielt er ruhiger.
  constructor(skill, seed, { only = null, ban = null, camp = false, scope = Infinity } = {}) {
    Object.assign(this, { skill, only, ban, camp, scope, random: makeRandom(seed) });
    this.memory = [];
    this.strafe = 1;
    this.strafeT = 0;
    this.thinkT = 0;
    this.slot = only ?? 'primary';
    this.aimError = 0;
    this.throwT = 0;
    this.path = { flow: null, flowKey: '', r: 24 };
  }

  chooseSlot(round, d) {
    if (this.only) return this.only;
    const r = round.robot, p = round.player;
    const ok = (slot) => slot !== this.ban;
    const { gadget } = p.weapons, sees = round.lineOfSight(p, r), g = gadget.def;
    const gadgetReady = ok('gadget') && gadget.cooldown === 0;
    if (this.random() > this.skill.tactic) return ok('primary') ? 'primary' : 'secondary';
    if (gadgetReady) {
      if (g.kind === 'throw' && !g.smoke && sees && d > 170 && d < 470 && (r.shield || r.stunT > 0.8 || !r.form.dodge)) return 'gadget';
      if (g.smoke && sees && d > 150 && d < 470 && (robotShieldUp(r) || p.hp < 50)) return 'gadget';
      if (g.kind === 'heal' && p.hp < 56 && (!sees || d > 330 || r.stunT > 1)) return 'gadget';
      if (g.kind === 'beam' && gadget.fuel > 0.5 && sees && d < 400 && r.frost < 0.3) return 'gadget';
      if (g.kind === 'beam' && p.slot === 'gadget' && sees && r.frost < 0.95 && gadget.fuel > 0) return 'gadget';
    }
    const behind = !robotShieldUp(r) || Math.abs(angleDiff(r.angle, Math.atan2(p.y - r.y, p.x - r.x))) > ROBOT.shieldArc;
    if (ok('melee') && (r.stunT > 0.3 ? d < 330 : r.shield ? true : d < 130 && !r.action)) return 'melee';
    if (!behind && ok('melee')) return 'melee';
    // Nahwaffen nur aus der Nähe, sonst gegen flinke Fassungen die Sekundärwaffe.
    const close = (slot) => p.weapons[slot].def.range < 700;
    let gun = r.form.dodge || r.form.melee ? 'secondary' : 'primary';
    if (close('primary')) gun = d < 240 ? 'primary' : 'secondary';
    if (close('secondary') && gun === 'secondary' && d > 380 && !close('primary')) gun = 'primary';
    const other = gun === 'primary' ? 'secondary' : 'primary';
    const pick = ok(gun) ? gun : other;
    return p.weapons[pick].ammo === 0 && ok(other) ? other : pick;
  }

  input(round) {
    const p = round.player, live = round.robot;
    this.memory.push({ x: live.x, y: live.y, z: live.z, vx: live.vx, vy: live.vy, action: live.action && { ...live.action }, stunT: live.stunT, angle: live.angle });
    const back = Math.round(this.skill.delay / STEP);
    if (this.memory.length > 60) this.memory.shift();
    const r = this.memory[Math.max(0, this.memory.length - 1 - back)];
    const out = { mx: 0, my: 0, ax: 0, ay: 0, aiming: false, slot: null };
    if (round.phase !== 'fight') { this.view = 0; return out; }

    const d = dist(p, r);
    const sees = round.lineOfSight(p, live);
    if ((this.thinkT -= STEP) <= 0) {
      this.thinkT = 0.3 + this.random() * 0.3;
      if (this.throwT <= 0) this.slot = this.chooseSlot(round, d);
      this.aimError = this.random.gauss() * this.skill.aim;
      this.paused = this.random() < this.skill.pause;
      this.willEvade = this.random() < this.skill.evade;
    }
    if ((this.strafeT -= STEP) <= 0) {
      this.strafeT = 0.6 + this.random() * 1.1;
      this.strafe = this.random() < 0.5 ? -1 : 1;
    }
    if (p.slot !== this.slot) out.slot = this.slot;
    const def = p.weapons[this.slot].def;

    // Bewegung
    const ux = (r.x - p.x) / (d || 1), uy = (r.y - p.y) / (d || 1);
    let [near, far] = PREFERRED[p.weapons[this.slot].id] ?? PREFERRED[def.kind];
    if (live.form.melee && (def.kind === 'gun' || def.kind === 'draw')) { near = Math.max(near + 40, def.range < 700 ? 0 : 330); far = Math.max(far + 90, near + 110); }
    let toward = d > far ? 1 : d < near ? -1 : 0;
    let side = 0.9 * this.strafe;
    if (def.kind === 'melee') side = 0.25 * this.strafe;
    if (robotShieldUp(live) && !['throw', 'heal'].includes(def.kind) && d < (round.hidden ? 420 : 260)) {
      // hinter das Schild laufen
      const off = angleDiff(r.angle, Math.atan2(p.y - r.y, p.x - r.x));
      if (Math.abs(off) < 1.6) {
        side = off >= 0 ? -1 : 1;
        toward = d > 95 ? 0.5 : -0.1;
      }
    }
    let mx = ux * toward - uy * side, my = uy * toward + ux * side;
    const danger = r.action;
    if (danger && this.willEvade) {
      const off = angleDiff(r.angle, Math.atan2(p.y - r.y, p.x - r.x));
      const dir = off >= 0 ? 1 : -1;
      if (danger.type === 'charge' || danger.type === 'heavy') {
        mx = -Math.sin(r.angle) * dir;
        my = Math.cos(r.angle) * dir;
      } else if (danger.type === 'swing' && danger.phase === 'windup') {
        mx = -ux;
        my = -uy;
      }
    } else if (!sees) {
      const path = pathDirection(round, Object.assign(this.path, { x: p.x, y: p.y, z: p.z }), r);
      if (path) { mx = path.x; my = path.y; }
    }
    if (this.camp) {
      const home = { x: 750, y: 500, z: TOP }, up = p.z > TOP - 5 && p.x > 660 && p.x < 840;
      const way = up ? null : pathDirection(round, Object.assign(this.path, { x: p.x, y: p.y, z: p.z }), home) ?? { x: home.x - p.x, y: home.y - p.y };
      if (way) { mx = way.x; my = way.y; } else { mx = p.x < 690 ? 1 : p.x > 810 ? -1 : this.strafe; my = (500 - p.y) / 60; }
    }
    // von der Bande weg
    const m = 90;
    if (p.x < m && mx < 0) { mx = 0.2; my = my >= 0 ? 1 : -1; }
    if (p.x > ARENA.w - m && mx > 0) { mx = -0.2; my = my >= 0 ? 1 : -1; }
    if (p.y < m && my < 0) { my = 0.2; mx = mx >= 0 ? 1 : -1; }
    if (p.y > ARENA.h - m && my > 0) { my = -0.2; mx = mx >= 0 ? 1 : -1; }
    const len = Math.hypot(mx, my) || 1;
    if (!this.paused) {
      out.mx = mx / len;
      out.my = my / len;
    }

    // Angriff
    out.scope = d > this.scope && sees && !danger;
    const t = def.speed ? (d / def.speed + this.skill.delay) * this.skill.lead : this.skill.delay * this.skill.lead;
    const tx = r.x + r.vx * t, ty = r.y + r.vy * t;
    const a = Math.atan2(ty - p.y, tx - p.x) + this.aimError * (p.scoped ? 0.6 : 1);
    // In der Ego-Sicht muss er sich erst zum Gegner drehen, bevor er angreift.
    this.view = turnToward(this.view ?? 0, a, this.skill.turn * STEP);
    this.facing = Math.abs(angleDiff(this.view, a));
    const point = (mag) => {
      if (this.facing > (['gun', 'draw', 'beam'].includes(def.kind) ? 0.22 : 0.7)) return;
      out.ax = Math.cos(this.view) * mag; out.ay = Math.sin(this.view) * mag; out.aiming = true;
    };
    const held = p.weapons[p.slot];
    if (p.slot !== this.slot) this.throwT = 0;
    else if (def.kind === 'gun') { if (sees) point(1); } else if (def.kind === 'draw') {
      if (sees && p.draw < 1) point(1);
      else if (!sees && p.draw > 0) out.cancel = true;
    } else if (def.kind === 'melee' && def.guard) {
      // Tippen schlägt, halten blockt.
      if (d < 175 && !['burst', 'heavy'].includes(danger?.type)) { if (held.cooldown === 0 && p.holdT < 0.1) point(1); } else if (sees && danger && this.willEvade) point(1);
    } else if (def.kind === 'melee') { if (d < 190) point(1); } else if (def.kind === 'heal') out.aiming = p.hp < 75 && ((out.ax = 1), true);
    else if (def.kind === 'beam') { if (sees) point(1); }
    else if (def.kind === 'throw' && p.weapons.gadget.cooldown === 0) {
      // zielen, dann loslassen
      if (sees && d > 150 && d < 520) this.throwT += STEP;
      const f = Math.min(1, Math.max(0, (d - def.minRange) / (def.range - def.minRange)));
      if (this.throwT > 0 && this.throwT < 0.45) point(0.35 + 0.65 * f);
      else this.throwT = 0;
    } else this.throwT = 0;
    return out;
  }
}

