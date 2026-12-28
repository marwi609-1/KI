// Kleine Geometrie-Helfer für Kreise, Rechtecke und Winkel.
export const TAU = Math.PI * 2;
export const clamp = (v, a, b) => (v < a ? a : v > b ? b : v);
export const dist = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);

export function angleDiff(from, to) {
  let d = (to - from) % TAU;
  if (d > Math.PI) d -= TAU;
  if (d < -Math.PI) d += TAU;
  return d;
}

export function turnToward(from, to, maxStep) {
  return from + clamp(angleDiff(from, to), -maxStep, maxStep);
}

export function circleHitsRect(x, y, r, b) {
  const dx = x - clamp(x, b.x, b.x + b.w);
  const dy = y - clamp(y, b.y, b.y + b.h);
  return dx * dx + dy * dy < r * r;
}

// Schiebt den Kreis aus dem Rechteck. Gibt true zurück, wenn es eine Berührung gab.
export function pushOutOfRect(c, r, b) {
  const nx = clamp(c.x, b.x, b.x + b.w);
  const ny = clamp(c.y, b.y, b.y + b.h);
  const dx = c.x - nx;
  const dy = c.y - ny;
  const d2 = dx * dx + dy * dy;
  if (d2 >= r * r) return false;
  if (d2 > 1e-6) {
    const d = Math.sqrt(d2);
    c.x = nx + (dx / d) * r;
    c.y = ny + (dy / d) * r;
    return true;
  }
  // Mittelpunkt liegt im Rechteck: zur nächsten Kante hinaus.
  const left = c.x - b.x, right = b.x + b.w - c.x, top = c.y - b.y, bottom = b.y + b.h - c.y;
  const m = Math.min(left, right, top, bottom);
  if (m === left) c.x = b.x - r;
  else if (m === right) c.x = b.x + b.w + r;
  else if (m === top) c.y = b.y - r;
  else c.y = b.y + b.h + r;
  return true;
}

// Trifft die Strecke a-b das um `pad` vergrößerte Rechteck? Liefert den Anteil 0..1 oder Infinity.
// Wird sehr oft aufgerufen (Sichtlinien), deshalb ohne Zwischenobjekte.
export function segmentRect(ax, ay, bx, by, b, pad = 0) {
  const x0 = b.x - pad, x1 = b.x + b.w + pad, y0 = b.y - pad, y1 = b.y + b.h + pad;
  if ((ax < x0 && bx < x0) || (ax > x1 && bx > x1) || (ay < y0 && by < y0) || (ay > y1 && by > y1)) return Infinity;
  const dx = bx - ax, dy = by - ay;
  let t0 = 0, t1 = 1;
  if (dx !== 0) {
    const a = (x0 - ax) / dx, c = (x1 - ax) / dx;
    t0 = Math.max(t0, Math.min(a, c));
    t1 = Math.min(t1, Math.max(a, c));
  }
  if (dy !== 0) {
    const a = (y0 - ay) / dy, c = (y1 - ay) / dy;
    t0 = Math.max(t0, Math.min(a, c));
    t1 = Math.min(t1, Math.max(a, c));
  }
  return t0 > t1 ? Infinity : t0;
}

// Oberkante eines Bauteils an einem Punkt. Rampen (`up`) steigen in ihre Richtung an.
export function topAt(c, x, y) {
  if (!c.up) return c.height;
  const f = c.up[1] === 'x' ? (clamp(x, c.x, c.x + c.w) - c.x) / c.w : (clamp(y, c.y, c.y + c.h) - c.y) / c.h;
  return c.height * (c.up[0] === '+' ? f : 1 - f);
}

// Wo stößt eine Strecke mit Höhe (az -> bz) an ein Bauteil? Anteil 0..1 oder Infinity, wenn sie darüber hinweggeht.
export function segmentBlock(ax, ay, az, bx, by, bz, c) {
  const enter = segmentRect(ax, ay, bx, by, c);
  if (enter === Infinity) return Infinity;
  const back = segmentRect(bx, by, ax, ay, c), leave = back === Infinity ? enter : 1 - back;
  // Abstand zur Oberkante ändert sich gleichmäßig: Beide Enden genügen.
  const gap = (t) => az + (bz - az) * t - topAt(c, ax + (bx - ax) * t, ay + (by - ay) * t);
  const g0 = gap(enter), g1 = gap(leave);
  if (g0 < 0) return enter;
  return g1 < 0 ? enter + ((leave - enter) * g0) / (g0 - g1) : Infinity;
}

// Reproduzierbarer Zufall (mulberry32), damit Tests und Balance-Läufe wiederholbar sind.
export function makeRandom(seed) {
  let a = seed >>> 0;
  const next = () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  next.range = (lo, hi) => lo + (hi - lo) * next();
  next.gauss = () => Math.sqrt(-2 * Math.log(1 - next())) * Math.cos(TAU * next());
  return next;
}
