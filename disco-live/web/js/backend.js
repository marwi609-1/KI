// Zwei austauschbare Backends für dieselbe Oberfläche:
//   WsBackend    – Python-Server (server.py) macht den Ton, Browser zeigt Visuals
//   LocalBackend – alles im Browser (WebAudio), läuft ohne Server, z. B. auf dem iPad
//
// Gemeinsame Schnittstelle: start(), frame(), command(cmd, args), text(str), hum(f0, level)
import { WebDisco } from './local/engine.js';
import { Controller, HumInterpreter } from './local/control.js';

export class WsBackend {
  constructor({ onState, onEvent, onStatus }) {
    Object.assign(this, { onState, onEvent, onStatus });
    this.latest = null;
    this.kind = 'server';
  }
  async start() { this.#connect(); }
  #connect() {
    const ws = (this.ws = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/ws`));
    ws.onopen = () => this.onStatus('verbunden (Server)');
    ws.onclose = () => { this.onStatus('getrennt – verbinde neu …'); setTimeout(() => this.#connect(), 1000); };
    ws.onmessage = (e) => {
      const m = JSON.parse(e.data);
      if (m.type === 'frame') this.latest = m;
      else if (m.type === 'state') this.onState(m);
      else if (m.type === 'event') this.onEvent(m.text);
    };
  }
  #send(o) { if (this.ws?.readyState === 1) this.ws.send(JSON.stringify(o)); }
  frame() { return this.latest; }
  command(cmd, args = {}) { this.#send({ type: 'command', cmd, ...args }); }
  text(t) { this.#send({ type: 'text', text: t }); }
  hum(f0, level) { this.#send({ type: 'hum', f0, level }); }
}

export class LocalBackend {
  constructor({ onState, onEvent, onStatus }) {
    Object.assign(this, { onState, onEvent, onStatus });
    this.kind = 'local';
    this.engine = new WebDisco();
    this.ctl = new Controller(this.engine, onEvent);
    this.humInterp = new HumInterpreter(this.ctl);
  }
  async start() {                                   // muss in einer Nutzergeste aufgerufen werden
    await this.engine.start();
    this.onStatus('läuft im Browser');
    const push = () => this.onState({ type: 'state', audio: 'webaudio', hum_mapping: this.ctl.humMapping, ...this.engine.state() });
    push();
    setInterval(push, 250);
  }
  frame() { return this.engine.running ? { ...this.engine.analysis(), hum: this.humInterp.voiced } : null; }
  command(cmd, args = {}) { this.#report(this.ctl.execute({ cmd, ...args })); }
  text(t) { this.ctl.handleText(t).forEach((r) => this.#report(r)); }
  hum(f0, level) { this.humInterp.feed(f0, level); }
  #report(r) { if (!r.ok) this.onEvent('⚠ ' + r.message); }
}

/** Gibt es einen Python-Server unter dieser Adresse? (kurzer Check, sonst lokal.) */
export async function serverAvailable() {
  try {
    const r = await fetch('state', { signal: AbortSignal.timeout(1500) });
    return r.ok && (await r.json()).bpm !== undefined;
  } catch { return false; }
}
