// Ton: Geräusche und Autoradio entstehen vollständig im Browser, es gibt keine Tondateien.
'use strict';

// Motorklang je Auto: Grundton in Hz, Umfang, Rauheit (Anteil der tiefen Rechteckwelle), Helligkeit
const ENGINES = {
  rost: [50, 62, .55, .8], knirps: [74, 92, .3, 1], taxi: [54, 70, .4, .9], pickup: [44, 58, .6, .8], rallye: [66, 95, .5, 1.15], polizei: [58, 80, .4, 1],
  muskel: [40, 66, .75, 1.1], monster: [32, 50, .9, 1], sport: [70, 115, .4, 1.25], formel: [110, 215, .2, 1.5], rakete: [60, 100, .4, 1.3], gold: [72, 118, .35, 1.2],
};

// Radiosender. chords: Akkorde als MIDI-Töne, je Takt einer. Schlagzeug und Bass als 16 Schritte.
const STATIONS = [
  { name: 'Brumm FM', bpm: 120, chords: [[57, 60, 64], [53, 57, 60], [60, 64, 67], [55, 59, 62]], kick: 'x...x...x...x...', snare: '....x.......x..x', hat: '..x...x...x...x.', bass: 'x..x..x.x..x..x.', chord: 'x..x..x...x.x...', lead: 'square', scale: [0, 2, 4, 7, 9], root: 72 },
  { name: 'Sonnendeck 98,3', bpm: 88, chords: [[60, 64, 67], [55, 59, 62], [57, 60, 64], [53, 57, 60]], kick: '........x.......', snare: '........x.....x.', hat: 'x.x.x.x.x.x.x.xx', bass: 'x..x..x...x.x...', chord: '..x...x...x...x.', lead: 'triangle', scale: [0, 2, 4, 7, 9], root: 72 },
  { name: 'Radio Nachtfahrt', bpm: 104, chords: [[50, 53, 57], [46, 50, 53], [53, 57, 60], [48, 52, 55]], kick: 'x.......x.x.....', snare: '....x.......x...', hat: 'x.x.x.x.x.x.x.x.', bass: 'x.x.x.x.x.x.x.x.', chord: 'x...............', long: true, lead: 'sawtooth', scale: [0, 3, 5, 7, 10], root: 74 },
];

const audio = {
  ctx: null, on: true, station: 0, step: 0, next: 0,

  start(offline) {
    if (this.ctx && !offline) { this.wake(); return; }
    // Auf dem iPhone und iPad auch bei Stummschalter spielen, wie eine Musik-App
    try { if (navigator.audioSession) navigator.audioSession.type = 'playback'; } catch (e) { /* nicht unterstützt */ }
    const C = window.AudioContext || window.webkitAudioContext; if (!C && !offline) return;
    const c = this.ctx = offline || new C();
    const gain = (v, to) => { const g = c.createGain(); g.gain.value = v; g.connect(to); return g; };
    const limit = c.createDynamicsCompressor(); limit.threshold.value = -10; limit.ratio.value = 12; limit.attack.value = .003; limit.release.value = .18; limit.connect(c.destination);
    this.master = gain(this.on ? .8 : 0, limit); this.out = gain(.9, this.master);
    this.musicTone = c.createBiquadFilter(); this.musicTone.type = 'lowpass'; this.musicTone.frequency.value = 14000; this.musicTone.connect(this.master);
    this.music = gain(.42, this.musicTone);
    const nb = this.noiseBuf = c.createBuffer(1, c.sampleRate, c.sampleRate), d = nb.getChannelData(0); for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    // Motor
    this.eng = gain(0, this.out); this.lp = c.createBiquadFilter(); this.lp.type = 'lowpass'; this.lp.frequency.value = 500; this.lp.Q.value = 1.5; this.lp.connect(this.eng);
    this.osc = [['sawtooth', 1, .5], ['square', .5, .4], ['sawtooth', 2.01, .28]].map(([t, k, v]) => { const o = c.createOscillator(), g = gain(v, this.lp); o.type = t; o.connect(g); o.start(); return [o, k, g]; });
    const loop = (type, f, q = 1) => { const s = c.createBufferSource(); s.buffer = nb; s.loop = true; const b = c.createBiquadFilter(); b.type = type; b.frequency.value = f; b.Q.value = q; const g = gain(0, this.out); s.connect(b).connect(g); s.start(0, Math.random()); return g; };
    this.skid = loop('bandpass', 1500, 3); this.jet = loop('lowpass', 900); this.wind = loop('bandpass', 650, .6); this.sea = loop('lowpass', 520); this.water = loop('highpass', 2500);
    // Martinshorn
    this.sir = gain(0, this.out); this.sirO = c.createOscillator(); this.sirO.type = 'square'; const sf = c.createBiquadFilter(); sf.type = 'lowpass'; sf.frequency.value = 1500; this.sirO.connect(sf).connect(this.sir); this.sirO.start();
    this.next = c.currentTime + .1;
    if (!offline) { this.wake(); setInterval(() => { if (c.state === 'running') this.schedule(c.currentTime + .18); }, 40); }
  },
  // Browser halten den Ton nach Tabwechsel oder Anruf an; jede Berührung weckt ihn wieder
  wake() { if (this.ctx && this.ctx.state !== 'running' && !document.hidden) this.ctx.resume().catch(() => {}); },
  sleep() { if (this.ctx && this.ctx.state === 'running') this.ctx.suspend().catch(() => {}); },
  mute(v) { this.on = !v; if (this.ctx) this.master.gain.setTargetAtTime(v ? 0 : .8, this.ctx.currentTime, .03); },

  // ---------- Radio ----------
  tune(i) { this.station = i; this.step = 0; if (this.ctx) { this.next = this.ctx.currentTime + .28; this.noise(4000, .22, .12); } },
  duck(mode) { // im Autohaus klingt das Radio wie von draußen, in der Pause leise
    if (!this.ctx || this.ducked === mode) return; this.ducked = mode; const t = this.ctx.currentTime;
    this.musicTone.frequency.setTargetAtTime(mode === 'shop' ? 1100 : 14000, t, .15); this.music.gain.setTargetAtTime(mode === 'pause' ? .16 : .42, t, .15);
  },
  schedule(until) {
    const st = STATIONS[this.station]; if (!st) return;
    const now = this.ctx.currentTime; if (this.next < now) this.next = now + .05;
    const len = 15 / st.bpm;
    while (this.next < until) { this.play(st, this.step++, this.next + (this.step % 2 ? 0 : len * .1), len); this.next += len; }
  },
  play(st, n, t, len) {
    const s = n % 16, bar = Math.floor(n / 16), ch = st.chords[bar % 4], part = Math.floor(bar / 4) % 4, hz = m => 440 * Math.pow(2, (m - 69) / 12), hit = k => st[k][s] === 'x';
    const thin = part === 2; // dritter Teil ohne große Trommel, damit es nicht eintönig wird
    if (hit('kick') && !thin) this.note(120, t, .16, 'sine', .8, 0, 42);
    if (hit('snare')) { this.hiss(1800, t, .13, .3, 'bandpass'); this.note(190, t, .07, 'triangle', .25, 0, 120); }
    if (hit('hat')) this.hiss(7500, t, s % 4 === 2 ? .07 : .03, .13, 'highpass');
    if (hit('bass')) this.note(hz(ch[0] - (ch[0] > 56 ? 24 : 12) + (s === 14 ? 7 : 0)), t, len * 1.7, 'sawtooth', .34, 480);
    if (hit('chord')) for (const m of ch) this.note(hz(m + 12), t, st.long ? len * 15 : len * 1.5, st.long ? 'sawtooth' : 'square', st.long ? .06 : .075, st.long ? 1100 : 2200);
    // Melodie: fester Zufall je Sender und Phrase, dadurch wiedererkennbar (A A B A)
    if (part !== 0 || bar >= 16) {
      const phrase = [0, 1, 0, 2][bar % 4] + (part === 2 ? 10 : 0), r = makeRng(st.bpm * 97 + phrase * 31 + s), a = r(), b = r();
      if (s % 2 === 0 && a < (s % 4 === 0 ? .75 : .38)) { const k = st.scale[Math.floor(b * 5)]; this.note(hz(s % 8 === 0 ? ch[Math.floor(b * 3)] + 12 + (ch[0] < 56 ? 12 : 0) : st.root + k), t, len * 2.4, st.lead, st.lead === 'triangle' ? .26 : .085, 2800); }
    }
  },
  note(f, t, dur, type, vol, cut = 0, to = 0) {
    const c = this.ctx, o = c.createOscillator(), g = c.createGain(); o.type = type; o.frequency.setValueAtTime(f, t); if (to) o.frequency.exponentialRampToValueAtTime(to, t + dur);
    g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(vol, t + Math.min(.01, dur / 4)); g.gain.setValueAtTime(vol, t + dur * .35); g.gain.exponentialRampToValueAtTime(.0008, t + dur);
    if (cut) { const b = c.createBiquadFilter(); b.type = 'lowpass'; b.frequency.value = cut; o.connect(b).connect(g); } else o.connect(g);
    g.connect(this.music); o.start(t); o.stop(t + dur + .02);
  },
  hiss(f, t, dur, vol, type) { const c = this.ctx, s = c.createBufferSource(), b = c.createBiquadFilter(), g = c.createGain(); s.buffer = this.noiseBuf; b.type = type; b.frequency.value = f; g.gain.setValueAtTime(vol, t); g.gain.exponentialRampToValueAtTime(.001, t + dur); s.connect(b).connect(g).connect(this.music); s.start(t, Math.random() * .7, dur + .02); },

  // ---------- Fahrgeräusche ----------
  engine(id, speed, top, gas, skid, boost, quiet) {
    if (!this.ctx) return;
    const [base, span, rough, bright] = ENGINES[id] || ENGINES.rost, t = this.ctx.currentTime, set = (a, v, k = .05) => a.setTargetAtTime(v, t, k);
    const r = clamp(speed / top, 0, 1.3), gears = 5, g = Math.min(gears - 1, Math.floor(r * gears)), rev = r * gears - g;
    let f = base + g * base * .16 + rev * span + (gas ? base * .15 : 0); if (id === 'rost') f *= 1 + Math.sin(t * 31) * .025; // die Rostlaube stottert
    for (const [o, k] of this.osc) set(o.frequency, f * k);
    set(this.osc[1][2].gain, rough); set(this.lp.frequency, (380 + f * 6 + (gas ? 900 : 0)) * bright, .06);
    set(this.eng.gain, quiet ? 0 : .1 + (gas ? .1 : 0), .06); set(this.skid.gain, quiet ? 0 : skid * .5, .04); set(this.jet.gain, !quiet && boost ? (id === 'rakete' ? 1 : .55) : 0, .06);
    set(this.wind.gain, quiet ? 0 : clamp((speed - 14) / 50, 0, 1) * .3, .2);
    if (quiet) { set(this.sir.gain, 0); set(this.sea.gain, 0, .2); set(this.water.gain, 0); }
  },
  // sea 0..1 Nähe zum Wasser, night 0..1, water 0..1 Nähe zu einem kaputten Hydranten
  ambient(dt, sea, night, water, siren) {
    if (!this.ctx) return; const t = this.ctx.currentTime;
    this.sea.gain.setTargetAtTime(sea * (.35 + Math.sin(t * .8) * .2), t, .3); this.water.gain.setTargetAtTime(water * .12, t, .1);
    this.sir.gain.setTargetAtTime(siren ? .07 : 0, t, .02); this.sirO.frequency.setTargetAtTime(t % 1.4 < .7 ? 440 : 585, t, .008);
    if (Math.random() < dt * (night > .6 ? .5 : .28)) { if (night > .6) for (let i = 0; i < 4; i++) this.tone(4300, .035, 'sine', .035, i * .06); else { const f = 2300 + Math.random() * 1500; for (let i = 0; i < 2 + Math.random() * 3; i++) this.tone(f, .08, 'sine', .04, i * .13, f * (1.1 + Math.random() * .35)); } }
  },

  // ---------- Einzelne Geräusche ----------
  tone(f, dur = .15, type = 'sine', vol = .2, when = 0, to = f) {
    if (!this.ctx) return;
    const c = this.ctx, t = c.currentTime + when, o = c.createOscillator(), g = c.createGain();
    o.type = type; o.frequency.setValueAtTime(f, t); o.frequency.exponentialRampToValueAtTime(to, t + dur);
    g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(vol * 1.7, t + .008); g.gain.setValueAtTime(vol * 1.7, t + Math.max(.01, dur * .4)); g.gain.exponentialRampToValueAtTime(.0008, t + dur);
    o.connect(g).connect(this.out); o.start(t); o.stop(t + dur + .02);
  },
  noise(f, dur, vol) {
    if (!this.ctx) return;
    const c = this.ctx, t = c.currentTime, s = c.createBufferSource(), b = c.createBiquadFilter(), g = c.createGain();
    s.buffer = this.noiseBuf; b.type = 'lowpass'; b.frequency.setValueAtTime(f, t); b.frequency.exponentialRampToValueAtTime(80, t + dur);
    g.gain.setValueAtTime(vol, t); g.gain.exponentialRampToValueAtTime(.001, t + dur); s.connect(b).connect(g).connect(this.out); s.start(t, Math.random() * .1, dur);
  },
  coin(n) { const f = 880 * Math.pow(2, [0, 2, 4, 7, 9, 12][n % 6] / 12); this.tone(f, .1, 'square', .1); this.tone(f * 1.5, .25, 'sine', .28, .05); },
  bag() { [0, 4, 7, 12].forEach((s, i) => this.tone(660 * Math.pow(2, s / 12), .2, 'triangle', .35, i * .06)); this.noise(6000, .12, .15); },
  win() { [0, 4, 7, 12, 7, 12, 16].forEach((s, i) => { this.tone(523 * Math.pow(2, s / 12), .28, 'triangle', .35, i * .1); this.tone(262 * Math.pow(2, s / 12), .25, 'square', .06, i * .1); }); },
  buy() { this.tone(1200, .07, 'square', .12); this.tone(1800, .5, 'sine', .3, .08); this.noise(7000, .2, .25); this.win(); }, // Registrierkasse
  lose() { [5, 3, 0].forEach((s, i) => this.tone(262 * Math.pow(2, s / 12), .3, 'triangle', .35, i * .16)); },
  crash(v) { this.noise(700 + v * 3500, .15 + v * .35, .3 + v * .8); this.tone(130, .22, 'sine', .6 * v, 0, 45); if (v > .5) for (let i = 0; i < 4; i++) this.tone(2200 + Math.random() * 2600, .12, 'triangle', .09, .05 + i * .05); },
  horn(id, vol = 1) { const [a, b] = id === 'monster' ? [185, 233] : id === 'knirps' ? [620, 740] : id === 'rost' ? [330, 349] : [392, 494]; for (const f of [a, b]) this.tone(f, .4, 'sawtooth', .16 * vol); },
  shout() { const f = 380 + Math.random() * 300; this.tone(f, .1, 'sawtooth', .09, 0, f * 1.5); this.tone(f * 1.5, .16, 'sawtooth', .08, .09, f * .9); },
  beep() { this.tone(980, .09, 'square', .16); },
  click() { this.tone(720, .05, 'triangle', .22); },
  no() { this.tone(180, .18, 'square', .14); this.tone(140, .22, 'square', .14, .12); },
  splash() { this.noise(3500, .9, .9); },
};
