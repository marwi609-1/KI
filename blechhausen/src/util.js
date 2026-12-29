// Kleine Helfer. Alle Skripte sind klassische Skripte mit gemeinsamem Namensraum,
// damit das Spiel auch per Doppelklick (file://) läuft.
'use strict';
const TAU = Math.PI * 2;
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
const lerp = (a, b, t) => a + (b - a) * t;
const damp = (a, b, k, dt) => lerp(a, b, 1 - Math.exp(-k * dt));
const angDiff = (a, b) => { let d = (a - b) % TAU; if (d > Math.PI) d -= TAU; if (d < -Math.PI) d += TAU; return d; };
const euro = n => Math.round(n).toLocaleString('de-DE') + ' €';
const $ = id => document.getElementById(id);

function makeRng(seed) {
  return () => {
    seed = (seed + 0x6D2B79F5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// Sammelt viele Einzelteile in einer Geometrie mit Farben je Ecke: wenige Draw Calls.
class Batch {
  constructor() { this.p = []; this.n = []; this.u = []; this.c = []; }

  geo(g, matrix, color) {
    const q = g.index ? g.toNonIndexed() : g;
    const P = q.attributes.position, N = q.attributes.normal, U = q.attributes.uv;
    const v = new THREE.Vector3(), nm = new THREE.Matrix3().getNormalMatrix(matrix), c = new THREE.Color(color);
    for (let i = 0; i < P.count; i++) {
      v.fromBufferAttribute(P, i).applyMatrix4(matrix); this.p.push(v.x, v.y, v.z);
      v.fromBufferAttribute(N, i).applyMatrix3(nm).normalize(); this.n.push(v.x, v.y, v.z);
      this.u.push(U ? U.getX(i) : 0, U ? U.getY(i) : 0);
      this.c.push(c.r, c.g, c.b);
    }
    return this;
  }

  at(g, x, y, z, color, rx = 0, ry = 0, rz = 0, sx = 1, sy = sx, sz = sx) {
    const m = new THREE.Matrix4().compose(
      new THREE.Vector3(x, y, z),
      new THREE.Quaternion().setFromEuler(new THREE.Euler(rx, ry, rz, 'YXZ')),
      new THREE.Vector3(sx, sy, sz));
    return this.geo(g, m, color);
  }

  // Quader, y ist die Unterkante
  box(x, y, z, w, h, d, color, ry = 0, rx = 0, rz = 0) {
    return this.at(Batch.unit, x, y + h / 2, z, color, rx, ry, rz, w, h, d);
  }

  quad(a, b, c, d, color, uv = [0, 0, 1, 0, 1, 1, 0, 1]) {
    // Normale aus den Diagonalen, damit auch Vierecke mit zusammenfallenden Ecken stimmen
    const A = new THREE.Vector3(...a), B = new THREE.Vector3(...b), C = new THREE.Vector3(...c), D = new THREE.Vector3(...d);
    const n = C.sub(A).cross(D.sub(B)).normalize(), col = new THREE.Color(color);
    for (const [pt, k] of [[a, 0], [b, 1], [c, 2], [a, 0], [c, 2], [d, 3]]) {
      this.p.push(...pt); this.n.push(n.x, n.y, n.z); this.u.push(uv[k * 2], uv[k * 2 + 1]); this.c.push(col.r, col.g, col.b);
    }
    return this;
  }

  flat(x0, z0, x1, z1, y, color) {
    return this.quad([x0, y, z1], [x1, y, z1], [x1, y, z0], [x0, y, z0], color);
  }

  // Hausfassade: vier Wände mit ganzzahliger Fensterzahl, damit an den Ecken nichts abgeschnitten wird
  facade(x, y, z, w, h, d, color, cw = 3.2, ch = 3.4, tile = 8) {
    const X = w / 2, Z = d / 2, t = y + h;
    const v0 = Math.floor(Math.abs(x * 7 + z * 3)) % tile / tile, u0 = Math.floor(Math.abs(x * 3 + z * 5)) % tile / tile;
    const V = v0 + Math.max(1, Math.round(h / ch)) / tile;
    const uv = len => { const U = u0 + Math.max(1, Math.round(len / cw)) / tile; return [u0, v0, U, v0, U, V, u0, V]; };
    this.quad([x - X, y, z + Z], [x + X, y, z + Z], [x + X, t, z + Z], [x - X, t, z + Z], color, uv(w));
    this.quad([x + X, y, z - Z], [x - X, y, z - Z], [x - X, t, z - Z], [x + X, t, z - Z], color, uv(w));
    this.quad([x + X, y, z + Z], [x + X, y, z - Z], [x + X, t, z - Z], [x + X, t, z + Z], color, uv(d));
    this.quad([x - X, y, z - Z], [x - X, y, z + Z], [x - X, t, z + Z], [x - X, t, z - Z], color, uv(d));
    return this;
  }

  // Satteldach, First entlang x oder z
  gable(x, y, z, w, h, d, color, alongX, wall = '#f3ead8') {
    const X = w / 2, Z = d / 2, t = y + h;
    if (alongX) {
      this.quad([x - X, y, z + Z], [x + X, y, z + Z], [x + X, t, z], [x - X, t, z], color);
      this.quad([x + X, y, z - Z], [x - X, y, z - Z], [x - X, t, z], [x + X, t, z], color);
      const i = X - 0.35;
      this.quad([x + i, y, z + Z], [x + i, y, z - Z], [x + i, t, z], [x + i, t, z], wall);
      this.quad([x - i, y, z - Z], [x - i, y, z + Z], [x - i, t, z], [x - i, t, z], wall);
    } else {
      this.quad([x + X, y, z + Z], [x + X, y, z - Z], [x, t, z - Z], [x, t, z + Z], color);
      this.quad([x - X, y, z - Z], [x - X, y, z + Z], [x, t, z + Z], [x, t, z - Z], color);
      const i = Z - 0.35;
      this.quad([x - X, y, z + i], [x + X, y, z + i], [x, t, z + i], [x, t, z + i], wall);
      this.quad([x + X, y, z - i], [x - X, y, z - i], [x, t, z - i], [x, t, z - i], wall);
    }
    return this;
  }

  build() {
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.Float32BufferAttribute(this.p, 3));
    g.setAttribute('normal', new THREE.Float32BufferAttribute(this.n, 3));
    g.setAttribute('uv', new THREE.Float32BufferAttribute(this.u, 2));
    g.setAttribute('color', new THREE.Float32BufferAttribute(this.c, 3));
    return g;
  }
}
Batch.unit = new THREE.BoxGeometry(1, 1, 1);

function canvasTex(w, h, draw) {
  const c = document.createElement('canvas'); c.width = w; c.height = h;
  draw(c.getContext('2d'), w, h);
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 4;
  return t;
}
