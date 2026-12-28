// Alle Töne entstehen im Code (WebAudio), es gibt keine Tondateien.
let ctx = null, master = null, musicBus = null, noise = null;
let settings = { sound: true, music: true };
let beat = null;

export function configureAudio(next) {
  settings = { ...settings, ...next };
  if (master) master.gain.setTargetAtTime(settings.sound ? 0.55 : 0, ctx.currentTime, 0.02);
  if (musicBus) musicBus.gain.setTargetAtTime(settings.music ? 0.3 : 0, ctx.currentTime, 0.05);
}

// Browser erlauben Ton erst nach einer Berührung.
export function unlockAudio() {
  if (!ctx) {
    const Audio = window.AudioContext || window.webkitAudioContext;
    if (!Audio) return;
    ctx = new Audio();
    master = ctx.createGain();
    const limiter = ctx.createDynamicsCompressor();
    master.connect(limiter).connect(ctx.destination);
    musicBus = ctx.createGain();
    musicBus.connect(master);
    noise = ctx.createBuffer(1, ctx.sampleRate, ctx.sampleRate);
    const d = noise.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    master.gain.value = 0;
    configureAudio({});
  }
  if (ctx.state !== 'running') ctx.resume().catch(() => {});
}

export function suspendAudio() { ctx?.suspend().catch(() => {}); }

function envelope(t, volume, length, bus) {
  const g = ctx.createGain();
  g.gain.setValueAtTime(volume, t);
  g.gain.exponentialRampToValueAtTime(0.0008, t + length);
  g.connect(bus);
  return g;
}
function tone(type, from, to, length, volume, { delay = 0, bus = master, detune = 0 } = {}) {
  const t = ctx.currentTime + delay, o = ctx.createOscillator();
  o.type = type;
  o.detune.value = detune;
  o.frequency.setValueAtTime(from, t);
  o.frequency.exponentialRampToValueAtTime(Math.max(20, to), t + length);
  o.connect(envelope(t, volume, length, bus));
  o.start(t);
  o.stop(t + length);
}
function hiss(filter, from, to, length, volume, { delay = 0, bus = master, q = 1 } = {}) {
  const t = ctx.currentTime + delay, s = ctx.createBufferSource(), f = ctx.createBiquadFilter();
  s.buffer = noise;
  f.type = filter;
  f.Q.value = q;
  f.frequency.setValueAtTime(from, t);
  f.frequency.exponentialRampToValueAtTime(to, t + length);
  s.connect(f).connect(envelope(t, volume, length, bus));
  s.start(t, Math.random() * 0.5, length);
}
const wobble = (v, by = 0.08) => v * (1 + (Math.random() - 0.5) * by * 2);
// Metallklang: mehrere schiefe Obertöne
function clang(f, length, volume) { for (const [k, v] of [[1, 1], [2.76, 0.6], [5.4, 0.35]]) tone('sine', wobble(f * k, 0.03), f * k * 0.98, length / Math.sqrt(k), volume * v); }

const SOUNDS = {
  rifle() { tone('square', wobble(420), 110, 0.07, 0.13); hiss('highpass', 1800, 900, 0.06, 0.2); },
  pistol() { tone('square', wobble(760), 130, 0.1, 0.2); hiss('bandpass', 2600, 500, 0.12, 0.4); },
  bow() { tone('triangle', 520, 150, 0.12, 0.25); hiss('bandpass', 1500, 3500, 0.16, 0.3, { q: 2 }); },
  bowDraw() { hiss('bandpass', 300, 900, 0.5, 0.12, { q: 6 }); },
  shotgun() { hiss('lowpass', 5200, 220, 0.32, 1.1); tone('square', 190, 45, 0.16, 0.4); clang(900, 0.1, 0.06); },
  sniper() { hiss('highpass', 900, 300, 0.5, 0.55); tone('sawtooth', 900, 50, 0.32, 0.4); tone('sine', 120, 35, 0.5, 0.7); },
  flare() { tone('sawtooth', 260, 900, 0.32, 0.16); hiss('bandpass', 900, 3000, 0.45, 0.5); },
  smg() { tone('square', wobble(560), 170, 0.045, 0.1); hiss('highpass', 2600, 1500, 0.04, 0.18); },
  revolver() { tone('square', 330, 60, 0.18, 0.35); hiss('lowpass', 4200, 300, 0.24, 0.85); },
  saw() { tone('sawtooth', wobble(105, 0.2), 88, 0.12, 0.2); hiss('bandpass', wobble(1700, 0.2), 1400, 0.1, 0.12); },
  deflect() { clang(wobble(1500), 0.5, 0.2); },
  smoke() { hiss('bandpass', 3000, 700, 1.2, 0.5); },
  burn() { hiss('lowpass', 500, 2600, 0.5, 0.55); },
  heal() { [392, 523, 659].forEach((f, i) => tone('triangle', f, f, 0.35, 0.16, { delay: i * 0.36 })); },
  healed() { tone('triangle', 784, 1047, 0.25, 0.2); },
  beam() { tone('sine', wobble(1500, 0.1), 2100, 0.22, 0.06); hiss('highpass', 5000, 7000, 0.2, 0.09); },
  key() { [988, 1319, 1760].forEach((f, i) => { tone('triangle', f, f, 0.25, 0.2, { delay: i * 0.08 }); clang(f * 2, 0.2, 0.03); }); },
  buy() { [523, 784, 1047].forEach((f, i) => tone('square', f, f, 0.16, 0.12, { delay: i * 0.07 })); clang(520, 0.4, 0.14); },
  nope() { tone('square', 200, 150, 0.14, 0.12); },
  robotShot() { tone('sawtooth', wobble(300), 90, 0.13, 0.16); tone('square', 900, 200, 0.05, 0.05); },
  heavyShot() { tone('sawtooth', 200, 36, 0.4, 0.4); hiss('lowpass', 2400, 150, 0.35, 0.6); },
  swish() { hiss('bandpass', 700, 3200, 0.17, 0.5, { q: 2 }); },
  robotSwish() { hiss('bandpass', 300, 1200, 0.25, 0.7, { q: 2 }); },
  hit() { clang(wobble(620), 0.12, 0.1); hiss('highpass', 3000, 2000, 0.03, 0.16); },
  bigHit() { clang(330, 0.35, 0.22); hiss('lowpass', 1800, 200, 0.15, 0.6); },
  block() { clang(wobble(1050), 0.4, 0.14); },
  ouch() { tone('triangle', 260, 90, 0.18, 0.4); hiss('lowpass', 900, 200, 0.12, 0.4); },
  wood() { hiss('bandpass', wobble(900), 350, 0.07, 0.5, { q: 3 }); },
  crate() { hiss('bandpass', 1100, 200, 0.3, 0.9, { q: 1.5 }); tone('square', 160, 60, 0.12, 0.15); },
  throw() { tone('sine', 300, 760, 0.28, 0.15); },
  land() { tone('square', 1300, 1300, 0.04, 0.09); tone('square', 1300, 1300, 0.04, 0.09, { delay: 0.12 }); },
  boom() { tone('sine', 150, 28, 0.7, 0.9); hiss('lowpass', 3200, 80, 0.75, 1.1); },
  shieldBreak() { clang(240, 0.9, 0.25); hiss('highpass', 900, 4000, 0.4, 0.4); },
  dodge() { hiss('bandpass', 2400, 500, 0.2, 0.45, { q: 1.5 }); },
  aimWarn() { tone('square', 520, 1040, 0.85, 0.06); },
  chargeWarn() { for (let i = 0; i < 3; i++) tone('sawtooth', 180 + i * 60, 240 + i * 80, 0.18, 0.16, { delay: i * 0.22 }); },
  swingWarn() { tone('triangle', 200, 420, 0.32, 0.18); },
  charge() { tone('sawtooth', 70, 160, 0.7, 0.3); hiss('lowpass', 300, 1500, 0.6, 0.5); },
  crash() { tone('sine', 110, 30, 0.5, 0.8); clang(170, 0.8, 0.28); },
  empty() { tone('square', 240, 180, 0.04, 0.06); },
  reloaded() { tone('square', 700, 700, 0.03, 0.07); tone('square', 1000, 1000, 0.04, 0.07, { delay: 0.05 }); },
  select() { tone('square', 480, 720, 0.05, 0.08); },
  count() { tone('square', 440, 440, 0.12, 0.14); },
  go() { tone('square', 880, 880, 0.3, 0.16); tone('square', 1320, 1320, 0.3, 0.08); },
  robotDown() { tone('sawtooth', 700, 40, 0.9, 0.3); tone('sine', 120, 26, 0.9, 0.9); hiss('lowpass', 4000, 80, 0.9, 1); for (let i = 0; i < 5; i++) tone('sine', 1500 + Math.random() * 1500, 900, 0.09, 0.08, { delay: 0.35 + i * 0.11 }); },
  playerDown() { [880, 740, 587, 440].forEach((f, i) => tone('triangle', f, f * 0.97, 0.3, 0.22, { delay: i * 0.11 })); },
  win() { [523, 659, 784, 1047, 784, 1047].forEach((f, i) => { tone('square', f, f, 0.22, 0.13, { delay: i * 0.12 }); tone('triangle', f / 2, f / 2, 0.25, 0.2, { delay: i * 0.12 }); }); },
  lose() { [392, 370, 349, 294].forEach((f, i) => tone('square', f, f * 0.99, 0.32, 0.11, { delay: i * 0.2 })); },
  jump() { hiss('bandpass', 500, 1300, 0.12, 0.25); },
  landed() { hiss('lowpass', 500, 120, 0.09, 0.45); },
  step() { hiss('lowpass', wobble(700, 0.2), 180, 0.06, 0.16); },
  marker() { tone('sine', 1900, 1700, 0.05, 0.12); },
  scope() { tone('triangle', 900, 1500, 0.06, 0.12); hiss('highpass', 3500, 5000, 0.05, 0.12); },
  button() { tone('square', 330, 520, 0.07, 0.1); },
};

export function play(name) {
  if (ctx?.state === 'running' && settings.sound) SOUNDS[name]();
}

const EVENT_SOUND = {
  shot: (e) => (e.by === 'player' ? e.weapon : e.weapon === 'heavy' ? 'heavyShot' : 'robotShot'),
  swing: (e) => (e.by === 'player' ? 'swish' : 'robotSwish'),
  hit: (e) => (e.burn ? null : e.damage > 20 ? 'bigHit' : 'hit'),
  block: 'block', draw: 'bowDraw', saw: 'saw', deflect: 'deflect', smoke: 'smoke', burn: 'burn', heal: 'heal', healed: 'healed', beam: 'beam', playerHit: 'ouch', coverHit: (e) => (e.solid ? null : 'wood'), coverBreak: 'crate', throw: 'throw', bombLand: 'land',
  explode: 'boom', shieldBreak: 'shieldBreak', dodge: 'dodge', charge: 'charge', crash: 'crash', reloaded: 'reloaded', switch: 'select',
  telegraph: (e) => ({ heavy: 'aimWarn', charge: 'chargeWarn', swing: 'swingWarn' })[e.attack],
  count: 'count', go: 'go', jump: 'jump', landed: 'landed', playerDown: 'playerDown', ko: (e) => (e.winner === 'player' ? 'robotDown' : null),
};
export function playEvent(e) {
  const s = EVENT_SOUND[e.type], name = typeof s === 'function' ? s(e) : s;
  if (name) play(name);
}

// Kleiner Beat: Bass und Schlagzeug, wird mit jeder KOBOLT-Fassung etwas dichter.
const BASS = [55, 0, 55, 65.4, 0, 55, 0, 49, 55, 0, 55, 82.4, 0, 73.4, 65.4, 49];
export function startMusic(level = 1) {
  if (beat) { beat.level = level; return; }
  beat = { step: 0, next: 0, level, timer: setInterval(tick, 60) };
}
export function stopMusic() { if (beat) clearInterval(beat.timer); beat = null; }
function tick() {
  if (ctx?.state !== 'running' || !settings.sound || !settings.music) return;
  if (beat.next < ctx.currentTime) beat.next = ctx.currentTime + 0.05;
  while (beat.next < ctx.currentTime + 0.16) {
    const s = beat.step % 16, o = { delay: beat.next - ctx.currentTime, bus: musicBus }, f = BASS[s];
    if (s % 4 === 0 || (beat.level > 3 && s === 10)) tone('sine', 140, 42, 0.18, 0.8, o);
    if (s % 8 === 4) hiss('bandpass', 1800, 900, 0.14, 0.6, o);
    if (s % 2 === 0 || beat.level > 1) hiss('highpass', 7000, 8000, 0.035, s % 4 === 2 ? 0.3 : 0.15, o);
    if (f) tone('sawtooth', f * 2, f * 2, 0.13, 0.24, o);
    if (beat.level > 2 && Math.floor(beat.step / 16) % 2 && f) tone('square', f * 8, f * 8, 0.07, 0.06, o);
    beat.step++;
    beat.next += 0.128 - beat.level * 0.003;
  }
}
