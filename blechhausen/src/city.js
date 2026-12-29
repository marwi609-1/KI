// Die Stadt: Raster aus 9 × 9 Blöcken, Straßen dazwischen, Strand und Meer rundherum.
'use strict';
const P = 64, N = 9, RW = 16, BH = 24, EDGE = 296, WATER = 336, LIMIT = 347;
const road = i => (i - N / 2) * P;           // Mitte der Straße i (0..9)
const block = i => (i - (N - 1) / 2) * P;    // Mitte des Blocks i (0..8)

// T Hochhaus, M Wohnblock, H Häuser, P Park, L See, S Stuntpark, K Parkdeck, A Autohaus,
// Z Platz mit Brunnen, F Fußball, C Baustelle, G Tankstelle
const MAP = [
  'HHMMKMMHH',
  'HPMMMMMSH',
  'MMTTZTTMM',
  'MKTTTTTCM',
  'MMTZATTMF',
  'MGTTTTTMM',
  'MMPTLTTKM',
  'HSMMMMCPH',
  'HHMFMMMHH',
];

const city = {
  solids: [], grid: new Map(), props: [], trees: [], palms: [],
  bags: [], stars: [], bills: [], flyers: [], windowMats: [], shop: { x: 0, z: 17 },

  solid(x0, z0, x1, z1, top, ramp) {
    const s = { x0: Math.min(x0, x1), x1: Math.max(x0, x1), z0: Math.min(z0, z1), z1: Math.max(z0, z1), top, ramp, mark: 0 };
    this.solids.push(s);
    for (let i = Math.floor(s.x0 / 16); i <= Math.floor(s.x1 / 16); i++) for (let j = Math.floor(s.z0 / 16); j <= Math.floor(s.z1 / 16); j++) {
      const k = i * 1000 + j; if (!this.grid.has(k)) this.grid.set(k, []); this.grid.get(k).push(s);
    }
    return s;
  },

  // Oberkante eines Körpers an einer Stelle, bei Rampen abhängig von der Position
  heightOf(s, x, z) {
    if (!s.ramp) return s.top;
    const { dir, h0, h1 } = s.ramp;
    const t = dir === 0 ? (z - s.z0) / (s.z1 - s.z0) : dir === 1 ? (x - s.x0) / (s.x1 - s.x0) : dir === 2 ? (s.z1 - z) / (s.z1 - s.z0) : (s.x1 - x) / (s.x1 - s.x0);
    return lerp(h0, h1, clamp(t, 0, 1));
  },

  near(x, z) { return this.grid.get(Math.floor(x / 16) * 1000 + Math.floor(z / 16)) || []; },

  // Bodenhöhe unter einem Auto, das sich auf Höhe y befindet
  ground(x, z, y) {
    const d = Math.max(Math.abs(x), Math.abs(z));
    let h = d > WATER ? -(d - WATER) * .22 : 0;
    if (d < EDGE) {
      const fx = Math.abs(x - block(clamp(Math.round(x / P + 4), 0, 8))), fz = Math.abs(z - block(clamp(Math.round(z / P + 4), 0, 8)));
      if (fx < BH && fz < BH) h = .15;
    }
    for (const s of this.near(x, z)) {
      if (x < s.x0 || x > s.x1 || z < s.z0 || z > s.z1) continue;
      const t = this.heightOf(s, x, z);
      if (t > h && t <= y + (s.ramp ? 1.7 : 1.25)) h = t;
    }
    return h;
  },

  // Schiebt einen Kreis aus allen Wänden, liefert die Normale der tiefsten Berührung
  push(x, z, y, r) {
    let nx = 0, nz = 0, deep = 0;
    for (let i = -1; i <= 1; i++) for (let j = -1; j <= 1; j++) for (const s of this.near(x + i * 5, z + j * 5)) {
      const cx = clamp(x, s.x0, s.x1), cz = clamp(z, s.z0, s.z1);
      const dx = x - cx, dz = z - cz, d2 = dx * dx + dz * dz;
      if (d2 >= r * r) continue;
      if (this.heightOf(s, cx, cz) <= y + (s.ramp ? 2.1 : 1.3)) continue;
      let ox, oz, dep;
      if (d2 > 1e-6) { const d = Math.sqrt(d2); ox = dx / d; oz = dz / d; dep = r - d; } else {
        const a = x - s.x0, b = s.x1 - x, c = z - s.z0, e = s.z1 - z, m = Math.min(a, b, c, e);
        ox = m === a ? -1 : m === b ? 1 : 0; oz = ox ? 0 : m === c ? -1 : 1; dep = m + r;
      }
      x += ox * dep; z += oz * dep;
      if (dep > deep) { deep = dep; nx = ox; nz = oz; }
    }
    return deep ? { x, z, nx, nz } : null;
  },

  inside(x, z, y) { return this.near(x, z).some(s => x > s.x0 && x < s.x1 && z > s.z0 && z < s.z1 && this.heightOf(s, x, z) > y); },
  free(x, z, r = 1.5) { return !this.push(x, z, .2, r); },
};

function windowTextures(style, seed) {
  const R = makeRng(seed), S = 512, n = 8, c = S / n, lit = [];
  for (let i = 0; i < 64; i++) lit.push(R() < .42 ? ['#ffd98a', '#ffe9bd', '#ffc56b', '#cfe6ff'][Math.floor(R() * 4)] : null);
  const rect = style === 0 ? [3, 8, 58, 42] : style === 1 ? [16, 12, 32, 38] : [10, 14, 44, 32];
  const map = canvasTex(S, S, g => {
    g.fillStyle = '#fff'; g.fillRect(0, 0, S, S);
    for (let i = 0; i < n; i++) for (let j = 0; j < n; j++) {
      const x = i * c, y = j * c, [a, b, w, h] = rect;
      const gr = g.createLinearGradient(0, y + b, 0, y + b + h); gr.addColorStop(0, '#8fb4cc'); gr.addColorStop(1, '#3d5a70');
      g.fillStyle = gr; g.fillRect(x + a, y + b, w, h);
      g.fillStyle = 'rgba(255,255,255,.28)'; g.beginPath(); g.moveTo(x + a, y + b + h); g.lineTo(x + a, y + b + h * .4); g.lineTo(x + a + w * .5, y + b); g.lineTo(x + a + w * .75, y + b); g.fill();
      if (style === 0) { g.fillStyle = '#d9dde0'; g.fillRect(x + 31, y + b, 3, h); }
      if (style === 1) { g.fillStyle = '#fff'; g.fillRect(x + 30, y + b, 4, h); g.fillStyle = '#c9c2b6'; g.fillRect(x + a - 4, y + b + h, w + 8, 4); }
      if (style === 2) { g.fillStyle = '#b9b2a8'; g.fillRect(x + 6, y + 46, 52, 12); g.fillStyle = '#efeae2'; for (let q = 0; q < 9; q++) g.fillRect(x + 8 + q * 6, y + 48, 2, 9); }
    }
  });
  const em = canvasTex(S, S, g => {
    g.fillStyle = '#000'; g.fillRect(0, 0, S, S);
    for (let i = 0; i < 64; i++) if (lit[i]) { g.fillStyle = lit[i]; g.fillRect((i % 8) * c + rect[0], Math.floor(i / 8) * c + rect[1], rect[2], rect[3]); }
  });
  for (const t of [map, em]) t.wrapS = t.wrapT = THREE.RepeatWrapping;
  return { map, em };
}

function signTex(text, bg, fg) {
  return canvasTex(512, 128, (g, w, h) => {
    g.fillStyle = bg; g.fillRect(0, 0, w, h); g.fillStyle = fg; g.textAlign = 'center'; g.textBaseline = 'middle';
    let s = 84; do { g.font = `800 ${s}px Barlow, sans-serif`; s -= 4; } while (g.measureText(text).width > 480);
    g.fillText(text, w / 2, h / 2 + 5);
  });
}

function buildCity(scene) {
  const R = makeRng(77), pick = a => a[Math.floor(R() * a.length)];
  const lam = o => new THREE.MeshLambertMaterial(o);
  const plain = new Batch(), glass = new Batch(), glow = new Batch(), marks = new Batch();
  const fac = [0, 1, 2].map(i => {
    const t = windowTextures(i, 11 + i);
    const m = lam({ vertexColors: true, map: t.map, emissiveMap: t.em, emissive: '#ffffff', emissiveIntensity: 0 });
    city.windowMats.push(m); return { b: new Batch(), m };
  });
  const signs = [];
  const sign = (text, x, y, z, w, ry, bg, fg) => signs.push([text, x, y, z, w, ry, bg, fg]);
  const prop = (kind, x, z, ry = 0) => city.props.push({ kind, x, y: 0, z, ry, hx: x, hz: z, hry: ry, moving: false, down: 0 });
  const tree = (x, z, s = 1) => { city.trees.push([x, z, s * (.85 + R() * .4), R()]); city.solid(x - .3, z - .3, x + .3, z + .3, 5); };
  const hedge = (x0, z0, x1, z1) => plain.box((x0 + x1) / 2, .1, (z0 + z1) / 2, Math.max(.6, Math.abs(x1 - x0)), .75, Math.max(.6, Math.abs(z1 - z0)), '#4c8f3b');

  // Boden, Strand, Meer
  marks.flat(-EDGE, -EDGE, EDGE, EDGE, 0, '#5a5957');
  const sand = '#ecd29a', E = EDGE, W = WATER, O = W + 26;
  for (const [a, b, c, d] of [[-W, -W, W, -E], [-W, E, W, W], [-W, -E, -E, E], [E, -E, W, E]]) marks.flat(a, b, c, d, 0, sand);
  const deep = -5.7;
  marks.quad([-W, 0, W], [-O, deep, O], [O, deep, O], [W, 0, W], '#d9bd84'); marks.quad([W, 0, -W], [O, deep, -O], [-O, deep, -O], [-W, 0, -W], '#d9bd84');
  marks.quad([W, 0, W], [O, deep, O], [O, deep, -O], [W, 0, -W], '#d9bd84'); marks.quad([-W, 0, -W], [-O, deep, -O], [-O, deep, O], [-W, 0, W], '#d9bd84');

  // Fahrbahnmarkierung
  for (let i = 0; i <= N; i++) for (let j = 0; j < N; j++) {
    const c = road(i), m = block(j);
    for (let k = -20; k < 21; k += 5) {
      marks.flat(c - .1, m + k - 1.2, c + .1, m + k + 1.2, .012, '#f1f1ea'); marks.flat(m + k - 1.2, c - .1, m + k + 1.2, c + .1, .012, '#f1f1ea');
    }
    for (const q of [1, -1]) for (let k = -6; k <= 6; k += 1.7) if (i > 0 && i < N) {
      marks.flat(c + k - .42, m + q * 23 - 1.4, c + k + .42, m + q * 23 + 1.4, .014, '#f1f1ea');
      marks.flat(m + q * 23 - 1.4, c + k - .42, m + q * 23 + 1.4, c + k + .42, .014, '#f1f1ea');
    }
  }
  for (const s of [1, -1]) { marks.flat(-E, s * (E - .5), E, s * (E - .8), .012, '#f1f1ea'); marks.flat(s * (E - .5), -E, s * (E - .8), E, .012, '#f1f1ea'); }

  const ramp = (x0, z0, x1, z1, dir, h0, h1, c = '#f2b01e') => {
    city.solid(x0, z0, x1, z1, Math.max(h0, h1), { dir, h0, h1 });
    const s = city.solids.at(-1), h = (x, z) => city.heightOf(s, x, z), { x0: a, x1: b, z0: e, z1: f } = s, g = .1;
    plain.quad([a, h(a, f), f], [b, h(b, f), f], [b, h(b, e), e], [a, h(a, e), e], c);
    plain.quad([a, g, f], [b, g, f], [b, h(b, f), f], [a, h(a, f), f], '#8a8f94'); plain.quad([b, g, e], [a, g, e], [a, h(a, e), e], [b, h(b, e), e], '#8a8f94');
    plain.quad([b, g, f], [b, g, e], [b, h(b, e), e], [b, h(b, f), f], '#8a8f94'); plain.quad([a, g, e], [a, g, f], [a, h(a, f), f], [a, h(a, e), e], '#8a8f94');
    // Pfeilstreifen auf der Fahrfläche
    for (const t of [.25, .5, .75]) {
      const v = .02, x = dir % 2 ? lerp(a, b, t) : 0, z = dir % 2 ? 0 : lerp(e, f, t);
      if (dir % 2) plain.quad([x - .3, h(x - .3, 0) + v, f - .4], [x + .3, h(x + .3, 0) + v, f - .4], [x + .3, h(x + .3, 0) + v, e + .4], [x - .3, h(x - .3, 0) + v, e + .4], '#ffffff');
      else plain.quad([a + .4, h(0, z + .3) + v, z + .3], [b - .4, h(0, z + .3) + v, z + .3], [b - .4, h(0, z - .3) + v, z - .3], [a + .4, h(0, z - .3) + v, z - .3], '#ffffff');
    }
  };
  const house = (x, z, w, h, d, color, style, opt = {}) => {
    const base = .15;
    const f = fac[style].b;
    f.facade(x, base + 4, z, w, h - 4, d, color, style === 0 ? 2.6 : 3.2);
    plain.box(x, base, z, w - .1, 4, d - .1, opt.base || '#6d6a66');
    // Ladenzeile mit Schaufenstern und Markisen
    for (const [ax, az, len, ry] of [[0, d / 2, w, 0], [0, -d / 2, w, Math.PI], [w / 2, 0, d, Math.PI / 2], [-w / 2, 0, d, -Math.PI / 2]]) {
      const n = Math.max(1, Math.floor(len / 5)), step = len / n, cs = Math.cos(ry), sn = Math.sin(ry);
      for (let i = 0; i < n; i++) {
        const o = (i + .5) * step - len / 2, px = x + ax + o * cs, pz = z + az - o * sn;
        glass.box(px, base + .5, pz, step - 1, 2.4, .16, '#ffffff', ry);
        const c = pick(['#c8372d', '#2b7a78', '#e3a72f', '#31538f', '#7a3f73', '#e8e2d4']);
        plain.box(px + sn * .6, base + 2.95, pz + cs * .6, step - .7, .16, 1.3, c, ry, .28);
      }
    }
    plain.box(x, base + 3.9, z, w + .4, .35, d + .4, '#e9e4da');
    plain.box(x, base + h, z, w, .3, d, '#8c8a86'); // Dach
    for (const [a, b, c, e] of [[0, d / 2, w + .3, .4], [0, -d / 2, w + .3, .4], [w / 2, 0, .4, d + .3], [-w / 2, 0, .4, d + .3]]) plain.box(x + a, base + h, z + b, c, 1, e, '#d6d1c7');
    for (let i = 0; i < 2 + R() * 3; i++) plain.box(x + (R() - .5) * w * .6, base + h, z + (R() - .5) * d * .6, 1.5 + R() * 2, 1 + R() * 1.6, 1.5 + R() * 2, pick(['#a7abad', '#8b9196', '#c3c0b8']));
    if (opt.tank) { plain.at(new THREE.CylinderGeometry(1.8, 1.8, 3, 12), x, base + h + 3.6, z, '#8d5a3a'); plain.at(new THREE.ConeGeometry(2, 1.2, 12), x, base + h + 5.7, z, '#5d3a26'); for (const q of [1, -1]) for (const r of [1, -1]) plain.box(x + q, base + h, z + r, .2, 2.2, .2, '#5d3a26'); }
    city.solid(x - w / 2, z - d / 2, x + w / 2, z + d / 2, base + h + 1);
  };

  const TOWER = ['#dfe8ee', '#b9cbd6', '#e7d8c1', '#93a9b8', '#d3b79a', '#f0ede6', '#7f98a8'];
  const MIDS = ['#e8b98a', '#d98f6c', '#f0dcae', '#c9d5b5', '#e9a79a', '#f4efe2', '#b86b4f', '#a9c4cf', '#dfb34f'];
  const billboards = ['Pommes Paul', 'Schraube & Co', 'Eis Eis Baby', 'Reifen Rudi', 'Brumm FM 98,3', 'Limo Lilli', 'Hupkonzert', 'Waschbär Autowäsche'];
  let bb = 0;

  const make = {
    T(x, z) {
      const v = R();
      if (v < .3) { // ein großer Turm mit Stufen
        const h = 55 + R() * 40, c = pick(TOWER);
        house(x, z, 34, h * .45, 34, c, 0); fac[0].b.facade(x, h * .45, z, 24, h * .35, 24, c, 2.6); fac[0].b.facade(x, h * .8, z, 15, h * .2, 15, c, 2.6);
        plain.box(x, h * .8, z, 24.4, .8, 24.4, '#c9c5bc'); plain.box(x, h, z, 15.4, .8, 15.4, '#c9c5bc');
        plain.at(new THREE.CylinderGeometry(.1, .4, 16, 8), x, h + 8, z, '#c84f3c'); glow.at(new THREE.SphereGeometry(.6, 8, 6), x, h + 16, z, '#ff4a3a');
        city.bags.push([x + 21, z + 21]); for (const q of [-15, 0, 15]) tree(x + q, z + 21, .8);
      } else {
        for (const a of [-1, 1]) for (const b of [-1, 1]) house(x + a * 11.5, z + b * 11.5, 18, 22 + R() * 42, 18, pick(TOWER.concat(MIDS)), pick([0, 0, 1, 2]), { tank: R() < .25 });
        city.bags.push([x, z]);
        if (R() < .7) sign(billboards[bb++ % billboards.length], x + 11.5, 13 + R() * 6, z + 20.75, 13, 0, pick(['#c3161c', '#12403c', '#f6c915', '#ffffff']), null);
      }
    },
    M(x, z) {
      for (const a of [-1, 1]) for (const b of [-1, 1]) {
        const h = 4 + 3.4 * Math.floor(2 + R() * 4), c = pick(MIDS), st = pick([1, 1, 2]);
        const w = 17, d = 17, cx = x + a * 12.5, cz = z + b * 12.5;
        house(cx, cz, w, h, d, c, st, { tank: false });
        if (R() < .6) plain.gable(cx, h + .5, cz, w + 1.2, 5, d + 1.2, pick(['#a5452f', '#8c3b2a', '#5b6670', '#7a4a34']), R() < .5, c);
      }
      if (R() < .5) city.bags.push([x, z]);
      if (R() < .4) sign(billboards[bb++ % billboards.length], x - 12.5, 9, z + 21.2, 11, 0, pick(['#2b7a78', '#c3161c', '#f6c915']), null);
      prop('bin', x + 1.8, z + 14); prop('bin', x - 1.8, z - 13); prop('crate', x + 1.5, z + 5); prop('crate', x - 1.5, z - 6);
    },
    H(x, z) {
      plain.flat(x - 23, z - 23, x + 23, z + 23, .17, '#79b457');
      for (const a of [-1, 1]) for (const b of [-1, 1]) {
        const cx = x + a * 12, cz = z + b * 11, c = pick(['#fbf6ea', '#f3d9a4', '#d7e5ea', '#f0c3a8', '#dfe8c9']), al = R() < .5;
        plain.box(cx, .15, cz, 11, 5, 9, c); plain.gable(cx, 5.1, cz, 12.4, 3.8, 10.4, pick(['#b14a31', '#8c3b2a', '#4e5b66']), al, c);
        plain.box(cx + 3, 6, cz + 1, 1, 3.6, 1, '#9a5a44');
        for (const s of [1, -1]) { for (const o of [-3.3, 3.3]) { plain.box(cx + o, 1.35, cz + s * 4.5, 2, 1.7, .14, '#ffffff'); glass.box(cx + o, 1.5, cz + s * 4.53, 1.7, 1.4, .14, '#ffffff'); } glass.box(cx + s * 5.5, 1.5, cz, .14, 1.4, 2.4, '#ffffff'); }
        plain.box(cx, .15, cz + b * 4.55, 1.3, 2.4, .16, pick(['#c3161c', '#2b5f8f', '#3c7a4a', '#e3a72f'])); plain.flat(cx - .8, cz + b * 4.6, cx + .8, cz + b * 11.5, .18, '#d8d0c0');
        city.solid(cx - 5.5, cz - 4.5, cx + 5.5, cz + 4.5, 8);
        tree(cx + a * 8, cz - b * 5.5, .8); if (R() < .6) tree(cx - a * 8.5, cz + b * 8, .7);
        hedge(cx - 9.5, z + b * 22.3, cx - 2, z + b * 22.3); hedge(cx + 2, z + b * 22.3, cx + 9.5, z + b * 22.3);
      }
      city.bills.push([x, z], [x, z + 6], [x, z - 6]);
    },
    P(x, z) {
      plain.flat(x - 23, z - 23, x + 23, z + 23, .17, '#6fae4e');
      plain.flat(x - 23, z - 2, x + 23, z + 2, .19, '#e3d3ac'); plain.flat(x - 2, z - 23, x + 2, z + 23, .19, '#e3d3ac');
      for (let i = 0; i < 18; i++) { const a = R() * 40 - 20, b = R() * 40 - 20; if (Math.abs(a) > 4 && Math.abs(b) > 4 && Math.hypot(a, b) > 8) tree(x + a, z + b, 1.1); }
      plain.at(new THREE.CylinderGeometry(4.2, 4.4, .25, 8), x, .3, z, '#f4efe2'); for (let i = 0; i < 8; i++) plain.box(x + Math.cos(i * TAU / 8) * 3.8, .4, z + Math.sin(i * TAU / 8) * 3.8, .2, 3.4, .2, '#ffffff');
      plain.at(new THREE.ConeGeometry(5, 2, 8), x, 4.8, z, '#c8372d');
      for (let i = 0; i < 8; i++) { const a = i * TAU / 8; city.solid(x + Math.cos(a) * 3.8 - .15, z + Math.sin(a) * 3.8 - .15, x + Math.cos(a) * 3.8 + .15, z + Math.sin(a) * 3.8 + .15, 4); }
      city.bags.push([x, z]); for (const [a, b] of [[10, 0], [-10, 0], [0, 12], [0, -12]]) { city.bills.push([x + a, z + b]); prop('bench', x + a + (b ? 3 : 0), z + b + (a ? 3 : 0), b ? Math.PI / 2 : 0); }
    },
    L(x, z) {
      plain.flat(x - 23, z - 23, x + 23, z + 23, .17, '#6fae4e');
      plain.at(new THREE.CylinderGeometry(15.6, 15.6, .5, 40), x, .14, z, '#cfc6b3'); plain.at(new THREE.CylinderGeometry(15, 15, .5, 40), x, .17, z, '#3fa4c4');
      // Steg über den See, von Rampe zu Rampe
      plain.box(x, 1.6, z, 5, .4, 22, '#a8703d'); for (let i = -10; i < 11; i += 1) plain.box(x, 2, z + i, 5, .02, .08, '#6e4522');
      city.solid(x - 2.5, z - 11, x + 2.5, z + 11, 2); ramp(x - 2.5, z - 20, x + 2.5, z - 11, 0, .1, 2, '#a8703d'); ramp(x - 2.5, z + 11, x + 2.5, z + 20, 2, .1, 2, '#a8703d');
      for (let i = 0; i < 14; i++) { const a = i / 14 * TAU + .22; if (Math.abs(Math.cos(a)) > .3) tree(x + Math.cos(a) * 19.5, z + Math.sin(a) * 19.5, .9); }
      city.bags.push([x, z, 2]); city.stars.push([x + 9, .2, z]);
    },
    Z(x, z) {
      plain.flat(x - 23, z - 23, x + 23, z + 23, .17, '#e2c9a4');
      for (let i = -20; i <= 20; i += 8) { plain.flat(x + i - .15, z - 23, x + i + .15, z + 23, .18, '#c5a67c'); plain.flat(x - 23, z + i - .15, x + 23, z + i + .15, .18, '#c5a67c'); }
      plain.at(new THREE.CylinderGeometry(6, 6.3, 1, 24), x, .6, z, '#d9d3c7'); plain.at(new THREE.CylinderGeometry(5.4, 5.4, 1, 24), x, .7, z, '#4bb3d4');
      plain.at(new THREE.CylinderGeometry(.6, 1, 4, 12), x, 2.6, z, '#d9d3c7'); plain.at(new THREE.CylinderGeometry(2.4, .5, .8, 16), x, 4.5, z, '#d9d3c7'); plain.at(new THREE.CylinderGeometry(2.1, 2.1, .1, 16), x, 4.9, z, '#4bb3d4');
      city.solid(x - 4.6, z - 4.6, x + 4.6, z + 4.6, 5); city.solid(x - 6, z - 2.6, x + 6, z + 2.6, 5); city.solid(x - 2.6, z - 6, x + 2.6, z + 6, 5);
      for (const a of [-18, 18]) for (const b of [-18, -6, 6, 18]) { tree(x + a, z + b, .9); }
      for (const a of [-11, 11]) for (const b of [-13, 13]) { prop('bench', x + a, z + b, 0); city.bills.push([x + a * .8, z + b * .8]); }
      // Kiosk
      plain.box(x, .15, z - 18, 7, 3, 4, '#fbf6ea'); plain.box(x, 3.1, z - 17.4, 8, .3, 6, '#c8372d'); glass.box(x, 1.3, z - 15.98, 5, 1.3, .1, '#ffffff'); city.solid(x - 3.5, z - 20, x + 3.5, z - 16, 4);
      sign('Kiosk', x, 4.1, z - 15.5, 5, 0, '#ffffff', '#c8372d');
    },
    S(x, z) {
      plain.flat(x - 23, z - 23, x + 23, z + 23, .17, '#c99b62');
      ramp(x - 4, z - 21, x + 4, z - 9, 0, .1, 4); ramp(x - 4, z + 9, x + 4, z + 21, 2, .1, 4);
      ramp(x - 20, z - 4, x - 11, z + 4, 1, .1, 2.6, '#2b7a78'); ramp(x + 11, z - 4, x + 20, z + 4, 3, .1, 2.6, '#2b7a78');
      for (const [a, b] of [[-15, -15], [15, -15], [-15, 15], [15, 15]]) { plain.at(new THREE.TorusGeometry(1.3, .6, 8, 16), x + a, .7, z + b, '#22262b', Math.PI / 2); plain.at(new THREE.TorusGeometry(1.3, .6, 8, 16), x + a, 1.7, z + b, '#c3161c', Math.PI / 2); city.solid(x + a - 1.7, z + b - 1.7, x + a + 1.7, z + b + 1.7, 2.4); }
      for (let i = -1; i < 2; i++) city.flyers.push([x + i * 2.2, 7, z]);
      city.stars.push([x, 9, z]); for (const q of [-8, 8]) prop('cone', x + q, z + 20), prop('cone', x + q, z - 20);
      sign('Stuntpark', x, 6, z - 23.4, 14, 0, '#22262b', '#f6c915'); for (const q of [-7, 7]) plain.box(x + q, 0, z - 23.6, .3, 7.5, .3, '#5b6670'), city.solid(x + q - .2, z - 23.8, x + q + .2, z - 23.4, 7);
    },
    K(x, z) { // Parkdeck mit Auffahrt
      plain.box(x + 4, .1, z, 36, 4.4, 40, '#c9c5bc'); plain.box(x + 4, 4.5, z, 35.6, .05, 39.6, '#777b80');
      for (let i = -16; i <= 16; i += 4) for (const q of [-12, 20]) plain.flat(x + q - 5, z + i - .08, x + q + 1.5, z + i + .08, 4.57, '#ffffff');
      for (let i = -18; i <= 18; i += 6) { plain.box(x + 4 + i * .95, 1.2, z + 20.02, 4, 1.9, .1, '#2b2f34'); plain.box(x + 4 + i * .95, 1.2, z - 20.02, 4, 1.9, .1, '#2b2f34'); plain.box(x + 22.02, 1.2, z + i, .1, 1.9, 4, '#2b2f34'); }
      city.solid(x - 14, z - 20, x + 22, z + 20, 4.55);
      ramp(x - 21, z - 16, x - 14, z + 2, 0, .1, 4.55, '#8a8f94'); plain.box(x - 17.5, .1, z + 7, 7, 4.45, 10, '#8a8f94'); city.solid(x - 21, z + 2, x - 14, z + 12, 4.55);
      ramp(x + 12, z - 6, x + 20, z + 6, 1, 4.5, 7.5); // Sprungschanze auf dem Dach
      city.bags.push([x + 4, z + 14, 4.6], [x + 4, z - 14, 4.6]); city.stars.push([x + 18, 4.8, z + 17]);
      sign('Parkhaus', x + 4, 5.6, z + 20.1, 12, 0, '#31538f', '#ffffff');
    },
    A(x, z) { // Autohaus
      plain.flat(x - 23, z - 23, x + 23, z + 23, .17, '#d9d5cb');
      plain.box(x, .15, z - 13, 40, .3, 17, '#f4efe2'); plain.box(x, 7.4, z - 13, 43, 1.1, 20, '#c3161c'); plain.box(x, 8.5, z - 13, 41, .3, 18, '#8c8a86');
      plain.box(x, .4, z - 20.8, 40, 7, 1, '#f4efe2'); for (const q of [-20, -10, 0, 10, 20]) plain.box(x + q, .4, z - 4.7, .35, 7, .35, '#ffffff');
      glass.box(x, .45, z - 4.6, 40, 6.9, .1, '#ffffff'); glass.box(x - 20, .45, z - 12.8, .1, 6.9, 16, '#ffffff'); glass.box(x + 20, .45, z - 12.8, .1, 6.9, 16, '#ffffff');
      city.solid(x - 21, z - 22, x + 21, z - 4.4, 9);
      sign('Autohaus Vollgas', x, 10.3, z - 4.2, 22, 0, '#ffffff', '#c3161c');
      for (const q of [-20, 20]) { plain.box(x + q, .1, z + 20, .3, 9, .3, '#c9cfd4'); plain.box(x + q + 1.4, 6.6, z + 20, 2.6, 2.2, .1, q < 0 ? '#c3161c' : '#f6c915'); city.solid(x + q - .2, z + 19.8, x + q + .2, z + 20.2, 9); }
      city.shop = { x, z: z + 9 };
    },
    F(x, z) {
      plain.flat(x - 23, z - 23, x + 23, z + 23, .17, '#58a344'); for (let i = -20; i < 20; i += 8) plain.flat(x - 18, z + i, x + 18, z + i + 4, .18, '#64b34e');
      const l = (a, b, c, d) => plain.flat(x + a, z + b, x + c, z + d, .2, '#ffffff');
      l(-18, -20.2, 18, -20); l(-18, 20, 18, 20.2); l(-18.2, -20, -18, 20); l(18, -20, 18.2, 20); l(-18, -.1, 18, .1); for (const q of [-20, 14]) { l(-8, q + (q > 0 ? 0 : 6), 8, q + .2 + (q > 0 ? 0 : 6)); l(-8.2, q, -8, q + 6); l(8, q, 8.2, q + 6); }
      for (const q of [-20.4, 20.4]) { plain.box(x - 4, .15, z + q, .2, 3, .2, '#ffffff'); plain.box(x + 4, .15, z + q, .2, 3, .2, '#ffffff'); plain.box(x, 3, z + q, 8.2, .2, .2, '#ffffff'); for (const g of [-4, 4]) city.solid(x + g - .15, z + q - .15, x + g + .15, z + q + .15, 3); }
      prop('ball', x, z); city.bags.push([x, z - 18], [x, z + 18]); for (const a of [-9, 9]) for (const b of [-8, 8]) city.bills.push([x + a, z + b]);
    },
    C(x, z) {
      plain.flat(x - 23, z - 23, x + 23, z + 23, .17, '#b98f5e');
      for (const a of [-1, 1]) for (const b of [-1, 1]) for (const f of [0, 1, 2]) plain.box(x + 9 + a * 7, .15 + f * 5, z + b * 9, .8, 5, .8, '#d1cdc4');
      for (const f of [1, 2, 3]) plain.box(x + 9, f * 5, z, 16, .5, 20, '#d1cdc4');
      for (const a of [-1, 1]) for (const b of [-1, 1]) city.solid(x + 9 + a * 7 - .4, z + b * 9 - .4, x + 9 + a * 7 + .4, z + b * 9 + .4, 16);
      const cx = x - 15, cz = z - 14; // Kran
      for (let i = 0; i < 15; i++) { plain.box(cx, i * 2.4, cz, 1.7, .2, 1.7, '#f2b01e'); for (const q of [-.8, .8]) for (const r of [-.8, .8]) plain.box(cx + q, i * 2.4, cz + r, .18, 2.4, .18, '#f2b01e'); }
      plain.box(cx + 10, 36, cz, 36, .9, .9, '#f2b01e'); plain.box(cx, 36, cz, 1.8, 3.4, 1.8, '#f2b01e'); plain.box(cx - 7, 34.4, cz, 3, 2.4, 2, '#8a8f94'); plain.box(cx + 20, 18, cz, .1, 18, .1, '#22262b'); plain.box(cx + 20, 16.6, cz, 3, 1.4, 3, '#a8703d');
      city.solid(cx - 1, cz - 1, cx + 1, cz + 1, 36);
      ramp(x - 12, z + 4, x - 5, z + 16, 2, .1, 3.2, '#a8703d'); city.flyers.push([x - 8.5, 5.6, z - 4]);
      for (let i = 0; i < 5; i++) prop('crate', x - 18 + (i % 3) * 1.6, z + 18 + Math.floor(i / 3) * 1.6); for (let i = -20; i <= 20; i += 8) prop('cone', x + i, z + 22.5);
      city.bags.push([x + 9, z]); city.stars.push([x + 9, .3, z + 5]);
    },
    G(x, z) {
      plain.flat(x - 23, z - 23, x + 23, z + 23, .17, '#9da2a6');
      plain.box(x, 5, z + 6, 26, .9, 14, '#ffffff'); plain.box(x, 5.2, z + 6, 26.3, .45, 14.3, '#f6c915'); for (const q of [-9, 9]) { plain.box(x + q, .1, z + 6, .7, 5, .7, '#ffffff'); plain.box(x + q, .1, z + 9, 1, 2, .8, '#c3161c'); plain.box(x + q, .1, z + 3, 1, 2, .8, '#c3161c'); city.solid(x + q - .6, z + 2.4, x + q + .6, z + 9.6, 5); }
      plain.box(x, .15, z - 15, 24, 4.4, 10, '#fbf6ea'); glass.box(x, .7, z - 9.95, 20, 2.8, .14, '#ffffff'); city.solid(x - 12, z - 20, x + 12, z - 10, 5); sign('Tanke Schön', x, 4.7, z - 9.7, 12, 0, '#f6c915', '#22262b');
      city.bags.push([x + 18, z - 18]); city.bills.push([x, z + 6], [x + 3, z + 6], [x - 3, z + 6]);
    },
  };

  for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) {
    const x = block(i), z = block(j);
    plain.box(x, 0, z, 48, .15, 48, '#b9b5ac');
    for (const [a, b, w, d] of [[0, 23.85, 48, .3], [0, -23.85, 48, .3], [23.85, 0, .3, 48], [-23.85, 0, .3, 48]]) plain.box(x + a, 0, z + b, w, .165, d, '#dedad0');
    make[MAP[j][i]](x, z);
    for (const [a, b, ry] of [[22.8, 8, 0], [-22.8, -8, Math.PI], [8, -22.8, Math.PI / 2], [-8, 22.8, -Math.PI / 2]]) if (!(MAP[j][i] === 'A' && b > 0)) prop('lamp', x + a, z + b, ry);
    if (R() < .5) prop('hydrant', x + 22.6, z - 17); if (R() < .5) prop('bin', x - 22.6, z + 14); if (R() < .3) prop('bin', x + 12, z + 22.6);
  }

  // Strand: Palmen, Sonnenschirme, Strandkörbe, Stege, Leuchtturm
  for (let i = 0; i < 90; i++) {
    const s = i % 4, a = (R() - .5) * 2 * 325, b = 303 + R() * 28, x = s === 0 ? a : s === 1 ? b : s === 2 ? a : -b, z = s === 0 ? b : s === 1 ? a : s === 2 ? -b : a;
    if (Math.abs(x) < 299 && Math.abs(z) < 299) continue;
    if (i % 3) { city.palms.push([x, z, .85 + R() * .5, R() * TAU]); city.solid(x - .25, z - .25, x + .25, z + .25, 5); }
    else { const c = pick(['#c8372d', '#f6c915', '#2b7a78', '#ffffff']); plain.box(x, 0, z, .1, 2.6, .1, '#ffffff'); plain.at(new THREE.ConeGeometry(2, .8, 10), x, 2.8, z, c); plain.box(x + 1.4, .05, z, .9, .1, 2.1, pick(['#e9a79a', '#a9c4cf', '#ffffff'])); }
  }
  for (const [x, z] of [[-318, 100], [318, -160], [60, 318], [-200, -318]]) city.bags.push([x, z]);
  const lh = [316, 316];
  for (let i = 0; i < 5; i++) plain.at(new THREE.CylinderGeometry(3.4 - i * .4 - .4, 3.4 - i * .4, 5, 18), lh[0], 2.5 + i * 5, lh[1], i % 2 ? '#ffffff' : '#c8372d');
  plain.at(new THREE.CylinderGeometry(2.2, 2.2, .4, 18), lh[0], 25.2, lh[1], '#22262b'); glow.at(new THREE.CylinderGeometry(1, 1, 2, 12), lh[0], 26.4, lh[1], '#ffeebb'); plain.at(new THREE.ConeGeometry(1.7, 1.6, 18), lh[0], 28.2, lh[1], '#c8372d');
  city.solid(lh[0] - 3, lh[1] - 3, lh[0] + 3, lh[1] + 3, 30); city.stars.push([lh[0] + 6, .2, lh[1] + 6], [-322, .2, -322], [326, .2, -20], [-326, .2, 30]);
  for (const [x, z, d] of [[-100, 322, 0], [-322, -90, 3], [150, -322, 2]]) d % 2 ? ramp(x - 5, z - 4, x + 5, z + 4, d, .05, 3.2) : ramp(x - 4, z - 5, x + 4, z + 5, d, .05, 3.2);

  // Meshes
  const add = (b, m, cast = true) => { const o = new THREE.Mesh(b.build ? b.build() : b, m); o.castShadow = cast; o.receiveShadow = true; scene.add(o); return o; };
  add(marks, lam({ vertexColors: true }), false); add(plain, lam({ vertexColors: true })); fac.forEach(f => add(f.b, f.m));
  city.glassMat = new THREE.MeshStandardMaterial({ color: '#7fa6b8', metalness: .5, roughness: .12, transparent: true, opacity: .62, emissive: '#ffcf80', emissiveIntensity: 0 });
  add(glass, city.glassMat, false); add(glow, new THREE.MeshBasicMaterial({ vertexColors: true }), false);
  for (const [text, x, y, z, w, ry, bg, fg] of signs) {
    const t = signTex(text, bg, fg || (bg === '#ffffff' || bg === '#f6c915' ? '#22262b' : '#ffffff'));
    const m = new THREE.MeshLambertMaterial({ map: t, emissiveMap: t, emissive: '#ffffff', emissiveIntensity: .1 }); city.windowMats.push(m); m.userData.sign = true;
    const o = new THREE.Mesh(Batch.unit, [m, m, m, m, m, m].map((q, i) => i > 3 ? q : carMats.trimPlain || (carMats.trimPlain = lam({ color: '#5b6670' }))));
    o.scale.set(w, w / 4, .3); o.position.set(x, y, z); o.rotation.y = ry; o.castShadow = true; scene.add(o);
  }

  // Bäume und Palmen als Instanzen
  const inst = (b, list, cast = true) => {
    const m = new THREE.InstancedMesh(b.build(), lam({ vertexColors: true }), list.length), M = new THREE.Matrix4(), q = new THREE.Quaternion(), up = new THREE.Vector3(0, 1, 0);
    list.forEach(([x, z, s, r], i) => { M.compose(new THREE.Vector3(x, .1, z), q.setFromAxisAngle(up, r * TAU), new THREE.Vector3(s, s * (.9 + (r * 7 % 1) * .3), s)); m.setMatrixAt(i, M); });
    m.castShadow = cast; m.receiveShadow = true; m.frustumCulled = false; scene.add(m);
  };
  const ico = new THREE.IcosahedronGeometry(1, 1);
  const T1 = new Batch(); T1.at(new THREE.CylinderGeometry(.18, .3, 3, 7), 0, 1.5, 0, '#7a5233'); T1.at(ico, 0, 4, 0, '#4f9a3c', 0, 0, 0, 2.1, 1.9, 2.1); T1.at(ico, .9, 3.4, .6, '#5dab45', 0, 1, 0, 1.4); T1.at(ico, -.8, 3.6, -.7, '#43882f', 0, 2, 0, 1.5); T1.at(ico, .1, 5.4, -.1, '#69b850', 0, 0, 0, 1.3);
  const T2 = new Batch(); T2.at(new THREE.CylinderGeometry(.18, .3, 3, 7), 0, 1.5, 0, '#6b4529'); T2.at(new THREE.ConeGeometry(2.1, 3, 9), 0, 3.4, 0, '#2f7a4a'); T2.at(new THREE.ConeGeometry(1.7, 2.6, 9), 0, 4.9, 0, '#388a54'); T2.at(new THREE.ConeGeometry(1.1, 2.1, 9), 0, 6.3, 0, '#45995f');
  const T3 = new Batch(); T3.at(new THREE.CylinderGeometry(.18, .3, 3, 7), 0, 1.5, 0, '#7a5233'); T3.at(ico, 0, 4.1, 0, '#e58fb0', 0, 0, 0, 2.0, 1.8, 2.0); T3.at(ico, .9, 3.6, .5, '#f0a9c4', 0, 1, 0, 1.4); T3.at(ico, -.7, 4.7, -.4, '#f7c3d6', 0, 2, 0, 1.2);
  [T1, T2, T3].forEach((b, k) => inst(b, city.trees.filter(t => (t[3] < .6 ? 0 : t[3] < .82 ? 1 : 2) === k)));
  const PB = new Batch(); for (let i = 0; i < 6; i++) PB.at(new THREE.CylinderGeometry(.2 - i * .015, .26 - i * .015, 1.15, 7), i * i * .035, .5 + i, 0, i % 2 ? '#9a7046' : '#a87d50', 0, 0, -.07 * i);
  for (let i = 0; i < 8; i++) { const a = i * TAU / 8, l = new THREE.ConeGeometry(.42, 3.2, 4); PB.at(l, .95 + Math.cos(a) * 1.3, 6.1 - (i % 2) * .15, Math.sin(a) * 1.3, i % 2 ? '#4f9a3c' : '#64b04a', 1.9, Math.PI / 2 - a, 0, 1, 1, .18); }
  inst(PB, city.palms.map(([x, z, s, r]) => [x, z, s, r / TAU]));

  // Umfahrbare Gegenstände
  const PG = {};
  let b = PG.lamp = new Batch(); b.box(0, 0, 0, .35, .5, .35, '#3a3f45'); b.at(new THREE.CylinderGeometry(.07, .1, 5.6, 8), 0, 2.9, 0, '#4b5259'); b.box(.8, 5.6, 0, 1.8, .1, .12, '#4b5259'); b.box(1.5, 5.45, 0, .7, .16, .32, '#fff2c4');
  b = PG.bin = new Batch(); b.at(new THREE.CylinderGeometry(.36, .3, .95, 10), 0, .48, 0, '#ee7f1a'); b.at(new THREE.CylinderGeometry(.38, .38, .1, 10), 0, .98, 0, '#5b6670');
  b = PG.cone = new Batch(); b.box(0, 0, 0, .55, .06, .55, '#e4521b'); b.at(new THREE.ConeGeometry(.22, .8, 10), 0, .45, 0, '#f26a1f'); b.at(new THREE.CylinderGeometry(.115, .15, .16, 10), 0, .5, 0, '#ffffff');
  b = PG.crate = new Batch(); b.box(0, 0, 0, 1.2, 1.2, 1.2, '#b98146'); for (const q of [-.55, .55]) { b.box(q, -.01, 0, .14, 1.24, 1.26, '#8c5b2c'); b.box(0, .55 + q, 0, 1.26, .12, 1.26, '#8c5b2c'); }
  b = PG.hydrant = new Batch(); b.at(new THREE.CylinderGeometry(.18, .22, .8, 10), 0, .4, 0, '#c8372d'); b.at(new THREE.SphereGeometry(.2, 10, 8), 0, .82, 0, '#c8372d'); b.box(0, .45, 0, .62, .18, .18, '#e8e2d4');
  b = PG.bench = new Batch(); for (const q of [0, .22, .44]) b.box(0, .48, q - .2, 2, .06, .18, '#a8703d'); for (const q of [.68, .9]) b.box(0, q, .36, 2, .16, .05, '#a8703d'); for (const q of [-.8, .8]) b.box(q, 0, 0, .1, .5, .6, '#3a3f45');
  b = PG.ball = new Batch(); b.at(new THREE.IcosahedronGeometry(1.3, 1), 0, 1.3, 0, '#ffffff'); b.at(new THREE.IcosahedronGeometry(1.32, 0), 0, 1.3, 0, '#22262b', 0, 0, 0, .99);
  city.propMesh = {};
  for (const k in PG) {
    const list = city.props.filter(p => p.kind === k);
    const m = new THREE.InstancedMesh(PG[k].build(), lam({ vertexColors: true }), list.length); m.castShadow = true; m.receiveShadow = true; m.frustumCulled = false;
    list.forEach((p, i) => { p.i = i; p.mesh = m; }); city.propMesh[k] = m; scene.add(m);
  }
  const lampTop = city.props.filter(p => p.kind === 'lamp');
  const halo = new THREE.BufferGeometry(); halo.setAttribute('position', new THREE.Float32BufferAttribute(lampTop.flatMap(p => [p.x + Math.cos(p.ry) * 1.5, 5.35, p.z - Math.sin(p.ry) * 1.5]), 3));
  const dot = canvasTex(64, 64, g => { const r = g.createRadialGradient(32, 32, 0, 32, 32, 32); r.addColorStop(0, 'rgba(255,255,255,1)'); r.addColorStop(.25, 'rgba(255,255,255,.45)'); r.addColorStop(1, 'rgba(255,255,255,0)'); g.fillStyle = r; g.fillRect(0, 0, 64, 64); });
  city.dot = dot;
  city.halo = new THREE.Points(halo, new THREE.PointsMaterial({ map: dot, size: 7, color: '#ffce7a', transparent: true, opacity: 0, depthWrite: false, blending: THREE.AdditiveBlending })); city.halo.frustumCulled = false; scene.add(city.halo);
  lampTop.forEach((p, i) => { p.halo = i; });
  // Lichtkegel am Boden
  const pool = new THREE.InstancedMesh(new THREE.PlaneGeometry(13, 13).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ map: dot, color: '#ffb95e', transparent: true, opacity: 0, depthWrite: false, blending: THREE.AdditiveBlending, polygonOffset: true, polygonOffsetFactor: -4 }), lampTop.length);
  lampTop.forEach((p, i) => pool.setMatrixAt(i, new THREE.Matrix4().makeTranslation(p.x + Math.cos(p.ry) * 2, .24, p.z - Math.sin(p.ry) * 2))); pool.frustumCulled = false; scene.add(pool); city.pool = pool;

  // Meer
  const sea = new THREE.Mesh(new THREE.PlaneGeometry(2400, 2400).rotateX(-Math.PI / 2), new THREE.MeshStandardMaterial({ color: '#2a9fc0', roughness: .18, metalness: .1, transparent: true, opacity: .88 }));
  sea.position.y = -.45; sea.receiveShadow = false; scene.add(sea); city.sea = sea;

  // Karte für die Minikarte: 1 Pixel = 1 m
  const mc = document.createElement('canvas'); mc.width = mc.height = 720; const g = mc.getContext('2d'); g.translate(360, 360);
  g.fillStyle = '#3fa4c4'; g.fillRect(-360, -360, 720, 720); g.fillStyle = sand; g.fillRect(-W, -W, 2 * W, 2 * W); g.fillStyle = '#6a6f76'; g.fillRect(-E, -E, 2 * E, 2 * E);
  const col = { T: '#d6d1c7', M: '#e6d5bd', H: '#a4cf86', P: '#7fbf5c', L: '#7fbf5c', S: '#d1a468', K: '#b9c4d4', A: '#c3161c', Z: '#e8cfa8', F: '#7fbf5c', C: '#c9a26e', G: '#c3c8cc' };
  for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) { g.fillStyle = col[MAP[j][i]]; g.fillRect(block(i) - 24, block(j) - 24, 48, 48); if (MAP[j][i] === 'L') { g.fillStyle = '#3fa4c4'; g.beginPath(); g.arc(block(i), block(j), 15, 0, TAU); g.fill(); } }
  g.fillStyle = 'rgba(60,52,44,.28)'; for (const s of city.solids) if (s.x1 - s.x0 > 5 && s.top > 4 && s.x0 > -E && !s.ramp) g.fillRect(s.x0, s.z0, s.x1 - s.x0, s.z1 - s.z0);
  city.map = mc;
}
