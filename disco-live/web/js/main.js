// Verdrahtung: WebSocket ↔ Visuals ↔ Mikrofon ↔ Bedienelemente.
import { Visuals } from './visuals.js';
import { PitchTracker } from './pitch.js';

const $ = (id) => document.getElementById(id);
const visuals = new Visuals($('scene'));
window.disco = { visuals };   // für Debugging in der Konsole

let frame = null, ws = null;

// ---- WebSocket (mit Auto-Reconnect) ------------------------------------------------------
function connect() {
  ws = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/ws`);
  ws.onopen = () => setStatus('verbunden');
  ws.onclose = () => { setStatus('getrennt – verbinde neu …'); setTimeout(connect, 1000); };
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    if (m.type === 'frame') frame = m;
    else if (m.type === 'state') renderState(m);
    else if (m.type === 'event') log(m.text);
  };
}
const send = (obj) => ws?.readyState === 1 && ws.send(JSON.stringify(obj));
const command = (cmd, args = {}) => send({ type: 'command', cmd, ...args });
const setStatus = (t) => ($('status').textContent = t);

function log(text) {
  const li = document.createElement('li');
  li.textContent = text;
  $('log').prepend(li);
  while ($('log').children.length > 8) $('log').lastChild.remove();
}

// ---- Zustand anzeigen -------------------------------------------------------------------
const NOTE = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
const grid = $('grid');
for (let i = 0; i < 16; i++) grid.append(Object.assign(document.createElement('div'), { className: 'cell' }));

function renderState(s) {
  $('audio-mode').textContent = s.audio === 'sounddevice' ? '🔊 Ton aktiv' : '🔇 stumm (kein Audiogerät)';
  $('scale').textContent = `${s.root} ${s.scale}`;
  setSlider('bpm', s.bpm, `${s.bpm.toFixed(0)} BPM`);
  setSlider('intensity', s.intensity, s.intensity.toFixed(2));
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

// ---- Bedienelemente ---------------------------------------------------------------------
$('bpm').oninput = (e) => command('set_tempo', { bpm: +e.target.value });
$('intensity').oninput = (e) => command('set_intensity', { value: +e.target.value });
$('filter').oninput = (e) => command('set_filter', { value: +e.target.value });
$('clear').onclick = () => command('clear_melody');
$('text-form').onsubmit = (e) => {
  e.preventDefault();
  const t = $('text').value.trim();
  if (t) send({ type: 'text', text: t });
  $('text').value = '';
};

// Mikrofon: erst nach Klick (Browser verlangt eine Nutzergeste)
const tracker = new PitchTracker((f0, level) => {
  send({ type: 'hum', f0, level });
  $('mic-meter').style.width = `${level * 100}%`;
  $('mic-note').textContent = f0 ? `${f0.toFixed(0)} Hz · ${NOTE[Math.round(69 + 12 * Math.log2(f0 / 440)) % 12]}` : '–';
});
$('mic').onclick = async () => {
  if (tracker.running) { tracker.stop(); $('mic').textContent = '🎤 Mikro starten'; return; }
  try {
    await tracker.start();
    $('mic').textContent = '⏹ Mikro stoppen';
  } catch (err) {
    log(`⚠ Mikrofon: ${err.message}`);
  }
};
$('hide').onclick = () => $('ui').classList.toggle('hidden');

// ---- Render-Schleife --------------------------------------------------------------------
let last = performance.now();
(function loop(now) {
  visuals.update(frame, Math.min((now - last) / 1000, 0.1));
  last = now;
  requestAnimationFrame(loop);
})(last);

// Highlight für aktuellen Schritt (separat, billig)
setInterval(() => {
  if (!frame) return;
  [...grid.children].forEach((c, i) => c.classList.toggle('now', i === frame.step));
}, 40);

connect();
