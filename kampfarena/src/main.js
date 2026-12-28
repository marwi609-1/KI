// Bildschirme, Spielschleife und Einstieg. Die Regeln stehen in sim.js, die Werte in balance.js.
import { DIFFICULTY, DIFFICULTY_ORDER, FORMS, PLAYER, ROBOT, SLOTS, SLOT_NAMES, TASKS, WEAPONS } from './balance.js';
import { angleDiff, clamp, dist } from './geometry.js';
import { Round, STEP } from './sim.js';
import { sameLevel } from './robot.js';
import { View } from './view3d.js';
import { Hud } from './hud.js';
import { Input, LOOK_SPEEDS } from './input.js';
import { setupApp } from './app.js';
import { KEY, buy, count, equip, readSave } from './progress.js';
import { COACH, FORM_TIPS, NO_BOMB_TIPS, ROBOT_LINES, SHOP_LINES, TIPS, pick } from './texts.js';
import { configureAudio, play, playEvent, startMusic, stopMusic, suspendAudio, unlockAudio } from './audio.js';

const $ = (id) => document.getElementById(id);
await Promise.all([document.fonts.load('800 20px Barlow'), document.fonts.load('600 20px Barlow')]).catch(() => {});

// ---------- Gemerktes (nur auf diesem Gerät) ----------
const read = () => { try { return localStorage.getItem(KEY); } catch { return null; } }; // ohne Speicher geht es auch
const saved = readSave(read());
if (!LOOK_SPEEDS[saved.look]) saved.look = 'mittel';
const save = () => { try { localStorage.setItem(KEY, JSON.stringify(saved)); } catch { /* egal */ } };

// Zum Ausprobieren: #kampf3 startet gleich bei KOBOLT 3.0 (zählt dann nicht für Aufgaben), #fps zeigt die Bildrate.
const flags = location.search + location.hash;
const testForm = Number(/kampf=?([1-5])/.exec(flags)?.[1] ?? 1);
const showFps = flags.includes('fps');
let speed = 1; // nur für automatische Tests

const view = new View($('stage'));
const hud = new Hud(view);
const input = new Input($('stage'), { move: $('move'), fire: $('fire') });
let round = null, screen = 'menu', paused = false, last = 0, acc = 0, slowmo = 0, coach = null, stepped = 0;
let stage = { kind: 'menu', form: FORMS[0] };

// ---------- Schleife ----------
function frame(now) {
  requestAnimationFrame(frame);
  const ms = now - last;
  last = now;
  if (document.hidden) return;
  const dt = Math.min(0.1, ms / 1000);
  if (screen === 'shop') { view.renderWeapon(chosen, dt); return; }
  if (screen !== 'game') { view.watchSpeed(ms); view.renderStage(stage.kind, stage.form, dt); return; }
  if (paused) return;
  view.watchSpeed(ms);
  slowmo = Math.max(0, slowmo - dt);
  const scaled = dt * speed * (slowmo > 0 ? 0.35 : 1);
  acc += scaled;
  aimHelp(dt);
  const pad = input.read();
  while (acc >= STEP) {
    acc -= STEP;
    round.step(pad);
    pad.slot = null;
    pad.jump = pad.cancel = false;
    for (const e of round.takeEvents()) onEvent(e);
    if (screen !== 'game') return;
  }
  // Tasten, die zwischen zwei Rechenschritten kamen, nicht verlieren.
  if (pad.slot) input.slot ??= pad.slot;
  if (pad.jump) input.jump = true;
  if (coach) runCoach(dt, pad); else runHint(dt);
  const look = { yaw: pad.yaw ?? round.player.angle, pitch: pad.pitch ?? -0.03, onTarget };
  view.render(round, acc / STEP, scaled, look);
  hud.update(round, look, dt, coach);
  footsteps(scaled);
  if (showFps) countFps(now);
}

// Zielhilfe für Daumen: Der Blick wird über KOBOLT etwas langsamer und zieht beim Feuern sanft nach.
let onTarget = false;
function aimHelp(dt) {
  const p = round.player, r = round.robot, def = p.weapons[p.slot].def;
  // Je stärker der Zoom, desto langsamer dreht der Blick. So wandert das Bild gleich schnell.
  input.friction = view.zoomLevel;
  onTarget = false;
  if (round.phase !== 'fight' || r.dead || p.dead || !round.lineOfSight(p, r)) return;
  const d = dist(p, r), off = angleDiff(input.yaw, Math.atan2(r.y - p.y, r.x - p.x)), half = Math.atan(r.r / d), assist = round.aimAssist, eye = PLAYER.eye + p.z;
  const lo = Math.atan2(r.z + 10 - eye, d), hi = Math.atan2(r.z + ROBOT.height - eye, d);
  const near = Math.abs(off) < half + assist && input.pitch > lo - assist && input.pitch < hi + assist;
  onTarget = near && (def.kind === 'melee' ? d - r.r < def.range && sameLevel(p, r) : ['gun', 'draw', 'beam'].includes(def.kind) && d < def.range);
  if (input.mode !== 'touch' || def.kind === 'throw' || def.kind === 'heal') return;
  if (near) input.friction *= 0.6;
  if (input.firing && Math.abs(off) < half + 0.16) {
    const pull = PLAYER.aimPull * view.zoomLevel * dt, mid = (lo + hi) / 2;
    input.yaw += clamp(off, -pull, pull);
    input.pitch += clamp(mid - input.pitch, -pull * 0.6, pull * 0.6);
  }
}

// Zielfernrohr: Knopf schaltet um. Waffenwechsel, K. o. und neuer Kampf schalten es aus.
function toggleScope() {
  if (screen !== 'game' || paused || round.phase !== 'fight' || round.player.dead || !round.player.weapons[round.player.slot].def.scope) return;
  input.scope = !input.scope;
  play('scope');
}
input.onScope = toggleScope;

function footsteps(dt) {
  const p = round.player;
  if (!p.moving || !p.grounded || p.dead || round.phase !== 'fight') return;
  stepped += Math.hypot(p.vx, p.vy) * dt;
  if (stepped > 88) { stepped = 0; play('step'); }
}

let fpsFrames = 0, fpsSince = 0;
function countFps(now) {
  fpsFrames++;
  if (now - fpsSince < 500) return;
  $('fps').hidden = false;
  $('fps').textContent = `${Math.round((fpsFrames * 1000) / (now - fpsSince))} Bilder/s, Schärfe ${view.dpr}x`;
  fpsFrames = 0;
  fpsSince = now;
}

function onEvent(e) {
  view.handle(e, round);
  hud.handle(e, round);
  playEvent(e);
  switch (e.type) {
    case 'intro':
      input.face(0);
      input.scope = false;
      hud.pips(round);
      hud.intro(round.form, round.boot ? 4 : 5.2, saved.loadout.gadget === 'bomb' ? round.form.hint : round.form.hintNoBomb);
      startMusic(round.formNumber);
      break;
    case 'count': hud.big(String(e.n)); break;
    case 'go': hud.big('Los!', '', 0.6); showHow(round.player.slot); break;
    case 'switch': input.scope = false; showHow(e.slot); break;
    case 'hit': if (e.damage <= 20) play('marker'); break;
    case 'ko':
      input.scope = false;
      slowmo = e.winner === 'player' ? 0.55 : 0.3;
      if (e.winner === 'player') progress('eliminations');
      if (e.both) hud.big('Beide raus!', 'Der Punkt geht an dich', 1.8, 'good');
      else if (e.winner === 'player') hud.big('Eliminiert', `KOBOLT ${round.robot.form.version} ist Schrott`, 1.8, 'good');
      else hud.big('Erwischt', 'Gleich geht es weiter', 1.8, 'bad');
      hud.pips(round);
      break;
    case 'over': finish(e.won); break;
    default:
  }
}

// ---------- Neue Waffe: beim ersten Mal kurz sagen, wie sie funktioniert ----------
let hint = null;
function showHow(slot) {
  const id = round.loadout[slot], { how } = WEAPONS[id];
  if (coach || !how || saved.seen.includes(id) || round.phase !== 'fight') return;
  hint = { id, text: how, t: 4.5 };
}
function runHint(dt) {
  if (!hint) return;
  hint.t -= dt;
  const over = hint.t <= 0 || round.phase !== 'fight';
  if (hint.t <= 0 && !saved.seen.includes(hint.id)) { saved.seen.push(hint.id); save(); }
  say(over ? null : hint.text);
  if (over) hint = null;
}

// ---------- Aufgaben ----------
let earned = {}; // neu verdiente Schlüssel dieser Runde je Aufgabe
function progress(id) {
  if (testForm > 1) return;
  const keys = count(saved, id);
  if (keys) { earned[id] = (earned[id] ?? 0) + keys; if (screen === 'game') play('key'); }
  save();
}
const KEY_ICON = '<svg class="keyicon" viewBox="0 0 24 24" aria-hidden="true"><path d="M8 6a6 6 0 1 0 5.7 8H16v3h3v-3h3v-3h-8.3A6 6 0 0 0 8 6zm0 4a2 2 0 1 1 0 4 2 2 0 0 1 0-4z"/></svg>';
function showTasks(el, news = {}) {
  el.innerHTML = TASKS.map((t) => `<div class="task ${news[t.id] ? 'got' : ''}" data-task="${t.id}"><div class="top"><span>${t.text}</span><b>${news[t.id] ? `+${news[t.id]}` : t.keys} ${KEY_ICON}</b></div>
    <div class="top"><b>${news[t.id] ? 'Geschafft! ' : ''}${saved.tasks[t.id]}/${t.goal}</b></div><div class="bar"><i style="transform:scaleX(${saved.tasks[t.id] / t.goal})"></i></div></div>`).join('');
}
function showKeys() { for (const el of document.querySelectorAll('[data-keys]')) el.innerHTML = `${KEY_ICON} ${saved.keys}`; }

// ---------- Einstieg: erklärt beim Spielen, KOBOLT wartet solange ----------
function runCoach(dt, pad) {
  const p = round.player, c = coach;
  if (round.phase !== 'fight') { say(null); return; }
  c.t += dt;
  const next = (step) => { c.step = step; c.t = 0; play('reloaded'); };
  switch (c.step) {
    case 'move':
      c.walked += Math.hypot(p.vx, p.vy) * dt;
      if (c.walked > 190) next('look');
      break;
    case 'look':
      c.turned += Math.abs(input.yaw - (c.yaw ?? input.yaw));
      if (c.turned > 0.7) next('shoot');
      break;
    case 'shoot':
      if (pad.aiming) c.aimed += dt;
      if (c.aimed > 0.9 && round.stats.shots > 3) { round.wakeRobot(); next('fight'); }
      break;
    case 'fight': if (c.t > 5) next('switch'); break;
    case 'switch': if (p.slot !== 'primary' || c.t > 9) next('pauseA'); break;
    case 'pauseA': if (c.t > 4) next('bomb'); break;
    case 'bomb': if (p.weapons.gadget.cooldown > 0 || c.t > 14) c.step = 'done'; break;
    default:
  }
  c.yaw = input.yaw;
  c.glow = c.step === 'switch' ? 'secondary' : c.step === 'bomb' && p.slot !== 'gadget' ? 'gadget' : null;
  $('move').classList.toggle('glow', c.step === 'move');
  $('fire').classList.toggle('glow', c.step === 'shoot' || (c.step === 'bomb' && p.slot === 'gadget'));
  say(hud.bigT > 0 ? null : COACH[c.step]?.[input.mode] ?? null);
  if (c.step === 'done') endCoach();
}
function endCoach() { coach = null; say(null); for (const id of ['move', 'fire']) $(id).classList.remove('glow'); }
let said = null;
function say(text) { if (said !== text) { said = text; $('coach').textContent = text ?? ''; if (text) hud.hideIntro(); } }

// ---------- Runde ----------
function show(name) {
  screen = name;
  $('menu').hidden = name !== 'menu';
  $('result').hidden = name !== 'result';
  $('shop').hidden = name !== 'shop';
  $('hud').hidden = name !== 'game';
}

function startRound() {
  unlockAudio();
  const boot = !saved.tutorialDone && testForm === 1;
  round = new Round({ difficulty: saved.difficulty, seed: (Math.random() * 2 ** 31) | 0, boot, startForm: testForm, loadout: saved.loadout });
  earned = {};
  hint = null;
  show('game');
  setPaused(false);
  input.release();
  input.slot = null;
  input.scope = false;
  endCoach();
  if (boot) coach = { step: 'move', t: 0, walked: 0, turned: 0, aimed: 0, glow: null };
  view.reset();
  view.warmUp();
  hud.start(round, (slot) => { input.slot = slot; });
  acc = 0;
}

function setPaused(v) {
  if (v && (screen !== 'game' || paused)) return;
  paused = v;
  $('paused').hidden = !v;
  if (v) { input.release(); stopMusic(); document.exitPointerLock?.(); } else if (screen === 'game' && round) startMusic(round.formNumber);
}

function finish(won) {
  const st = round.stats;
  saved.tutorialDone = true;
  saved.losses = won ? 0 : saved.losses + 1;
  progress('rounds');
  if (won) progress('wins');
  save();
  stopMusic();
  play(won ? 'win' : 'lose');
  if (Object.keys(earned).length) setTimeout(() => play('key'), 1300);
  endCoach();
  showTasks($('resultTasks'), earned);
  showKeys();
  document.exitPointerLock?.();
  show('result');
  $('result').classList.toggle('won', won);
  $('resultTitle').textContent = won ? 'Gewonnen' : 'Knapp daneben';
  if (!won && round.score.player < 2) $('resultTitle').textContent = 'Diese Runde nicht';
  $('resultScore').innerHTML = `Du <b>${round.score.player} : ${round.score.robot}</b> KOBOLT`;
  $('doneTitle').textContent = won ? 'Deine Runde' : 'Das hast du trotzdem geschafft';

  const done = [];
  const add = (n, text) => done.push(`<li><b>${n}</b>${text}</li>`);
  if (st.eliminations) add(st.eliminations, 'Mal KOBOLT zerlegt');
  if (!won && st.bestForm > 1) add(`Bis ${FORMS[st.bestForm - 1].version}`, 'gekommen');
  if (!won && st.closest < 0.6) add(`Nur ${Math.max(1, Math.round(st.closest * 100))}%`, 'haben KOBOLT einmal gerettet');
  if (!won) add(`${Math.round(st.longest)} s`, 'am Stück durchgehalten');
  if (st.damage >= 1) add(Math.round(st.damage), 'Schaden gemacht');
  if (st.shots > 5) add(`${Math.round((100 * Math.min(st.hits, st.shots)) / st.shots)}%`, 'Treffer');
  if (st.shieldsBroken) add(st.shieldsBroken, st.shieldsBroken === 1 ? 'Schild geknackt' : 'Schilde geknackt');
  if (st.crashes) add(st.crashes, 'Mal in die Wand rennen lassen');
  $('done').innerHTML = done.join('');

  // Der Tipp passt zu dem, was den Spieler am häufigsten erwischt hat.
  if (won) $('tip').innerHTML = '';
  else {
    const counts = {};
    for (const d of st.deaths) counts[d.cause] = (counts[d.cause] ?? 0) + 1;
    const [cause, n] = Object.entries(counts).sort((a, b) => b[1] - a[1])[0];
    const lastForm = st.deaths.at(-1).form;
    const shieldTip = round.form.shield && NO_BOMB_TIPS[round.loadout.gadget];
    const text = cause === 'burst' && n < 5 ? shieldTip || FORM_TIPS[lastForm] : TIPS[cause];
    $('tip').innerHTML = `<b>Tipp gegen KOBOLT ${FORMS[lastForm - 1].version}:</b> ${text}`;
  }

  const i = DIFFICULTY_ORDER.indexOf(saved.difficulty), offer = !won && saved.losses >= 2 && i > 0;
  $('offer').hidden = !offer;
  if (offer) {
    const name = DIFFICULTY[DIFFICULTY_ORDER[i - 1]].name;
    $('offer').firstElementChild.textContent = `Zwei Runden verloren. Lust auf ${name}? KOBOLT zielt dann schlechter, kann aber alles, was er jetzt kann.`;
    $('easier').textContent = `Ja, ${name}!`;
  }
  $('again').textContent = offer ? 'Nein, nochmal so!' : 'Nochmal!';
  $('resultLine').textContent = pick(won ? ROBOT_LINES.lose : ROBOT_LINES.win);
  view.reset();
  stage = { kind: won ? 'win' : 'lose', form: won ? FORMS[4] : FORMS[st.deaths.at(-1).form - 1] };
}

// ---------- Menü ----------
function openMenu() {
  show('menu');
  round = null;
  stopMusic();
  $('levels').innerHTML = DIFFICULTY_ORDER.map((id) => `<button role="radio" data-level="${id}" aria-checked="${id === saved.difficulty}">${DIFFICULTY[id].name}</button>`).join('');
  $('menuLine').textContent = pick(ROBOT_LINES.menu);
  showKeys();
  view.reset();
  stage = { kind: 'menu', form: pick(FORMS) };
}
// ---------- Shop und Ausrüstung ----------
let chosen = 'rifle';
function openShop() {
  show('shop');
  chosen = saved.loadout.primary;
  $('racks').innerHTML = SLOTS.map((slot) => `<div class="rack"><span>${SLOT_NAMES[slot]}</span>${Object.keys(WEAPONS).filter((id) => WEAPONS[id].slot === slot)
    .map((id) => `<button class="card" data-weapon="${id}" lang="de"><img alt="" src="${view.icons[id]}"><span class="name">${WEAPONS[id].name.replace('schützen', 'schützen\u00ad')}</span><span class="tag"></span></button>`).join('')}</div>`).join('');
  showTasks($('shopTasks'));
  showShop();
}
function showShop() {
  showKeys();
  for (const b of $('racks').querySelectorAll('.card')) {
    const id = b.dataset.weapon, own = saved.owned.includes(id), worn = saved.loadout[WEAPONS[id].slot] === id;
    b.classList.toggle('locked', !own);
    b.classList.toggle('worn', worn);
    b.classList.toggle('picked', id === chosen);
    b.setAttribute('aria-pressed', id === chosen);
    const tag = b.lastChild;
    tag.hidden = own && !worn;
    tag.innerHTML = worn ? 'dabei' : `${WEAPONS[id].price} ${KEY_ICON}`;
  }
  const w = WEAPONS[chosen], own = saved.owned.includes(chosen), worn = saved.loadout[w.slot] === chosen, short = w.price - saved.keys, deal = $('deal');
  $('weaponTitle').textContent = w.name.replace('schützen', 'schützen\u00ad');
  $('weaponInfo').textContent = w.info;
  $('weaponHow').textContent = w.how ?? '';
  deal.disabled = own ? worn : short > 0;
  deal.classList.toggle('can', !deal.disabled);
  if (own) deal.textContent = worn ? SHOP_LINES.worn : SHOP_LINES.equip;
  else if (short > 0) deal.textContent = SHOP_LINES.short(short);
  else deal.innerHTML = `Kaufen für ${w.price} ${KEY_ICON}`;
}
$('racks').addEventListener('click', (e) => {
  const id = e.target.closest('.card')?.dataset.weapon;
  if (!id) return;
  chosen = id;
  // Was einem gehört, legt schon das Antippen an.
  if (saved.owned.includes(id)) { equip(saved, id); save(); }
  showShop();
});
$('deal').addEventListener('click', () => {
  if (saved.owned.includes(chosen)) equip(saved, chosen); else play(buy(saved, chosen) ? 'buy' : 'nope');
  save();
  showShop();
});
$('toShop').addEventListener('click', openShop);
$('resultShop').addEventListener('click', openShop);
$('shopBack').addEventListener('click', openMenu);
$('shopStart').addEventListener('click', startRound);

function showToggles() {
  for (const b of document.querySelectorAll('[data-toggle]')) {
    const on = saved[b.dataset.toggle];
    b.setAttribute('aria-pressed', on);
    b.textContent = `${b.dataset.toggle === 'sound' ? 'Ton' : 'Musik'} ${on ? 'an' : 'aus'}`;
  }
  input.look = saved.look;
  for (const b of document.querySelectorAll('[data-look]')) b.textContent = `Blick: ${saved.look}`;
  configureAudio(saved);
}

$('levels').addEventListener('click', (e) => {
  const id = e.target.dataset.level;
  if (!id) return;
  if (id !== saved.difficulty) saved.losses = 0;
  saved.difficulty = id;
  save();
  for (const b of $('levels').children) b.setAttribute('aria-checked', b.dataset.level === id);
});
for (const b of document.querySelectorAll('[data-toggle]')) b.addEventListener('click', () => { saved[b.dataset.toggle] = !saved[b.dataset.toggle]; save(); showToggles(); });
for (const b of document.querySelectorAll('[data-look]')) b.addEventListener('click', () => { const all = Object.keys(LOOK_SPEEDS); saved.look = all[(all.indexOf(saved.look) + 1) % all.length]; save(); showToggles(); });
$('jump').addEventListener('pointerdown', (e) => { e.preventDefault(); input.jump = true; });
$('scope').addEventListener('pointerdown', (e) => { e.preventDefault(); toggleScope(); });
$('start').addEventListener('click', startRound);
$('again').addEventListener('click', startRound);
$('easier').addEventListener('click', () => {
  saved.difficulty = DIFFICULTY_ORDER[Math.max(0, DIFFICULTY_ORDER.indexOf(saved.difficulty) - 1)];
  saved.losses = 0;
  save();
  startRound();
});
$('toMenu').addEventListener('click', openMenu);
$('pause').addEventListener('click', () => setPaused(true));
$('resume').addEventListener('click', () => { unlockAudio(); setPaused(false); });
$('quit').addEventListener('click', () => { setPaused(false); openMenu(); });
addEventListener('keydown', (e) => { if (e.code === 'Escape' || e.code === 'KeyP') setPaused(!paused); });

// ---------- Gerät ----------
input.onMode = (mode) => $('hud').classList.toggle('mouse', mode === 'mouse');
input.onMode(input.mode);
// Esc gibt die Maus frei: Dann ist auch Pause.
document.addEventListener('pointerlockchange', () => { if (!document.pointerLockElement && screen === 'game') setPaused(true); });
document.addEventListener('visibilitychange', () => { if (document.hidden) { setPaused(true); suspendAudio(); } else if (screen === 'game') unlockAudio(); });
matchMedia('(orientation: portrait)').addEventListener('change', (e) => { if (e.matches) setPaused(true); });
let resizeTimer = 0;
addEventListener('resize', () => {
  clearTimeout(resizeTimer);
  resizeTimer = setTimeout(() => {
    view.resize();
    input.layout();
  }, 120);
});
for (const type of ['pointerup', 'touchend', 'keydown']) addEventListener(type, unlockAudio, { passive: true });
document.addEventListener('click', (e) => { if (e.target.closest('button')) play('button'); });
// iPad: weder Zoomen noch Scrollen, auch nicht beim hektischen Tippen.
for (const type of ['gesturestart', 'dblclick', 'contextmenu']) document.addEventListener(type, (e) => e.preventDefault());
document.addEventListener('touchmove', (e) => e.preventDefault(), { passive: false });

setupApp();
showToggles();
openMenu();
requestAnimationFrame((t) => { last = t; frame(t); });

// Für automatische Tests und zum Nachmessen in der Konsole.
window.kampfarena = { get round() { return round; }, view, input, saved, get screen() { return screen; }, set speed(v) { speed = v; } };
