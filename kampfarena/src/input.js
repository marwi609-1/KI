// Steuerung aus der Ego-Sicht. Links ein schwebender Lauf-Stick. Rechts: Feuer-Stick halten und
// ziehen = schießen und zielen, daneben wischen = nur umschauen. Jeder Finger wird einzeln verfolgt.
// Am Rechner: WASD, Maus, Leertaste, Tasten 1-4, Zielfernrohr mit rechter Maustaste oder F.
import { SLOTS } from './balance.js';
import { clamp } from './geometry.js';

const DEAD_ZONE = 0.14;
const MAX_PITCH = 1.1;
export const LOOK_SPEEDS = { langsam: 0.0042, mittel: 0.0062, schnell: 0.0088 }; // Rad je Pixel

export class Input {
  constructor(surface, { move, fire }) {
    this.surface = surface;
    this.el = { move, fire, moveKnob: move.firstElementChild, fireKnob: fire.firstElementChild };
    this.mode = matchMedia('(pointer: coarse)').matches ? 'touch' : 'mouse';
    this.look = 'mittel';
    this.friction = 1; // main.js bremst den Blick etwas, wenn KOBOLT im Fadenkreuz ist
    this.yaw = 0;
    this.pitch = -0.03;
    this.slot = null;
    this.jump = false;
    this.scope = false; // Zielfernrohr, an und aus per Antippen (main.js entscheidet, ob die Waffe eins hat)
    this.keys = new Set();
    this.move = { id: null, x: 0, y: 0, dx: 0, dy: 0 };
    this.looks = new Map(); // Finger auf der rechten Seite: id -> { x, y, fire }
    this.mouseFire = false;
    this.layout();

    surface.addEventListener('pointerdown', (e) => this.down(e));
    surface.addEventListener('pointermove', (e) => this.moved(e));
    for (const type of ['pointerup', 'pointercancel', 'lostpointercapture']) surface.addEventListener(type, (e) => this.up(e, type));
    addEventListener('keydown', (e) => {
      if (e.repeat) return;
      this.keys.add(e.code);
      const n = ['Digit1', 'Digit2', 'Digit3', 'Digit4'].indexOf(e.code);
      if (n >= 0) this.slot = SLOTS[n];
      if (e.code === 'KeyF') this.onScope?.();
      if (e.code === 'Space') { this.jump = true; e.preventDefault(); }
      if (/^(Key[WASD]|Arrow)/.test(e.code)) this.setMode('mouse');
    });
    addEventListener('keyup', (e) => this.keys.delete(e.code));
    addEventListener('blur', () => this.release());
  }

  setMode(mode) { if (this.mode !== mode) { this.mode = mode; this.onMode?.(mode); } }

  layout() {
    const w = innerWidth, h = innerHeight;
    this.radius = clamp(Math.min(w, h) * 0.1, 42, 76);
    this.moveHome = { x: this.radius * 2.1, y: h - this.radius * 1.95 };
    this.fireHome = { x: w - this.radius * 1.5 - clamp(h * 0.134, 58, 104) - 34, y: h - this.radius * 1.95 };
    this.show(this.el.move, this.el.moveKnob, this.moveHome, 0, 0);
    this.show(this.el.fire, this.el.fireKnob, this.fireHome, 0, 0);
    document.documentElement.style.setProperty('--stick', `${this.radius}px`);
  }

  show(base, knob, at, dx, dy) {
    base.style.transform = `translate(${at.x - this.radius}px, ${at.y - this.radius}px)`;
    knob.style.transform = `translate(${dx * this.radius * 0.8}px, ${dy * this.radius * 0.8}px)`;
  }

  face(yaw) { this.yaw = yaw; this.pitch = -0.03; }

  turn(dx, dy) {
    const k = LOOK_SPEEDS[this.look] * this.friction * (this.mode === 'mouse' ? 0.4 : 1);
    this.yaw += dx * k;
    this.pitch = clamp(this.pitch - dy * k * 0.8, -MAX_PITCH, MAX_PITCH);
  }

  down(e) {
    e.preventDefault();
    if (e.pointerType === 'mouse') {
      this.setMode('mouse');
      if (e.button === 2) { this.onScope?.(); return; }
      this.mouseFire = true;
      // Maus einfangen; klappt das nicht (z. B. in einer Vorschau), geht Ziehen genauso.
      if (!document.pointerLockElement) { try { this.surface.requestPointerLock?.()?.catch?.(() => {}); } catch { /* egal */ } }
      return;
    }
    this.setMode('touch');
    if (e.clientX < innerWidth * 0.45) {
      if (this.move.id !== null) return;
      this.move = { id: e.pointerId, x: e.clientX, y: e.clientY, dx: 0, dy: 0 };
      this.show(this.el.move, this.el.moveKnob, this.move, 0, 0);
    } else {
      const fire = Math.hypot(e.clientX - this.fireHome.x, e.clientY - this.fireHome.y) < this.radius * 1.35;
      this.looks.set(e.pointerId, { x: e.clientX, y: e.clientY, sx: e.clientX, sy: e.clientY, fire });
    }
    try { this.surface.setPointerCapture(e.pointerId); } catch { /* Finger ist schon wieder weg */ }
  }

  moved(e) {
    if (e.pointerType === 'mouse') {
      if (document.pointerLockElement || e.buttons) this.turn(e.movementX, e.movementY);
      return;
    }
    if (this.move.id === e.pointerId) {
      const s = this.move, R = this.radius;
      let dx = e.clientX - s.x, dy = e.clientY - s.y;
      const d = Math.hypot(dx, dy), limit = R * 1.15;
      // Zieht der Daumen zu weit, wandert der Stick mit. So verliert man ihn nie.
      if (d > limit) { s.x += dx * (1 - limit / d); s.y += dy * (1 - limit / d); dx *= limit / d; dy *= limit / d; }
      const m = Math.max(R, Math.hypot(dx, dy));
      s.dx = dx / m; s.dy = dy / m;
      this.show(this.el.move, this.el.moveKnob, s, s.dx, s.dy);
      return;
    }
    const f = this.looks.get(e.pointerId);
    if (!f) return;
    this.turn(e.clientX - f.x, e.clientY - f.y);
    f.x = e.clientX; f.y = e.clientY;
    if (f.fire) {
      const dx = (f.x - f.sx) / this.radius, dy = (f.y - f.sy) / this.radius, m = Math.max(1, Math.hypot(dx, dy));
      this.show(this.el.fire, this.el.fireKnob, this.fireHome, dx / m, dy / m);
    }
  }

  up(e, type) {
    if (e.pointerType === 'mouse') { if (type === 'pointerup') this.mouseFire = false; return; }
    if (this.move.id === e.pointerId) this.stopMove();
    const f = this.looks.get(e.pointerId);
    if (!f) return;
    this.looks.delete(e.pointerId);
    // Vom System abgebrochen (z. B. Wischgeste): Bombe nicht versehentlich werfen.
    if (f.fire && type === 'pointercancel') this.cancelled = true;
    this.show(this.el.fire, this.el.fireKnob, this.fireHome, 0, 0);
  }

  stopMove() { this.move = { id: null, x: 0, y: 0, dx: 0, dy: 0 }; this.show(this.el.move, this.el.moveKnob, this.moveHome, 0, 0); }

  release() {
    this.keys.clear();
    this.mouseFire = this.jump = false;
    this.looks.clear();
    this.stopMove();
    this.show(this.el.fire, this.el.fireKnob, this.fireHome, 0, 0);
  }

  get firing() { return this.mode === 'touch' ? [...this.looks.values()].some((f) => f.fire) : this.mouseFire; }

  read() {
    let right = 0, forward = 0;
    if (this.mode === 'touch') {
      if (Math.hypot(this.move.dx, this.move.dy) > DEAD_ZONE) { right = this.move.dx; forward = -this.move.dy; }
    } else {
      const k = (...c) => (c.some((x) => this.keys.has(x)) ? 1 : 0);
      right = k('KeyD', 'ArrowRight') - k('KeyA', 'ArrowLeft');
      forward = k('KeyW', 'ArrowUp') - k('KeyS', 'ArrowDown');
    }
    const c = Math.cos(this.yaw), s = Math.sin(this.yaw);
    const out = {
      mx: c * forward - s * right, my: s * forward + c * right, ax: 0, ay: 0,
      yaw: this.yaw, pitch: this.pitch, aiming: this.firing, slot: this.slot, jump: this.jump, scope: this.scope, cancel: !!this.cancelled,
    };
    this.slot = null;
    this.jump = this.cancelled = false;
    return out;
  }
}
