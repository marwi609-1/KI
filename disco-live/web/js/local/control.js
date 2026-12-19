// Steuer-Schicht im Browser – JS-Gegenstück zu control/ in Python:
// Controller (Befehle), parseText (Freitext de/en), HumInterpreter (Pitch-Frames → Musik).
// Befehlsnamen und Argumente sind identisch zur Python-Version (siehe control/commands.py).
import { SCALES, NOTE_NAMES, CUTOFF_MIN, CUTOFF_MAX } from './engine.js';

const normToHz = (v) => CUTOFF_MIN * (CUTOFF_MAX / CUTOFF_MIN) ** Math.min(1, Math.max(0, +v));
const hzToNorm = (hz) => Math.log(hz / CUTOFF_MIN) / Math.log(CUTOFF_MAX / CUTOFF_MIN);
const need = (c, key) => {                       // Pflichtargument vorhanden?
  if (c[key] === undefined || c[key] === null) throw new Error(`${key} fehlt`);
  return c[key];
};
const num = (c, key) => {                        // … und eine echte Zahl?
  const v = Number(need(c, key));
  if (!Number.isFinite(v)) throw new Error(`${key} ist keine Zahl`);
  return v;
};

export class Controller {
  constructor(engine, onEvent = () => {}) {
    this.engine = engine;
    this.onEvent = onEvent;
    this.humMapping = { record: true, intensity: true, filter: true };
    const e = engine;
    this.handlers = {
      set_tempo: (c) => { e.setBpm(num(c, 'bpm')); return `Tempo → ${e.bpm.toFixed(0)} BPM`; },
      adjust_tempo: (c) => { e.setBpm(e.bpm + num(c, 'delta')); return `Tempo → ${e.bpm.toFixed(0)} BPM`; },
      set_filter: (c) => { e.setCutoff(normToHz(num(c, 'value'))); return `Filter → ${e.cutoff.toFixed(0)} Hz`; },
      adjust_filter: (c) => { e.setCutoff(normToHz(hzToNorm(e.cutoff) + num(c, 'delta'))); return `Filter → ${e.cutoff.toFixed(0)} Hz`; },
      set_intensity: (c) => { e.setIntensity(num(c, 'value')); return `Intensität → ${e.intensity.toFixed(2)}`; },
      adjust_intensity: (c) => { e.setIntensity(e.intensity + num(c, 'delta')); return `Intensität → ${e.intensity.toFixed(2)}`; },
      set_delay: (c) => { e.setDelayMix(num(c, 'value')); return `Delay → ${e.delayMix.toFixed(2)}`; },
      set_bass: (c) => { e.setBass(num(c, 'value')); return `Bass → ${e.bassGain.toFixed(2)}`; },
      adjust_bass: (c) => { e.setBass(e.bassGain + num(c, 'delta')); return `Bass → ${e.bassGain.toFixed(2)}`; },
      set_melody: (c) => { e.setMelody(need(c, 'degrees')); return 'Melodie gesetzt'; },
      clear_melody: () => { e.clearMelody(); return 'Melodie gelöscht – summ eine neue ein'; },
      record_note: (c) => {
        const deg = e.midiToDegree(num(c, 'midi'));
        const step = e.recordDegree(deg, c.lookback_s ?? 0.15);
        return `Note ${NOTE_NAMES[e.degreeToMidi(deg) % 12]} → Schritt ${step + 1}`;
      },
      set_scale: (c) => {
        let pc = null;
        if (c.root != null) {
          pc = NOTE_NAMES.indexOf(String(c.root).toUpperCase().replace('♯', '#'));
          if (pc < 0) throw new Error(`Unbekannter Grundton ${c.root}`);
        }
        e.setScale(c.name ?? null, pc);
        return `Tonleiter → ${NOTE_NAMES[e.rootPc]} ${e.scaleName}`;
      },
      set_hum_mapping: (c) => {
        for (const k of Object.keys(this.humMapping)) if (k in c) this.humMapping[k] = !!c[k];
        const on = Object.keys(this.humMapping).filter((k) => this.humMapping[k]);
        return 'Summen steuert: ' + (on.length ? on.join(', ') : 'nichts');
      },
    };
  }

  execute(command) {
    const h = this.handlers[command.cmd];
    if (!h) return { ok: false, message: `Unbekannter Befehl: ${command.cmd}` };
    try {
      const message = h(command);
      this.onEvent(message);
      return { ok: true, message };
    } catch (err) {
      return { ok: false, message: `${command.cmd}: ungültige Argumente (${err.message})` };
    }
  }

  handleText(text) {
    const cmds = parseText(text);
    return cmds.length ? cmds.map((c) => this.execute(c)) : [{ ok: false, message: `Nicht verstanden: "${text}"` }];
  }
}

// ---- Freitext-Parser ------------------------------------------------------------------
// JS-\b kennt keine Umlaute → eigene Wortgrenzen mit Unicode-Lookarounds.
const B = '(?<![\\p{L}\\p{N}])', E = '(?![\\p{L}\\p{N}])';
// Bass-Phrasen werden zuerst ausgewertet und aus dem Text entfernt, sonst löst „bass lauter“ auch „lauter“ aus.
const BASS_RULES = [
  [new RegExp(`(?:mehr|more|fetter\\p{L}*|stärker\\p{L}*|extra)\\s+bass|bass\\s+(?:lauter|boost|rauf|hoch|stärker|fetter|up)|bass\\s+an${E}|boost the bass`, 'u'), { cmd: 'adjust_bass', delta: 0.4 }],
  [new RegExp(`(?:weniger|less|schwächer\\p{L}*)\\s+bass|bass\\s+(?:leiser|runter|weniger|down|schwächer)|kein(?:en)?\\s+bass|bass\\s+aus${E}|no bass`, 'u'), { cmd: 'adjust_bass', delta: -0.4 }],
];

const RULES = [
  [`${B}(?:schneller|faster|speed up|beschleunig)`, [{ cmd: 'adjust_tempo', delta: 8 }]],
  [`${B}(?:langsamer|slower|slow down|runter vom gas)`, [{ cmd: 'adjust_tempo', delta: -8 }]],
  [`${B}(?:dunkler|dumpf|darker|filter zu|close the filter|muffled)`, [{ cmd: 'adjust_filter', delta: -0.25 }]],
  [`${B}(?:heller|brighter|öffne|oeffne|filter auf|open the filter|sweep)`, [{ cmd: 'adjust_filter', delta: 0.25 }]],
  [`${B}(?:drop|peak|volle power|full power|ausrasten|mehr energie|more energy|lauter|intensiver)`, [{ cmd: 'adjust_intensity', delta: 0.25 }]],
  [`${B}(?:breakdown|ruhiger|calmer|chill|weniger energie|less energy|leiser|sanfter)`, [{ cmd: 'adjust_intensity', delta: -0.25 }]],
  [`${B}(?:mehr echo|more delay|mehr delay|echo an)`, [{ cmd: 'set_delay', value: 0.6 }]],
  [`${B}(?:weniger echo|less delay|kein echo|echo aus|no delay)`, [{ cmd: 'set_delay', value: 0.05 }]],
  [`${B}(?:lösche|loesche|clear|neue melodie|new melody)`, [{ cmd: 'clear_melody' }]],
  [`${B}(?:summen aus|hum off|stimme aus)`, [{ cmd: 'set_hum_mapping', record: false, intensity: false, filter: false }]],
  [`${B}(?:summen an|hum on|stimme an)`, [{ cmd: 'set_hum_mapping', record: true, intensity: true, filter: true }]],
  [`${B}(?:moll|minor)${E}`, [{ cmd: 'set_scale', name: 'minor' }]],
  [`${B}(?:dur|major)${E}`, [{ cmd: 'set_scale', name: 'major' }]],
  [`${B}(?:dorisch|dorian)`, [{ cmd: 'set_scale', name: 'dorian' }]],
  [`${B}(?:pentatonik|pentatonic)`, [{ cmd: 'set_scale', name: 'pentatonic' }]],
].map(([src, cmds]) => [new RegExp(src, 'u'), cmds]);

export function parseText(text) {
  let t = text.toLowerCase();
  const cmds = [];
  let m = t.match(/(\d{2,3})\s*(?:bpm|schläge)/) || t.match(/(?:tempo|bpm)\D{0,12}(\d{2,3})/);
  if (m) { cmds.push({ cmd: 'set_tempo', bpm: +m[1] }); t = t.replace(m[0], ' '); }
  m = t.match(new RegExp(`${B}(?:in|root|grundton)\\s+([a-g][#♯]?)${E}`, 'u'));
  if (m) cmds.push({ cmd: 'set_scale', root: m[1].toUpperCase() });
  const hits = [];
  for (const [re, cmd] of BASS_RULES) {
    const r = re.exec(t);
    if (r) { hits.push([r.index, [cmd]]); t = t.slice(0, r.index) + ' '.repeat(r[0].length) + t.slice(r.index + r[0].length); }
  }
  for (const [re, list] of RULES) { const r = re.exec(t); if (r) hits.push([r.index, list]); }
  hits.sort((a, b) => a[0] - b[0]);                    // in Satzreihenfolge ausführen
  for (const [, list] of hits) cmds.push(...list.map((c) => ({ ...c })));
  return cmds;
}

// ---- Summ-Interpreter -------------------------------------------------------------------
const STABLE_FRAMES = 4;   // ≈ 130 ms bei 30 Frames/s
const MIN_LEVEL = 0.05;

export class HumInterpreter {
  constructor(ctl) {
    this.ctl = ctl;
    this.cand = null; this.count = 0; this.lastEmitted = null;
    this.intensity = null; this.cutNorm = null; this.voiced = false;
  }
  feed(f0, level) {
    const eng = this.ctl.engine, m = this.ctl.humMapping;
    this.voiced = f0 > 60 && level >= MIN_LEVEL;
    if (!this.voiced) { this.cand = null; this.count = 0; this.lastEmitted = null; return; }
    const midi = 69 + 12 * Math.log2(f0 / 440);

    if (m.intensity) {                                   // Lautstärke → Intensität
      const target = Math.min(1, 0.25 + level * 1.2);
      this.intensity = this.intensity === null ? target : this.intensity + 0.2 * (target - this.intensity);
      eng.setIntensity(this.intensity);
    }
    if (m.filter) {                                      // Tonhöhe → Filter
      const t = Math.min(1, Math.max(0, (midi - 45) / 24));
      this.cutNorm = this.cutNorm === null ? t : this.cutNorm + 0.25 * (t - this.cutNorm);
      eng.setCutoff(CUTOFF_MIN * (CUTOFF_MAX / CUTOFF_MIN) ** (0.15 + 0.8 * this.cutNorm));
    }
    if (m.record) {                                      // stabiler Ton → in den Loop singen
      const cand = Math.round(midi);
      if (cand === this.cand) this.count++; else { this.cand = cand; this.count = 1; }
      if (this.count >= STABLE_FRAMES && cand !== this.lastEmitted) {
        this.lastEmitted = cand;
        this.ctl.execute({ cmd: 'record_note', midi: cand });
      }
    }
  }
}
