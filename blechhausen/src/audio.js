// Alle Klänge entstehen im Browser, es gibt keine Tondateien.
'use strict';
const audio = {
  ctx: null, on: true,
  start() {
    if (this.ctx) { this.ctx.resume(); return; }
    const C = window.AudioContext || window.webkitAudioContext; if (!C) return;
    const c = this.ctx = new C();
    this.out = c.createGain(); this.out.gain.value = this.on ? .5 : 0;
    const comp = c.createDynamicsCompressor(); this.out.connect(comp).connect(c.destination);
    const nb = this.noiseBuf = c.createBuffer(1, c.sampleRate, c.sampleRate), d = nb.getChannelData(0); for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    this.eng = c.createGain(); this.eng.gain.value = 0; this.lp = c.createBiquadFilter(); this.lp.type = 'lowpass'; this.lp.frequency.value = 500; this.lp.connect(this.eng).connect(this.out);
    this.osc = [['sawtooth', 1, .5], ['square', .5, .35], ['sawtooth', 1.505, .18]].map(([t, k, v]) => { const o = c.createOscillator(), g = c.createGain(); o.type = t; g.gain.value = v; o.connect(g).connect(this.lp); o.start(); return [o, k]; });
    const loop = (type, f) => { const s = c.createBufferSource(); s.buffer = nb; s.loop = true; const b = c.createBiquadFilter(); b.type = type; b.frequency.value = f; const g = c.createGain(); g.gain.value = 0; s.connect(b).connect(g).connect(this.out); s.start(); return g; };
    this.skid = loop('bandpass', 1500); this.jet = loop('lowpass', 900);
  },
  mute(v) { this.on = !v; if (this.ctx) this.out.gain.setTargetAtTime(v ? 0 : .5, this.ctx.currentTime, .03); },
  engine(speed, top, gas, skid, boost, quiet) {
    if (!this.ctx) return;
    const t = this.ctx.currentTime, r = clamp(speed / top, 0, 1.3), gears = 5, g = Math.min(gears - 1, Math.floor(r * gears)), in_ = r * gears - g;
    const f = 42 + g * 9 + in_ * 58 + (gas ? 8 : 0);
    for (const [o, k] of this.osc) o.frequency.setTargetAtTime(f * k, t, .05);
    this.lp.frequency.setTargetAtTime(280 + f * 5 + (gas ? 500 : 0), t, .06);
    this.eng.gain.setTargetAtTime(quiet ? 0 : .09 + (gas ? .07 : 0), t, .06);
    this.skid.gain.setTargetAtTime(quiet ? 0 : skid * .16, t, .04); this.jet.gain.setTargetAtTime(!quiet && boost ? .4 : 0, t, .06);
  },
  tone(f, dur = .15, type = 'sine', vol = .2, when = 0, to = f) {
    if (!this.ctx) return;
    const c = this.ctx, t = c.currentTime + when, o = c.createOscillator(), g = c.createGain();
    o.type = type; o.frequency.setValueAtTime(f, t); o.frequency.exponentialRampToValueAtTime(to, t + dur);
    g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(vol, t + .008); g.gain.exponentialRampToValueAtTime(.0008, t + dur);
    o.connect(g).connect(this.out); o.start(t); o.stop(t + dur + .02);
  },
  noise(f, dur, vol) {
    if (!this.ctx) return;
    const c = this.ctx, t = c.currentTime, s = c.createBufferSource(), b = c.createBiquadFilter(), g = c.createGain();
    s.buffer = this.noiseBuf; b.type = 'lowpass'; b.frequency.setValueAtTime(f, t); b.frequency.exponentialRampToValueAtTime(80, t + dur);
    g.gain.setValueAtTime(vol, t); g.gain.exponentialRampToValueAtTime(.001, t + dur); s.connect(b).connect(g).connect(this.out); s.start(t, Math.random() * .5, dur);
  },
  coin(n) { const f = 880 * Math.pow(2, [0, 2, 4, 7, 9, 12][Math.min(5, n % 6)] / 12); this.tone(f, .1, 'square', .05); this.tone(f * 1.5, .22, 'sine', .14, .05); },
  bag() { [0, 4, 7, 12].forEach((s, i) => this.tone(660 * Math.pow(2, s / 12), .2, 'triangle', .2, i * .06)); },
  win() { [0, 4, 7, 12, 7, 12, 16].forEach((s, i) => this.tone(523 * Math.pow(2, s / 12), .28, 'triangle', .22, i * .1)); },
  lose() { [5, 3, 0].forEach((s, i) => this.tone(262 * Math.pow(2, s / 12), .3, 'triangle', .2, i * .16)); },
  crash(v) { this.noise(500 + v * 2200, .15 + v * .3, .15 + v * .55); this.tone(110, .2, 'sine', .3 * v, 0, 45); },
  horn() { this.tone(392, .35, 'sawtooth', .1); this.tone(494, .35, 'sawtooth', .1); },
  no() { this.tone(180, .18, 'square', .08); this.tone(140, .22, 'square', .08, .12); },
  splash() { this.noise(3000, .8, .5); },
};
