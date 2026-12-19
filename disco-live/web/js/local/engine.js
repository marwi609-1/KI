// Browser-Audio-Engine (WebAudio) – JS-Gegenstück zu audio_engine/ in Python.
// Gleiche Muster, gleiche Parameter, gleiche Analyse-Felder, damit visuals.js
// und die Steuer-Befehle unverändert funktionieren.
//
// Signalfluss:
//   Drums ──────────────────────────────┐
//   Bass ─┐                             ├─► Mix ─► Sättigung (tanh) ─► Analyser ─► Ausgabe
//   Lead ─┴► Resonanz-Tiefpass ─► (+Delay) ─► Sidechain-Duck ┘
//
// Zeitsteuerung: Lookahead-Scheduler (setInterval + AudioContext-Zeit) – so läuft der
// Takt sauber, auch wenn die UI ruckelt.

export const SCALES = {
  minor: [0, 2, 3, 5, 7, 8, 10],
  major: [0, 2, 4, 5, 7, 9, 11],
  dorian: [0, 2, 3, 5, 7, 9, 10],
  pentatonic: [0, 3, 5, 7, 10],
};
export const NOTE_NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
export const CUTOFF_MIN = 120, CUTOFF_MAX = 12000;

const STEPS = 16, BARS = 4;
const PROGRESSION = [0, 5, 2, 6];
const DEFAULT_MELODY = [7, null, 9, null, 7, null, 4, null, 5, null, 7, 9, null, 7, null, null];
const LOOKAHEAD = 0.15, TICK_MS = 25;

const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
const midiToHz = (m) => 440 * 2 ** ((m - 69) / 12);

/** Welche Drum-Sounds fallen auf diesen Schritt? (identisch zu patterns.drum_hits) */
export function drumHits(step, intensity) {
  const s = step % STEPS, hits = new Set();
  if (intensity >= 0.05 && s % 4 === 0) hits.add('kick');
  if (intensity >= 0.15 && (s === 4 || s === 12)) hits.add('clap');
  if (intensity >= 0.2 && s % 4 === 2) hits.add('ohat');
  if (intensity >= 0.45 && s % 2 === 0 && s % 4 !== 2) hits.add('hat');
  if (intensity >= 0.7 && s % 2 === 1) hits.add('hat');
  return hits;
}
export function bassActive(step, intensity) {
  const s = step % STEPS;
  return intensity >= 0.1 && (s === 0 || s % 4 === 2 || (intensity >= 0.5 && s % 4 === 3));
}

export class WebDisco {
  constructor() {
    this.bpm = 118; this.cutoff = 2500; this.resonance = 3; // Q in dB (WebAudio)
    this.intensity = 0.6; this.delayMix = 0.25; this.bassGain = 1;
    this.scaleName = 'minor'; this.rootPc = 9;
    this.melody = [...DEFAULT_MELODY];
    this.beatCount = 0; this.lastNote = -1;
    this.running = false;
    this._events = [];          // geplante Schritte, werden zur Hörzeit "abgespielt"
    this._globalStep = -1; this._stepTime = 0; this._playedStep = -1; this._playedTime = 0;
  }

  // ---------------------------------------------------------------- Start / Graph
  async start() {
    const ctx = (this.ctx = new (window.AudioContext || window.webkitAudioContext)({ latencyHint: 'interactive' }));
    await ctx.resume();                       // iOS: nur nach Nutzergeste

    // Rauschpuffer für Hats/Claps
    const nb = ctx.createBuffer(1, ctx.sampleRate, ctx.sampleRate);
    const d = nb.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    this.noise = nb;

    const mix = ctx.createGain();
    this.drumBus = ctx.createGain(); this.drumBus.gain.value = 0.9;
    this.synthBus = ctx.createGain();
    this.leadBus = ctx.createGain();
    this.lp = ctx.createBiquadFilter(); this.lp.type = 'lowpass';
    this.lp.frequency.value = this.cutoff; this.lp.Q.value = this.resonance;
    this.duck = ctx.createGain();             // Sidechain-Pump
    this.delay = ctx.createDelay(2);
    const fb = ctx.createGain(); fb.gain.value = 0.45;
    this.wet = ctx.createGain();

    this.drumBus.connect(mix);
    this.leadBus.connect(this.synthBus);
    this.synthBus.connect(this.lp).connect(this.duck).connect(mix);
    this.leadBus.connect(this.delay); this.delay.connect(fb).connect(this.delay);
    this.delay.connect(this.wet).connect(this.duck);

    // Sättigung: tanh(2x)-Kennlinie (WaveShaper kennt nur −1…1), Vorverstärkung wächst mit der Intensität
    this.pre = ctx.createGain();
    const shaper = ctx.createWaveShaper();
    const curve = new Float32Array(4096);
    for (let i = 0; i < curve.length; i++) curve[i] = Math.tanh(2 * (i / 2047.5 - 1)) / Math.tanh(2);
    shaper.curve = curve;
    const post = ctx.createGain(); post.gain.value = 0.8;
    mix.connect(this.pre).connect(shaper).connect(post);

    this.analyser = ctx.createAnalyser();
    this.analyser.fftSize = 2048; this.analyser.smoothingTimeConstant = 0.2;
    post.connect(this.analyser); this.analyser.connect(ctx.destination);
    this.fbuf = new Float32Array(this.analyser.frequencyBinCount);
    this.tbuf = new Float32Array(this.analyser.fftSize);

    this._applyParams();
    this._stepTime = ctx.currentTime + 0.1;
    this.running = true;
    this._timer = setInterval(() => this._schedule(), TICK_MS);
  }

  stop() { clearInterval(this._timer); this.ctx?.close(); this.running = false; }

  // ---------------------------------------------------------------- Parameter
  _applyParams() {
    if (!this.ctx) return;
    const t = this.ctx.currentTime;
    this.lp.frequency.setTargetAtTime(this.cutoff, t, 0.06);
    this.leadBus.gain.setTargetAtTime(0.35 + 0.65 * this.intensity, t, 0.05);
    this.pre.gain.setTargetAtTime(0.5 + 0.75 * this.intensity, t, 0.05);   // × Kennlinie (2x) ≙ Drive 1…2,5 wie in Python
    this.wet.gain.setTargetAtTime(this.delayMix, t, 0.05);
  }
  setBpm(v) { this.bpm = clamp(v, 60, 180); }
  setCutoff(hz) { this.cutoff = clamp(hz, CUTOFF_MIN, CUTOFF_MAX); this._applyParams(); }
  setIntensity(v) { this.intensity = clamp(v, 0, 1); this._applyParams(); }
  setBass(v) { this.bassGain = clamp(v, 0, 2); }          // Pegel der Basslinie, 1 = Standard
  setDelayMix(v) { this.delayMix = clamp(v, 0, 0.9); this._applyParams(); }
  setScale(name, rootPc) {
    if (name != null) { if (!SCALES[name]) throw new Error(`Unbekannte Tonleiter: ${name}`); this.scaleName = name; }
    if (rootPc != null) this.rootPc = ((rootPc % 12) + 12) % 12;
  }
  setMelody(deg) {
    if (deg.length !== STEPS) throw new Error(`Melodie braucht genau ${STEPS} Einträge`);
    this.melody = deg.map((d) => (d == null ? null : Math.trunc(d)));
  }
  clearMelody() { this.melody = new Array(STEPS).fill(null); }

  // ---------------------------------------------------------------- Tonleiter
  get _scale() { return SCALES[this.scaleName]; }
  get tonicRef() { return 48 + this.rootPc; }
  degreeToMidi(degree, shift = 12) {
    const n = this._scale.length;
    return this.tonicRef + shift + 12 * Math.floor(degree / n) + this._scale[((degree % n) + n) % n];
  }
  midiToDegree(midi) {
    const n = this._scale.length;
    let m = midi;
    while (m < this.tonicRef - 3) m += 12;
    while (m > this.tonicRef + 24) m -= 12;
    let best = 0, bd = Infinity;
    for (let d = 0; d < 2 * n; d++) {
      const dist = Math.abs(this.degreeToMidi(d, 0) - m);
      if (dist < bd) { bd = dist; best = d; }
    }
    return best;
  }
  _bassMidi(bar) {
    const n = this._scale.length;
    const m = this.tonicRef - 24 + this._scale[PROGRESSION[bar % 4] % n];
    return m < 31 ? m + 12 : m;
  }

  // ---------------------------------------------------------------- Live-Aufnahme
  _stepFloat() {
    this._pump();
    const stepS = 60 / this.bpm / 4;
    return this._playedStep + clamp((this.ctx.currentTime - this._playedTime) / stepS, 0, 1);
  }
  /** Schreibt eine Skalenstufe an die Loop-Position von vor `lookback` Sekunden. */
  recordDegree(degree, lookback = 0.15) {
    const stepS = 60 / this.bpm / 4;
    const idx = ((Math.round(this._stepFloat() - lookback / stepS) % STEPS) + STEPS) % STEPS;
    this.melody[idx] = degree;
    return idx;
  }

  // ---------------------------------------------------------------- Scheduler
  _schedule() {
    const now = this.ctx.currentTime;
    if (this._stepTime < now) this._stepTime = now + 0.02;   // Tab war im Hintergrund → neu aufsetzen
    while (this._stepTime < now + LOOKAHEAD) {
      this._globalStep++;
      this._playStep(this._globalStep, this._stepTime);
      this._stepTime += 60 / this.bpm / 4;
    }
  }

  _playStep(g, t) {
    const s = g % STEPS, bar = Math.floor(g / STEPS) % BARS, stepS = 60 / this.bpm / 4;
    const ev = { t, g, s, bar, kick: false, note: -1 };
    for (const h of drumHits(s, this.intensity)) {
      if (h === 'kick') { this._kick(t); ev.kick = true; }
      else if (h === 'clap') this._clap(t);
      else this._hat(t, h === 'ohat', s % 2 === 1);
    }
    if (bassActive(s, this.intensity)) this._bass(this._bassMidi(bar), t, stepS * 1.8);
    const deg = this.melody[s];
    if (deg != null && this.intensity >= 0.05) {
      ev.note = this.degreeToMidi(deg);
      this._lead(ev.note, t, stepS * 1.6);
    }
    this._events.push(ev);
  }

  /** Setzt Zähler/Position erst zur Hörzeit – die Visuals sollen mit dem Ton laufen. */
  _pump() {
    const now = this.ctx.currentTime;
    while (this._events.length && this._events[0].t <= now) {
      const e = this._events.shift();
      this._playedStep = e.g; this._playedTime = e.t;
      if (e.kick) this.beatCount++;
      if (e.note > 0) this.lastNote = e.note;
    }
  }

  // ---------------------------------------------------------------- Klangerzeuger
  _env(g, t, peak, decayTo, dur, attack = 0.002) {
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(peak, t + attack);
    g.gain.exponentialRampToValueAtTime(decayTo, t + dur);
  }
  _osc(type, freq, t, dur, dest, gain, detune = 0) {
    const o = this.ctx.createOscillator(); o.type = type; o.frequency.value = freq; o.detune.value = detune;
    const g = this.ctx.createGain(); o.connect(g).connect(dest);
    o.start(t); o.stop(t + dur + 0.05);
    return { o, g };
  }
  _noise(t, dur, hpFreq, dest) {
    const src = this.ctx.createBufferSource(); src.buffer = this.noise;
    const hp = this.ctx.createBiquadFilter(); hp.type = 'highpass'; hp.frequency.value = hpFreq;
    const g = this.ctx.createGain();
    src.connect(hp).connect(g).connect(dest);
    src.start(t, Math.random() * 0.5, dur + 0.05);
    return g;
  }

  _kick(t) {
    const { o, g } = this._osc('sine', 155, t, 0.4, this.drumBus);
    o.frequency.setTargetAtTime(45, t, 0.035);
    this._env(g, t, 0.95, 0.001, 0.38);
    // Sidechain: Synths ducken und pumpen zurück
    this.duck.gain.cancelScheduledValues(t);
    this.duck.gain.setValueAtTime(0.25, t);
    this.duck.gain.setTargetAtTime(1, t + 0.01, 0.12);
  }
  _clap(t) {
    const g = this._noise(t, 0.22, 1200, this.drumBus);
    g.gain.setValueAtTime(0.0001, t);
    [0, 0.012, 0.024].forEach((off) => {
      g.gain.setValueAtTime(0.45, t + off);
      g.gain.exponentialRampToValueAtTime(0.05, t + off + 0.011);
    });
    g.gain.setValueAtTime(0.18, t + 0.03);
    g.gain.exponentialRampToValueAtTime(0.001, t + 0.22);
  }
  _hat(t, open, ghost) {
    const dur = open ? 0.28 : 0.06;
    const g = this._noise(t, dur, 7000, this.drumBus);
    this._env(g, t, (open ? 0.3 : 0.28) * (ghost ? 0.7 : 1), 0.001, dur, 0.001);
  }
  _bass(midi, t, dur) {
    const f = midiToHz(midi);
    const a = this._osc('sine', f, t, dur, this.synthBus), b = this._osc('sawtooth', f, t, dur, this.synthBus);
    this._env(a.g, t, 0.38 * this.bassGain, 0.01, dur, 0.003);
    this._env(b.g, t, 0.2 * this.bassGain, 0.005, dur, 0.003);
  }
  _lead(midi, t, dur) {
    const f = midiToHz(midi);
    for (const [type, det, peak] of [['sawtooth', -5, 0.15], ['sawtooth', 5, 0.15], ['square', 0, 0.07]]) {
      const { g } = this._osc(type, f, t, dur, this.leadBus, 1, det);
      g.gain.setValueAtTime(0.0001, t);
      g.gain.linearRampToValueAtTime(peak, t + 0.004);
      g.gain.exponentialRampToValueAtTime(peak * 0.45, t + dur * 0.4);
      g.gain.exponentialRampToValueAtTime(0.0005, t + dur);
    }
  }

  // ---------------------------------------------------------------- Analyse für die Visuals
  analysis(nBands = 24) {
    this._pump();
    this.delay.delayTime.setTargetAtTime(Math.min(1.9, 3 * 60 / this.bpm / 4), this.ctx.currentTime, 0.05);
    this.analyser.getFloatFrequencyData(this.fbuf);
    this.analyser.getFloatTimeDomainData(this.tbuf);
    const binHz = this.ctx.sampleRate / this.analyser.fftSize;
    // WebAudio-dB ≈ Python-dB − 7 (Fensternormierung) → angleichen, dann auf 0..1
    const norm = (i) => clamp((this.fbuf[i] + 7 + 90) / 70, 0, 1);
    const range = (lo, hi, mode) => {
      const a = Math.max(1, Math.floor(lo / binHz)), b = Math.min(this.fbuf.length - 1, Math.max(a, Math.ceil(hi / binHz) - 1));
      let acc = 0, mx = 0;
      for (let i = a; i <= b; i++) { const v = norm(i); acc += v; mx = Math.max(mx, v); }
      return mode === 'max' ? mx : acc / (b - a + 1);
    };
    const bands = [];
    const ratio = (14000 / 40) ** (1 / nBands);
    for (let i = 0, lo = 40; i < nBands; i++, lo *= ratio) bands.push(range(lo, lo * ratio, 'max'));

    let sum = 0;
    for (const v of this.tbuf) sum += v * v;
    const gs = this._playedStep;
    return {
      type: 'frame', bands,
      bass: range(40, 160), mid: range(160, 2000), high: range(2000, 12000),
      rms: Math.sqrt(sum / this.tbuf.length),
      beat: this.beatCount,
      step: gs >= 0 ? gs % STEPS : 0, bar: gs >= 0 ? Math.floor(gs / STEPS) % BARS : 0,
      bpm: this.bpm, intensity: this.intensity,
      cutoff: Math.log(clamp(this.lp.frequency.value, CUTOFF_MIN, CUTOFF_MAX) / CUTOFF_MIN) / Math.log(CUTOFF_MAX / CUTOFF_MIN),
      note: this.lastNote,
    };
  }

  state() {
    return {
      bpm: this.bpm, cutoff_hz: this.cutoff, intensity: this.intensity, delay_mix: this.delayMix, bass: this.bassGain,
      scale: this.scaleName, root: NOTE_NAMES[this.rootPc],
      melody: this.melody.map((d) => (d == null ? null : this.degreeToMidi(d))),
      melody_degrees: [...this.melody],
    };
  }
}
