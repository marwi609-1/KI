// Mikrofon → Grundfrequenz (YIN) + Pegel. Läuft komplett im Browser;
// nur {f0, level} gehen an den Server, kein Rohaudio.
//
// YIN: de Cheveigné & Kawahara (2002) – robust für Stimme/Summen, wenig Oktavfehler.

const BUF = 2048;                 // Analysefenster (≈ 43 ms bei 48 kHz)
const F_MIN = 70, F_MAX = 800;    // Suchbereich in Hz (Bass-Stimme … hoher Sopran)
const THRESHOLD = 0.15;           // YIN-Schwelle: kleiner = strenger
const FRAME_MS = 33;              // ≈ 30 Meldungen pro Sekunde

/** Wartet höchstens `ms` auf p; bei Ablauf: Fehler mit `msg` (oder, bei msg = null, stilles Weitermachen). */
function withTimeout(p, ms, msg) {
  let t;
  const timeout = new Promise((resolve, reject) => {
    t = setTimeout(() => (msg === null ? resolve() : reject(new Error(msg))), ms);
  });
  return Promise.race([p, timeout]).finally(() => clearTimeout(t));
}

export class PitchTracker {
  /** @param {(f0:number, level:number, info:{rms:number, state:string})=>void} onFrame  f0 = 0 → kein Ton erkannt */
  constructor(onFrame, { getContext = null, onStep = () => {} } = {}) {
    this.onFrame = onFrame;
    this.getContext = getContext;   // liefert einen schon laufenden AudioContext (iOS: besser nur einen benutzen)
    this.onStep = onStep;           // Fortschrittsmeldungen für die Oberfläche
    this.running = false;
    this.zeroSince = null;       // seit wann liefert das Mikro exakt 0?
    this.zeroWarned = false;
    this.gainValue = 4;          // Software-Verstärkung vor der Analyse (Regler in der UI)
  }

  /** Mikro-Verstärkung ändern (1 … 30). */
  setGain(v) {
    this.gainValue = v;
    if (this.gain) this.gain.gain.value = v;
  }

  async start() {
    // Wichtig: Browser-Verarbeitung aus – sie würde Summen als "Rauschen" wegfiltern
    // und die Tonhöhe verfälschen.
    //
    // iOS/Safari: Den AudioContext SOFORT in der Nutzergeste anlegen und fortsetzen, also vor
    // dem await. Wird er erst nach dem Mikrofon-Dialog erzeugt, bleibt er "suspended" und der
    // Analyser sieht nur Stille.
    if (!navigator.mediaDevices?.getUserMedia) {
      throw new Error('Dieser Browser/Kontext bietet kein Mikrofon (https nötig, nicht eingebettet)');
    }
    this.ownsContext = false;
    this.ctx = this.getContext?.() ?? null;
    if (!this.ctx) { this.ctx = new (window.AudioContext || window.webkitAudioContext)(); this.ownsContext = true; }
    this.onStep('1/3 Audio wird gestartet …');
    const resumed = this.ctx.resume();
    this.onStep('2/3 Mikrofon-Erlaubnis wird angefragt … (Dialog bestätigen)');
    const stream = await withTimeout(navigator.mediaDevices.getUserMedia({
      audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false },
    }), 30000, 'Keine Antwort auf die Mikrofon-Anfrage nach 30 s');
    // resume() hängt auf manchen iOS-Versionen ewig – nicht darauf warten, nur versuchen
    await withTimeout(resumed, 3000, null).catch(() => {});
    if (this.ctx.state !== 'running') await withTimeout(this.ctx.resume(), 3000, null).catch(() => {});
    const track = stream.getAudioTracks()[0];
    this.track = track;
    const desc = () => `${track?.readyState ?? '?'}${track?.muted ? ', stumm geschaltet' : ''}${track?.enabled === false ? ', deaktiviert' : ''}`;
    this.onStep(`3/3 Mikro verbunden (Audio: ${this.ctx.state}, ${this.ctx.sampleRate} Hz, Spur: ${desc()}, „${track?.label || 'ohne Namen'}“)`);
    if (track) {
      track.onmute = () => this.onStep(`⚠ Mikro-Spur wurde stumm geschaltet (${desc()}) – anderes Programm oder iOS blockiert es`);
      track.onunmute = () => this.onStep('Mikro-Spur ist wieder aktiv');
      track.onended = () => this.onStep('⚠ Mikro-Spur wurde beendet');
    }
    const src = this.ctx.createMediaStreamSource(stream);
    // Verstärkung: Mikrofone ohne Auto-Gain liefern beim Summen oft sehr kleine Pegel
    this.gain = this.ctx.createGain();
    this.gain.gain.value = this.gainValue;
    this.analyser = this.ctx.createAnalyser();
    this.analyser.fftSize = BUF;
    src.connect(this.gain).connect(this.analyser);
    // Safari/WebKit verarbeitet einen AnalyserNode nur, wenn sein Zweig bis zum Ausgang reicht –
    // sonst liefert er ausschließlich Nullen. Deshalb eine STUMME Verbindung (Verstärkung 0)
    // zum Ausgang: kein Echo, aber der Zweig wird "gezogen".
    this.sink = this.ctx.createGain();
    this.sink.gain.value = 0;
    this.analyser.connect(this.sink).connect(this.ctx.destination);
    this.buf = new Float32Array(BUF);
    this.stream = stream;
    this.running = true;
    this.timer = setInterval(() => this.tick(), FRAME_MS);
  }

  stop() {
    clearInterval(this.timer);
    this.stream?.getTracks().forEach((t) => t.stop());
    this.gain?.disconnect();
    this.analyser?.disconnect();
    this.sink?.disconnect();
    if (this.ownsContext) this.ctx?.close();
    this.running = false;
  }

  tick() {
    this.analyser.getFloatTimeDomainData(this.buf);
    let sum = 0;
    for (const v of this.buf) sum += v * v;
    const rms = Math.sqrt(sum / this.buf.length);
    const level = Math.min(1, rms * 6);     // grob auf 0..1 skaliert
    // Wächter: exakt 0 über ~3 s = das Gerät liefert digitale Stille (nicht nur "leise")
    if (rms === 0) {
      this.zeroSince ??= performance.now();
      if (!this.zeroWarned && performance.now() - this.zeroSince > 3000) {
        this.zeroWarned = true;
        this.onStep(`⚠ Mikro liefert nur Stille (Spur: ${this.track?.readyState ?? '?'}${this.track?.muted ? ', stumm geschaltet' : ''}). `
          + 'Prüfe: Safari-Mikrofonerlaubnis, anderes Programm mit Mikro, Kopfhörer-Mikro, Seite neu laden.');
      }
    } else { this.zeroSince = null; this.zeroWarned = false; }
    const f0 = level > 0.04 ? yin(this.buf, this.ctx.sampleRate) : 0;
    this.onFrame(f0, level, { rms, state: this.ctx.state });
  }
}

/** Gibt die Grundfrequenz in Hz zurück oder 0, wenn kein klarer Ton vorliegt. */
export function yin(x, sr) {
  const half = x.length >> 1;
  const tauMin = Math.floor(sr / F_MAX);
  const tauMax = Math.min(half - 1, Math.floor(sr / F_MIN));
  const d = new Float32Array(tauMax + 1);

  // 1) Differenzfunktion
  for (let tau = 1; tau <= tauMax; tau++) {
    let s = 0;
    for (let i = 0; i < half; i++) {
      const diff = x[i] - x[i + tau];
      s += diff * diff;
    }
    d[tau] = s;
  }
  // 2) kumulativ gemittelte normierte Differenz
  let run = 0;
  d[0] = 1;
  for (let tau = 1; tau <= tauMax; tau++) {
    run += d[tau];
    d[tau] = run ? (d[tau] * tau) / run : 1;
  }
  // 3) erstes Tal unter der Schwelle
  let tau = -1;
  for (let t = tauMin; t <= tauMax; t++) {
    if (d[t] < THRESHOLD) {
      while (t + 1 <= tauMax && d[t + 1] < d[t]) t++;
      tau = t;
      break;
    }
  }
  if (tau < 0) return 0;
  // 4) parabolische Interpolation für Sub-Sample-Genauigkeit
  const a = d[tau - 1] ?? d[tau], b = d[tau], c = d[tau + 1] ?? d[tau];
  const denom = a + c - 2 * b;
  const shift = denom ? (a - c) / (2 * denom) : 0;
  return sr / (tau + shift);
}
