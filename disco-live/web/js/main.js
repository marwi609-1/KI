// Verdrahtung: Backend (Server oder lokal) ↔ Visuals ↔ Mikrofon ↔ Bedienelemente.
import { Visuals } from './visuals.js';
import { PitchTracker } from './pitch.js';
import { WsBackend, LocalBackend, serverAvailable } from './backend.js';

const $ = (id) => document.getElementById(id);
const BUILD = 'mic-diag-3';     // zeigt in der UI, welche Fassung wirklich geladen ist (Cache-Kontrolle)
// Auf dem iPad gibt es keine Konsole: JavaScript-Fehler im Log der Seite anzeigen
addEventListener('error', (e) => log(`⚠ Fehler: ${e.message}`));
addEventListener('unhandledrejection', (e) => log(`⚠ Fehler: ${e.reason?.message ?? e.reason}`));
const visuals = new Visuals($('scene'));

const setStatus = (t) => ($('status').textContent = `${t} · ${BUILD}`);
function log(text) {
  const li = document.createElement('li');
  li.textContent = text;
  $('log').prepend(li);
  while ($('log').children.length > 8) $('log').lastChild.remove();
}

// ---- Zustand anzeigen -------------------------------------------------------------------
const NOTE = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
const AUDIO_LABEL = { sounddevice: '🔊 Ton (Python)', webaudio: '🔊 Ton (Browser)', silent: '🔇 stumm (kein Audiogerät)' };
const grid = $('grid');
for (let i = 0; i < 16; i++) grid.append(Object.assign(document.createElement('div'), { className: 'cell' }));

function renderState(s) {
  $('audio-mode').textContent = AUDIO_LABEL[s.audio] ?? s.audio;
  $('scale').textContent = `${s.root} ${s.scale}`;
  setSlider('bpm', s.bpm, `${s.bpm.toFixed(0)} BPM`);
  setSlider('intensity', s.intensity, s.intensity.toFixed(2));
  setSlider('bass', s.bass, s.bass.toFixed(2));
  setSlider('filter', Math.log(s.cutoff_hz / 120) / Math.log(100), `${s.cutoff_hz.toFixed(0)} Hz`);
  s.melody.forEach((m, i) => {
    grid.children[i].textContent = m == null ? '' : NOTE[m % 12];
    grid.children[i].classList.toggle('on', m != null);
  });
}
function setSlider(id, v, label) {
  const el = $(id);
  if (document.activeElement !== el) el.value = v;       // nicht stören, während man zieht
  $(`${id}-val`).textContent = label;
}

// ---- Backend wählen: ?local / ?server erzwingen, sonst automatisch -------------------------
const params = new URLSearchParams(location.search);
const useServer = params.has('server') || (!params.has('local') && (await serverAvailable()));
const backend = new (useServer ? WsBackend : LocalBackend)({ onState: renderState, onEvent: log, onStatus: setStatus });
window.disco = { visuals, backend };                      // für Debugging in der Konsole

if (useServer) {
  backend.start();
} else {
  // Browser-Audio braucht eine Nutzergeste (iOS/Safari): erst nach Tipp starten
  setStatus('bereit');
  $('start').hidden = false;
  $('go').onclick = async () => {
    try { await backend.start(); $('start').hidden = true; } catch (e) { log(`⚠ Audio: ${e.message}`); }
  };
}

// ---- Bedienelemente ---------------------------------------------------------------------
$('bpm').oninput = (e) => backend.command('set_tempo', { bpm: +e.target.value });
$('intensity').oninput = (e) => backend.command('set_intensity', { value: +e.target.value });
$('filter').oninput = (e) => backend.command('set_filter', { value: +e.target.value });
$('bass').oninput = (e) => backend.command('set_bass', { value: +e.target.value });
$('clear').onclick = () => backend.command('clear_melody');
$('text-form').onsubmit = (e) => {
  e.preventDefault();
  const t = $('text').value.trim();
  if (t) backend.text(t);
  $('text').value = '';
};

// Mikrofon: erst nach Klick (Browser verlangt eine Nutzergeste)
const tracker = new PitchTracker(onHumFrame, {
  getContext: () => backend.engine?.ctx ?? null,        // Browser-Modus: Kontext der Musik mitbenutzen
  onStep: (t) => { $('mic-note').textContent = t; log(t); },
});
function onHumFrame(f0, level, info) {
  backend.hum(f0, level);
  $('mic-meter').style.width = `${level * 100}%`;
  // Anzeige zeigt, was das Mikro wirklich liefert – hilft bei der Fehlersuche
  $('mic-note').textContent =
    info.state !== 'running' ? `⚠ Audio ${info.state} – Mikro-Knopf erneut tippen`
    : f0 ? `${f0.toFixed(0)} Hz · ${NOTE[Math.round(69 + 12 * Math.log2(f0 / 440)) % 12]}`
    : level < 0.05 ? `zu leise (Pegel ${(level * 100).toFixed(0)} %) – Mikro-Pegel erhöhen`
    : `kein klarer Ton (Pegel ${(level * 100).toFixed(0)} %)`;
}
$('mic-gain').oninput = (e) => { tracker.setGain(+e.target.value); $('mic-gain-val').textContent = `${e.target.value}×`; };
$('mic').onclick = async () => {
  if (tracker.running) { tracker.stop(); $('mic').textContent = '🎤 Mikro starten'; return; }
  try {
    await tracker.start();
    $('mic').textContent = '⏹ Mikro stoppen';
  } catch (err) {
    const framed = window.self !== window.top;
    log(err.name === 'NotAllowedError' || err.name === 'SecurityError'
      ? (framed
        ? '⚠ Mikrofon gesperrt: Diese Seite läuft eingebettet (z. B. als Artifact). Öffne sie direkt über ihre eigene https-Adresse.'
        : '⚠ Mikrofon nicht erlaubt: In den Browser-/Safari-Einstellungen für diese Seite freigeben und neu laden.')
      : `⚠ Mikrofon: ${err.message}`);
  }
};
$('hide').onclick = () => $('ui').classList.toggle('hidden');

// ---- Render-Schleife --------------------------------------------------------------------
let last = performance.now(), frame = null;
(function loop(now) {
  frame = backend.frame();
  visuals.update(frame, Math.min((now - last) / 1000, 0.1));
  last = now;
  requestAnimationFrame(loop);
})(last);

// Highlight für aktuellen Schritt (separat, billig)
setInterval(() => {
  if (!frame) return;
  [...grid.children].forEach((c, i) => c.classList.toggle('now', i === frame.step));
}, 40);
