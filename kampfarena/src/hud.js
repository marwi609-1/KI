// Anzeige im Kampf: Energie, Punkte, Fadenkreuz, Trefferzahlen, Richtungspfeile. Fasst das DOM nur bei Änderungen an.
import { PLAYER, ROUND, SLOTS } from './balance.js';
import { TAU, angleDiff, clamp } from './geometry.js';

const $ = (id) => document.getElementById(id);
const set = (o, key, value, apply) => { if (o[key] !== value) { o[key] = value; apply(value); } };

export class Hud {
  constructor(view) {
    this.view = view;
    this.numbers = Array.from({ length: 6 }, () => { const e = document.createElement('b'); $('numbers').append(e); return { e, t: 9 }; });
    this.hits = Array.from({ length: 3 }, () => { const e = document.createElement('i'); $('hurtdirs').append(e); return { e, t: 9, from: 0 }; });
    this.shown = {};
    this.buttons = {};
    this.bigT = this.introT = this.markT = 0;
  }

  start(round, onSlot) {
    this.shown = {};
    this.buttons = {};
    $('weapons').replaceChildren(...SLOTS.map((slot, i) => {
      const w = round.player.weapons[slot], b = document.createElement('button');
      b.setAttribute('aria-label', w.def.name);
      b.innerHTML = `<img alt="" draggable="false"><span class="key">${i + 1}</span><span class="ammo"><i></i></span><span class="cool"></span>`;
      b.firstChild.src = this.view.icons[w.id];
      b.addEventListener('pointerdown', (e) => { e.preventDefault(); onSlot(slot); });
      this.buttons[slot] = { b, bar: b.querySelector('.ammo i'), ammo: b.querySelector('.ammo'), cool: b.querySelector('.cool'), shown: {} };
      return b;
    }));
    for (const n of [...this.numbers, ...this.hits]) { n.t = 9; n.e.style.opacity = 0; }
    this.big('', '', 0);
    this.pips(round);
  }

  pips(round) {
    for (const [id, n] of [['pipsYou', round.score.player], ['pipsBot', round.score.robot]]) {
      $(id).innerHTML = Array.from({ length: ROUND.pointsToWin }, (_, i) => `<i class="${i < n ? 'on' : ''}"></i>`).join('');
    }
    $('scoreYou').textContent = round.score.player;
    $('scoreBot').textContent = round.score.robot;
  }

  big(text, sub = '', seconds = 0.8, tone = '') {
    const el = $('big');
    el.innerHTML = '';
    el.className = `${tone} ${text.length > 4 ? 'wide' : ''}`;
    el.append(text);
    if (sub) { const s = document.createElement('small'); s.textContent = sub; el.append(s); }
    void el.offsetWidth;
    if (text) el.classList.add('pop');
    this.bigT = seconds;
  }

  intro(form, seconds, hint = form.hint) {
    $('botName').textContent = `KOBOLT ${form.version}`;
    const el = $('intro');
    el.querySelector('strong').textContent = `KOBOLT ${form.version}`;
    el.querySelector('em').textContent = form.title;
    el.querySelector('p').textContent = hint;
    el.classList.add('on');
    this.introT = seconds;
  }
  hideIntro() { this.introT = 0; $('intro').classList.remove('on'); }

  // Kurzes Wort unter dem Fadenkreuz
  note(text) { $('blocked').textContent = text; this.blockT = 0.7; }

  handle(e, round) {
    if (e.type === 'hit') {
      if (!e.burn) this.markT = 0.14;
      $('cross').classList.toggle('heavy', e.damage > 20);
      // Dauerfeuer zählt in einer Zahl hoch.
      const last = this.numbers.find((n) => n.t < 0.3 && n.last);
      const n = last ?? this.numbers.reduce((a, b) => (a.t > b.t ? a : b));
      if (!last) { n.value = 0; for (const q of this.numbers) q.last = q === n; }
      n.value += e.damage;
      Object.assign(n, { t: 0, x: round.robot.x, y: round.robot.y, z: round.robot.z, side: last ? n.side : (Math.random() - 0.5) * 60 });
      n.e.textContent = Math.round(n.value);
    } else if (e.type === 'block') this.note('Schild');
    else if (e.type === 'deflect') this.note('Geblockt');
    else if (e.type === 'burn') this.note('Brennt!');
    else if (e.type === 'playerHit') {
      const n = this.hits.reduce((a, b) => (a.t > b.t ? a : b));
      n.t = 0;
      n.from = e.angle;
    }
  }

  update(round, look, dt, coach) {
    const p = round.player, r = round.robot, s = this.shown, view = this.view;
    const hp = Math.max(0, Math.ceil(p.hp));
    set(s, 'hp', hp, (v) => { $('hp').textContent = v; $('lifeYou').style.transform = `scaleX(${v / PLAYER.hp})`; $('health').classList.toggle('low', v < 30); });
    set(s, 'bot', Math.max(0, Math.ceil(r.hp)) / r.maxHp, (v) => { $('lifeBot').style.transform = `scaleX(${v})`; });
    const active = p.weapons[p.slot], mag = active.def.mag;
    // Ring ums Fadenkreuz: Spannen, Heilen oder Rest im Froststrahl
    const ring = p.draw > 0 ? p.draw : p.heal ? 1 - p.heal.t / active.def.use : active.def.kind === 'beam' && active.cooldown === 0 ? active.fuel : 0;
    set(s, 'ring', Math.round(ring * 50) / 50, (v) => { $('charge').style.opacity = v ? 1 : 0; $('charge').style.setProperty('--p', v); $('charge').classList.toggle('full', p.draw >= 1); });
    set(s, 'ammo', mag ? `${active.reloadT > 0 ? '…' : active.ammo}|${mag}` : '', (v) => { const [a, b] = v.split('|'); $('ammo').innerHTML = v ? `${a}<small> / ${b}</small>` : ''; });
    set(s, 'weapon', active.def.name, (v) => { $('weaponName').textContent = v; });
    set(s, 'canScope', !!active.def.scope, (v) => { $('scope').hidden = !v; });
    set(s, 'scoped', p.scoped, (v) => { $('hud').classList.toggle('scoped', v); $('scope').setAttribute('aria-pressed', v); });
    set(s, 'kind', active.def.kind, (v) => { $('cross').dataset.kind = v; });

    for (const slot of SLOTS) {
      const { b, bar, ammo, cool, shown } = this.buttons[slot], w = p.weapons[slot];
      set(shown, 'on', p.slot === slot, (v) => b.classList.toggle('on', v));
      set(shown, 'glow', coach?.glow === slot, (v) => b.classList.toggle('glow', v));
      set(shown, 'mag', !!w.def.mag, (v) => { ammo.hidden = !v; });
      if (w.def.mag) set(shown, 'f', Math.round((w.reloadT > 0 ? 1 - w.reloadT / w.def.reload : w.ammo / w.def.mag) * 40) / 40, (v) => { bar.style.transform = `scaleX(${v})`; });
      set(shown, 'wait', w.def.recharge && w.cooldown > 0 ? Math.ceil(w.cooldown) : '', (v) => { cool.textContent = v; b.classList.toggle('wait', v !== ''); });
    }

    // Fadenkreuz: rot, wenn ein Schuss jetzt treffen würde, Kreuzchen bei Treffern
    this.markT = Math.max(0, this.markT - dt);
    this.blockT = Math.max(0, (this.blockT ?? 0) - dt);
    set(s, 'reveal', !!view.revealing, (v) => $('hud').classList.toggle('reveal', v));
    set(s, 'mark', this.markT > 0, (v) => $('cross').classList.toggle('hit', v));
    set(s, 'locked', !!look.onTarget, (v) => $('cross').classList.toggle('lock', v));
    set(s, 'blocked', this.blockT > 0, (v) => { $('blocked').style.opacity = v ? 1 : 0; });
    set(s, 'alive', !p.dead && round.phase !== 'ko' && !view.revealing, (v) => { $('cross').style.opacity = v ? 1 : 0; });

    for (const n of this.numbers) {
      if (n.t > 0.8) continue;
      n.t += dt;
      const q = view.project(n.x, n.y, n.z + 118);
      n.e.style.opacity = q.front ? clamp((0.8 - n.t) / 0.25, 0, 1) : 0;
      n.e.style.transform = `translate(${q.x + n.side}px, ${q.y - n.t * 46}px) translate(-50%, -50%) scale(${n.t < 0.08 ? 1.35 : 1})`;
    }
    for (const n of this.hits) {
      if (n.t > 1) continue;
      n.t += dt;
      n.e.style.opacity = clamp(1.2 - n.t * 1.2, 0, 1);
      n.e.style.transform = `rotate(${angleDiff(look.yaw, n.from)}rad)`;
    }
    this.arrow(round, look);
    $('veins').style.opacity = clamp(Math.max(view.hurt * 0.8, p.hp < 30 && !p.dead ? 0.45 + 0.15 * Math.sin(view.time * 6) : 0), 0, 1).toFixed(2);
    if (this.bigT > 0 && (this.bigT -= dt) <= 0) $('big').textContent = '';
    if (this.introT > 0 && (this.introT -= dt) <= 0) this.hideIntro();
  }

  // Pfeil zum Roboter, wenn er nicht im Bild ist. Rot, sobald er zu einem starken Angriff ausholt.
  arrow(round, look) {
    const r = round.robot, p = round.player, { view } = this, el = $('arrow');
    const off = angleDiff(look.yaw, Math.atan2(r.y - p.y, r.x - p.x));
    const show = !r.dead && !p.dead && Math.abs(off) > view.sideView && round.phase === 'fight';
    set(this.shown, 'arrow', show, (v) => { el.style.opacity = v ? 1 : 0; });
    if (!show) return;
    el.style.transform = `rotate(${off % TAU}rad)`;
    set(this.shown, 'alarm', !!r.action && r.action.type !== 'burst', (v) => el.classList.toggle('alarm', v));
  }
}
