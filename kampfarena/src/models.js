// Alle Figuren, Waffen und Bauteile als 3D-Modelle im Code. Maße in Metern (1 m = 50 Welteinheiten).
// Figuren blicken nach +x, y zeigt nach oben. Waffen in der Hand zeigen nach -z (Blickrichtung der Kamera).
// Jedes bewegliche Teil wird zu einem einzigen Netz mit Eckpunktfarben: wenige Zeichenaufrufe.
import * as THREE from '../vendor/three.js';
import { RoundedBoxGeometry } from '../vendor/RoundedBoxGeometry.js';
import { ROBOT } from './balance.js';

export const M = 1 / 50;
export const COLOR = {
  cobalt: '#2a55e8', cobaltDark: '#1c358f', white: '#eef2f8', graphite: '#262b36', steel: '#8d98ab', steelDark: '#565f70',
  orange: '#ff7a1c', yellow: '#ffc21a', red: '#ff2f3d', cyan: '#35e0ff', skin: '#d99a6c', wood: '#b98452', rust: '#8a5236',
};

const solid = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.5, metalness: 0.12 });
const glow = new THREE.MeshBasicMaterial({ vertexColors: true, toneMapped: false });

// Sammelt Einzelteile und verschmilzt sie.
export class Build {
  constructor() { this.lists = { solid: [], glow: [] }; }
  add(geometry, color, { at = [0, 0, 0], turn = [0, 0, 0], lit = false } = {}) {
    const g = geometry.index ? geometry.toNonIndexed() : geometry.clone();
    g.applyMatrix4(new THREE.Matrix4().compose(new THREE.Vector3(...at), new THREE.Quaternion().setFromEuler(new THREE.Euler(...turn)), new THREE.Vector3(1, 1, 1)));
    const c = new THREE.Color(color), n = g.attributes.position.count, colors = new Float32Array(n * 3);
    for (let i = 0; i < n; i++) colors.set([c.r, c.g, c.b], i * 3);
    this.lists[lit ? 'glow' : 'solid'].push({ p: g.attributes.position.array, n: g.attributes.normal.array, c: colors });
    return this;
  }
  box(w, h, d, color, o = {}) { return this.add(new RoundedBoxGeometry(w, h, d, 2, o.r ?? Math.min(w, h, d) * 0.14), color, o); }
  tube(r1, r2, h, color, o = {}) { return this.add(new THREE.CylinderGeometry(r1, r2, h, o.sides ?? 14), color, o); }
  done(shadow = true) {
    const group = new THREE.Group();
    for (const [name, list] of Object.entries(this.lists)) {
      if (!list.length) continue;
      const total = list.reduce((s, q) => s + q.p.length, 0), g = new THREE.BufferGeometry();
      for (const [attribute, key] of [['position', 'p'], ['normal', 'n'], ['color', 'c']]) {
        const data = new Float32Array(total);
        let at = 0;
        for (const q of list) { data.set(q[key], at); at += q[key].length; }
        g.setAttribute(attribute, new THREE.BufferAttribute(data, 3));
      }
      const mesh = new THREE.Mesh(g, name === 'glow' ? glow : solid);
      mesh.castShadow = shadow && name === 'solid';
      group.add(mesh);
    }
    return group;
  }
}
const at = (group, x, y, z, parent) => { group.position.set(x, y, z); parent?.add(group); return group; };
const HALF = Math.PI / 2;

// ---------- KOBOLT ----------
export function buildRobot(form) {
  const { dodge, melee, shield, broken } = form;
  const root = new THREE.Group(), body = at(new THREE.Group(), 0, 0, 0, root), parts = { root, body };
  const main = broken ? '#2747b8' : COLOR.cobalt, light = broken ? '#b9bfca' : COLOR.white;

  const leg = () => new Build()
    .box(0.3, 0.42, 0.3, COLOR.graphite, { at: [0, -0.2, 0] })
    .box(0.36, 0.4, 0.36, main, { at: [0, -0.52, 0] })
    .box(0.5, 0.16, 0.4, light, { at: [0.06, -0.74, 0] }).done();
  parts.legL = at(leg(), 0, 0.82, -0.25, body);
  parts.legR = at(leg(), 0, 0.82, 0.25, body);

  const torso = new Build()
    .box(0.5, 0.24, 0.72, COLOR.graphite, { at: [0, 0.9, 0] })
    .box(0.62, 0.66, 1.0, main, { at: [0, 1.3, 0] })
    .box(0.12, 0.42, 0.62, light, { at: [0.3, 1.34, 0] })
    .box(0.06, 0.16, 0.16, COLOR.graphite, { at: [0.36, 1.36, 0] })
    .box(0.04, 0.1, 0.1, broken ? COLOR.red : COLOR.cyan, { at: [0.385, 1.36, 0], lit: true })
    .box(0.24, 0.5, 0.62, COLOR.steelDark, { at: [-0.38, 1.3, 0] })
    .tube(0.13, 0.15, 0.14, COLOR.graphite, { at: [0, 1.68, 0] });
  for (const s of [-1, 1]) torso.box(0.44, 0.26, 0.3, melee ? COLOR.red : light, { at: [0, 1.56, s * 0.62] });
  if (dodge) for (const s of [-1, 1]) {
    torso.tube(0.13, 0.17, 0.5, COLOR.steel, { at: [-0.54, 1.3, s * 0.2], turn: [0, 0, 0.35] })
      .box(0.64, 0.68, 0.09, COLOR.yellow, { at: [0, 1.3, s * 0.26], r: 0.02 });
  }
  if (melee) for (const s of [-1, 1]) for (const x of [-0.12, 0.12]) torso.add(new THREE.ConeGeometry(0.07, 0.26, 8), COLOR.steel, { at: [x, 1.8, s * 0.64] });
  if (broken) {
    torso.box(0.03, 0.26, 0.24, COLOR.rust, { at: [0.35, 1.12, -0.34], turn: [0.3, 0, 0] })
      .box(0.04, 0.04, 0.5, '#111', { at: [0.32, 1.56, 0.3], turn: [0.7, 0, 0] })
      .box(0.1, 0.05, 0.05, COLOR.orange, { at: [0.37, 1.12, 0.33], lit: true });
    for (const [z, c] of [[-0.42, COLOR.yellow], [-0.36, COLOR.red]]) torso.tube(0.02, 0.02, 0.3, c, { at: [0.36, 1.04, z], turn: [0, 0, 0.5], sides: 6 });
  }
  parts.torso = at(torso.done(), 0, 0, 0, body);

  // Kopf: drei Augenfarben als eigene Netze, damit man seinen Zustand sofort sieht
  const head = new Build()
    .box(0.52, 0.42, 0.58, main, { at: [0, 0.22, 0] })
    .box(0.1, 0.24, 0.5, '#0c0f16', { at: [0.24, 0.24, 0] })
    .box(0.12, 0.08, 0.36, light, { at: [0.22, 0.05, 0] })
    .tube(0.02, 0.02, 0.26, COLOR.steelDark, { at: [-0.12, 0.54, broken ? 0.26 : 0.2], turn: [broken ? 0.7 : 0, 0, 0], sides: 6 });
  for (const s of [-1, 1]) head.tube(0.1, 0.1, 0.08, COLOR.steel, { at: [0, 0.24, s * 0.32], turn: [HALF, 0, 0] });
  if (melee) for (const s of [-1, 1]) head.add(new THREE.ConeGeometry(0.08, 0.42, 8), COLOR.white, { at: [0.02, 0.5, s * 0.3], turn: [s * 0.6, 0, 0] });
  parts.head = at(head.done(), 0, 1.73, 0, body);
  parts.eyes = {};
  for (const [mood, color] of Object.entries({ normal: COLOR.yellow, angry: COLOR.red, dizzy: COLOR.white, off: '#3a4150' })) {
    const e = new Build();
    if (mood === 'dizzy') for (const s of [-1, 1]) e.box(0.03, 0.03, 0.15, color, { at: [0.3, 0.25, s * 0.12], turn: [0.8, 0, 0], lit: true }).box(0.03, 0.03, 0.15, color, { at: [0.3, 0.25, s * 0.12], turn: [-0.8, 0, 0], lit: true });
    else for (const s of [-1, 1]) if (!(broken && s === 1)) e.box(0.03, 0.09, 0.16, color, { at: [0.3, 0.25, s * 0.125], turn: [s * -0.28, 0, 0], lit: true });
    parts.eyes[mood] = at(e.done(false), 0, 0, 0, parts.head);
  }

  // Arme: Drehpunkt an der Schulter, hängen nach unten und werden nach vorn geschwenkt
  const fist = () => {
    const b = new Build().box(0.24, 0.42, 0.24, COLOR.graphite, { at: [0, -0.2, 0] });
    if (!melee) return b.box(0.3, 0.36, 0.3, main, { at: [0, -0.5, 0] }).box(0.24, 0.18, 0.24, light, { at: [0, -0.74, 0] }).done();
    b.box(0.46, 0.5, 0.46, COLOR.red, { at: [0, -0.62, 0] }).box(0.38, 0.12, 0.38, COLOR.graphite, { at: [0, -0.9, 0] });
    for (const x of [-0.12, 0.12]) for (const z of [-0.12, 0.12]) b.add(new THREE.ConeGeometry(0.06, 0.2, 8), COLOR.steel, { at: [x, -1.02, z], turn: [Math.PI, 0, 0] });
    return b.done();
  };
  parts.armL = at(fist(), 0, 1.52, -0.68, body);
  if (form.shots > 0) {
    parts.armR = at(new Build().box(0.24, 0.36, 0.24, COLOR.graphite, { at: [0, -0.16, 0] })
      .box(0.34, 0.42, 0.34, main, { at: [0, -0.46, 0] })
      .tube(0.13, 0.13, 0.46, COLOR.steel, { at: [0, -0.78, 0] })
      .tube(0.18, 0.18, 0.16, COLOR.graphite, { at: [0, -0.98, 0] })
      .tube(0.1, 0.1, 0.03, COLOR.orange, { at: [0, -1.06, 0], lit: true }).done(), 0, 1.5, 0.68, body);
    parts.charge = new THREE.Mesh(new THREE.SphereGeometry(0.2, 14, 10), new THREE.MeshBasicMaterial({ color: COLOR.red, transparent: true, opacity: 0.85, toneMapped: false }));
    parts.charge.position.y = -1.12;
    parts.charge.visible = false;
    parts.armR.add(parts.charge);
  } else parts.armR = at(fist(), 0, 1.52, 0.68, body);

  if (dodge) {
    parts.flames = new THREE.Group();
    for (const s of [-1, 1]) parts.flames.add(at(new Build().add(new THREE.ConeGeometry(0.12, 0.55, 10), COLOR.orange, { at: [0, -0.28, 0], turn: [Math.PI, 0, 0], lit: true }).add(new THREE.ConeGeometry(0.06, 0.34, 8), '#fff3b0', { at: [0, -0.19, 0], turn: [Math.PI, 0, 0], lit: true }).done(false), -0.63, 1.06, s * 0.2));
    body.add(parts.flames);
  }

  if (shield) {
    const a = ROBOT.shieldArc, R = 1.08, s = new THREE.Group();
    const glass = new THREE.CylinderGeometry(R, R, 1.95, 22, 1, true, HALF - a, a * 2);
    parts.shieldGlass = new THREE.MeshBasicMaterial({ color: COLOR.cyan, transparent: true, opacity: 0.3, side: THREE.DoubleSide, depthWrite: false });
    s.add(at(new THREE.Mesh(glass, parts.shieldGlass), 0, 1.32, 0));
    const frame = new Build(), stripe = 9;
    for (let i = 0; i < stripe; i++) {
      const k = -a + (i + 0.5) * ((2 * a) / stripe), w = (2 * a * R) / stripe;
      for (const y of [0.32, 2.32]) frame.box(0.1, 0.15, w * 1.03, i % 2 ? COLOR.graphite : COLOR.yellow, { at: [Math.cos(k) * R, y, Math.sin(k) * R], turn: [0, -k, 0], r: 0.015 });
    }
    for (const k of [-a, a]) frame.box(0.07, 2.0, 0.07, broken && k > 0 ? COLOR.rust : COLOR.steel, { at: [Math.cos(k) * R, 1.32, Math.sin(k) * R], turn: [0, -k, 0] });
    frame.box(0.62, 0.1, 0.1, COLOR.steelDark, { at: [0.76, 0.98, -0.45] }).box(0.06, 0.3, 0.3, COLOR.graphite, { at: [1.02, 0.98, -0.45] });
    s.add(frame.done());
    parts.shield = at(s, 0, 0, 0, body);
  }
  return parts;
}

// ---------- Waffen ----------
export const weaponModels = {
  rifle: () => new Build()
    .box(0.075, 0.12, 0.42, COLOR.graphite, { at: [0, 0, -0.1] })
    .box(0.085, 0.06, 0.3, COLOR.white, { at: [0, 0.05, -0.1], r: 0.012 })
    .box(0.06, 0.085, 0.3, COLOR.orange, { at: [0, 0, -0.4] })
    .tube(0.018, 0.018, 0.24, COLOR.steel, { at: [0, 0.01, -0.64], turn: [HALF, 0, 0] })
    .tube(0.03, 0.03, 0.08, COLOR.graphite, { at: [0, 0.01, -0.76], turn: [HALF, 0, 0] })
    .box(0.055, 0.2, 0.08, COLOR.orange, { at: [0, -0.14, -0.2], turn: [0.25, 0, 0] })
    .box(0.05, 0.16, 0.06, COLOR.graphite, { at: [0, -0.12, 0.05], turn: [-0.3, 0, 0] })
    .box(0.06, 0.11, 0.2, COLOR.white, { at: [0, -0.02, 0.2] })
    .box(0.05, 0.06, 0.16, COLOR.graphite, { at: [0, 0.11, -0.12] })
    .box(0.03, 0.03, 0.01, COLOR.cyan, { at: [0, 0.115, -0.035], lit: true }).done(false),
  pistol: () => new Build()
    .box(0.062, 0.075, 0.32, COLOR.white, { at: [0, 0.03, -0.14] })
    .box(0.056, 0.05, 0.26, COLOR.graphite, { at: [0, -0.02, -0.12] })
    .box(0.054, 0.19, 0.085, COLOR.graphite, { at: [0, -0.12, 0], turn: [-0.22, 0, 0] })
    .box(0.066, 0.02, 0.18, COLOR.orange, { at: [0, 0.035, -0.14] })
    .tube(0.017, 0.017, 0.05, COLOR.steel, { at: [0, 0.03, -0.315], turn: [HALF, 0, 0] })
    .box(0.012, 0.022, 0.02, COLOR.orange, { at: [0, 0.078, -0.28], lit: true }).done(false),
  scythe: () => {
    const s = new THREE.Shape();
    s.moveTo(0, 0.05); s.quadraticCurveTo(-0.34, 0.12, -0.66, -0.2); s.quadraticCurveTo(-0.36, -0.03, 0, -0.07); s.closePath();
    const edge = new THREE.Shape();
    edge.moveTo(-0.02, -0.062); edge.quadraticCurveTo(-0.36, -0.022, -0.66, -0.2); edge.quadraticCurveTo(-0.36, -0.05, -0.02, -0.09); edge.closePath();
    const o = { depth: 0.022, bevelEnabled: true, bevelSize: 0.004, bevelThickness: 0.004, bevelSegments: 1, curveSegments: 14 };
    return new Build()
      .tube(0.019, 0.019, 1.35, COLOR.graphite, { at: [0, 0.1, 0] })
      .tube(0.027, 0.027, 0.2, COLOR.orange, { at: [0, -0.18, 0] }).tube(0.027, 0.027, 0.16, COLOR.orange, { at: [0, 0.24, 0] })
      .box(0.09, 0.15, 0.07, COLOR.white, { at: [0, 0.76, 0] })
      .add(new THREE.ExtrudeGeometry(s, o), COLOR.steel, { at: [0, 0.78, -0.011] })
      .add(new THREE.ExtrudeGeometry(edge, { ...o, depth: 0.026 }), COLOR.cyan, { at: [0, 0.78, -0.013], lit: true }).done(false);
  },
  bomb: () => new Build()
    .add(new THREE.IcosahedronGeometry(0.095, 2), COLOR.graphite)
    .tube(0.099, 0.099, 0.034, COLOR.orange, { sides: 20, lit: true })
    .tube(0.036, 0.036, 0.05, COLOR.steel, { at: [0, 0.1, 0] })
    .box(0.02, 0.1, 0.035, COLOR.white, { at: [0.045, 0.09, 0], turn: [0, 0, -0.35] }).done(false),
  bow: () => {
    const b = new Build().box(0.045, 0.2, 0.055, COLOR.orange);
    for (const s of [-1, 1]) {
      b.box(0.036, 0.26, 0.045, COLOR.graphite, { at: [0, s * 0.2, 0.025], turn: [s * 0.22, 0, 0] })
        .box(0.03, 0.24, 0.036, COLOR.white, { at: [0, s * 0.42, 0.115], turn: [s * 0.52, 0, 0] })
        .box(0.034, 0.06, 0.044, COLOR.orange, { at: [0, s * 0.535, 0.185], turn: [s * 0.52, 0, 0] });
    }
    const g = b.done(false), string = new THREE.Line(new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(0, 0.53, 0.2), new THREE.Vector3(0, 0, 0.2), new THREE.Vector3(0, -0.53, 0.2)]), new THREE.LineBasicMaterial({ color: '#ffffff' }));
    const arrow = arrowModel();
    g.add(string, arrow);
    g.userData = { string, arrow };
    arrow.position.z = -0.14;
    return g;
  },
  shotgun: () => new Build()
    .box(0.085, 0.12, 0.34, COLOR.graphite, { at: [0, 0, -0.05] })
    .tube(0.03, 0.03, 0.56, COLOR.steelDark, { at: [0.031, 0.025, -0.48], turn: [HALF, 0, 0] })
    .tube(0.03, 0.03, 0.56, COLOR.steelDark, { at: [-0.031, 0.025, -0.48], turn: [HALF, 0, 0] })
    .box(0.1, 0.075, 0.24, COLOR.red, { at: [0, -0.045, -0.42] })
    .box(0.13, 0.05, 0.035, COLOR.white, { at: [0, 0.025, -0.73] })
    .box(0.055, 0.15, 0.07, COLOR.graphite, { at: [0, -0.11, 0.08], turn: [-0.35, 0, 0] })
    .box(0.065, 0.12, 0.26, COLOR.red, { at: [0, -0.04, 0.24], turn: [-0.16, 0, 0] }).done(false),
  sniper: () => new Build()
    .box(0.07, 0.1, 0.5, COLOR.white, { at: [0, 0, -0.1] })
    .box(0.05, 0.05, 0.36, COLOR.cobalt, { at: [0, -0.02, -0.46] })
    .tube(0.016, 0.02, 0.66, COLOR.graphite, { at: [0, 0.012, -0.74], turn: [HALF, 0, 0] })
    .box(0.055, 0.045, 0.1, COLOR.graphite, { at: [0, 0.012, -1.08] })
    .tube(0.036, 0.036, 0.26, COLOR.graphite, { at: [0, 0.115, -0.1], turn: [HALF, 0, 0] })
    .tube(0.046, 0.036, 0.07, COLOR.graphite, { at: [0, 0.115, -0.26], turn: [HALF, 0, 0] })
    .tube(0.03, 0.03, 0.006, COLOR.cyan, { at: [0, 0.115, 0.033], turn: [HALF, 0, 0], lit: true })
    .box(0.02, 0.04, 0.05, COLOR.graphite, { at: [0, 0.07, -0.1] })
    .box(0.045, 0.12, 0.07, COLOR.graphite, { at: [0, -0.09, -0.14] })
    .box(0.05, 0.15, 0.06, COLOR.graphite, { at: [0, -0.11, 0.09], turn: [-0.3, 0, 0] })
    .box(0.055, 0.13, 0.26, COLOR.cobalt, { at: [0, -0.02, 0.27] }).done(false),
  flare: () => new Build()
    .tube(0.046, 0.046, 0.24, COLOR.red, { at: [0, 0.03, -0.17], turn: [HALF, 0, 0] })
    .tube(0.054, 0.054, 0.04, COLOR.yellow, { at: [0, 0.03, -0.29], turn: [HALF, 0, 0] })
    .tube(0.032, 0.032, 0.006, '#ffd257', { at: [0, 0.03, -0.312], turn: [HALF, 0, 0], lit: true })
    .box(0.075, 0.1, 0.12, COLOR.red, { at: [0, 0.01, -0.02] })
    .box(0.055, 0.18, 0.08, COLOR.graphite, { at: [0, -0.12, 0.02], turn: [-0.25, 0, 0] }).done(false),
  smg: () => new Build()
    .box(0.075, 0.11, 0.3, COLOR.graphite, { at: [0, 0.01, -0.1] })
    .box(0.08, 0.035, 0.22, COLOR.cyan, { at: [0, 0.055, -0.1], r: 0.01 })
    .tube(0.024, 0.024, 0.12, COLOR.steelDark, { at: [0, 0.015, -0.3], turn: [HALF, 0, 0] })
    .box(0.045, 0.26, 0.055, COLOR.white, { at: [0, -0.16, -0.16] })
    .box(0.05, 0.16, 0.065, COLOR.graphite, { at: [0, -0.11, 0.03], turn: [-0.25, 0, 0] })
    .box(0.02, 0.02, 0.18, COLOR.steel, { at: [0, 0.02, 0.12] }).box(0.05, 0.1, 0.025, COLOR.steel, { at: [0, -0.01, 0.21] }).done(false),
  revolver: () => new Build()
    .tube(0.024, 0.026, 0.3, COLOR.steel, { at: [0, 0.04, -0.28], turn: [HALF, 0, 0] })
    .box(0.03, 0.03, 0.28, COLOR.steelDark, { at: [0, 0.005, -0.26] })
    .tube(0.052, 0.052, 0.12, COLOR.steelDark, { at: [0, 0.02, -0.08], turn: [HALF, 0, 0], sides: 6 })
    .box(0.05, 0.11, 0.17, COLOR.steel, { at: [0, 0.02, -0.06] })
    .box(0.024, 0.05, 0.03, COLOR.graphite, { at: [0, 0.09, 0.03], turn: [0.5, 0, 0] })
    .box(0.05, 0.19, 0.08, COLOR.rust, { at: [0, -0.11, 0.04], turn: [-0.35, 0, 0] })
    .box(0.01, 0.022, 0.02, COLOR.orange, { at: [0, 0.075, -0.41], lit: true }).done(false),
  knife: () => blade([[0, 0.06], [0.055, 0.06], [0.06, 0.26], [0, 0.4], [-0.012, 0.06]], new Build()
    .box(0.045, 0.16, 0.034, COLOR.graphite, { at: [0.02, -0.04, 0] }).box(0.1, 0.028, 0.045, COLOR.orange, { at: [0.022, 0.048, 0] })),
  katana: () => blade([[-0.018, 0.1], [0.03, 0.1], [0.024, 0.5], [-0.03, 0.96], [-0.075, 1.06], [-0.06, 0.92], [-0.012, 0.5]], new Build()
    .tube(0.019, 0.019, 0.3, COLOR.graphite, { at: [0.004, -0.06, 0] }).tube(0.055, 0.055, 0.016, COLOR.yellow, { at: [0.004, 0.095, 0] })
    .tube(0.022, 0.022, 0.03, COLOR.red, { at: [0.004, -0.15, 0] }).tube(0.022, 0.022, 0.03, COLOR.red, { at: [0.004, 0.02, 0] })),
  chainsaw: () => {
    const b = new Build()
      .box(0.17, 0.18, 0.3, COLOR.orange, { at: [0, 0, 0] }).box(0.18, 0.06, 0.2, COLOR.graphite, { at: [0, 0.06, 0.02] })
      .box(0.03, 0.035, 0.24, COLOR.graphite, { at: [0, 0.17, 0] }).box(0.03, 0.1, 0.03, COLOR.graphite, { at: [0, 0.12, -0.11] }).box(0.03, 0.1, 0.03, COLOR.graphite, { at: [0, 0.12, 0.11] })
      .box(0.024, 0.13, 0.66, COLOR.steel, { at: [0, -0.01, -0.46], r: 0.01 });
    for (let i = 0; i < 9; i++) for (const s of [-1, 1]) b.box(0.034, 0.03, 0.036, COLOR.white, { at: [0, -0.01 + s * 0.07, -0.2 - i * 0.068], r: 0.004 });
    return b.done(false);
  },
  smoke: () => new Build()
    .tube(0.062, 0.062, 0.2, COLOR.steelDark).tube(0.065, 0.065, 0.045, COLOR.cyan, { at: [0, 0.02, 0] })
    .tube(0.03, 0.045, 0.05, COLOR.steel, { at: [0, 0.12, 0] }).box(0.02, 0.12, 0.034, COLOR.white, { at: [0.058, 0.08, 0], turn: [0, 0, -0.2] }).done(false),
  medkit: () => new Build()
    .box(0.34, 0.24, 0.13, COLOR.white).box(0.35, 0.03, 0.14, COLOR.graphite, { at: [0, 0.03, 0] }).box(0.13, 0.03, 0.04, COLOR.graphite, { at: [0, 0.15, 0] })
    .box(0.13, 0.042, 0.02, '#35d07f', { at: [0, -0.03, 0.066], lit: true, r: 0.004 }).box(0.042, 0.13, 0.02, '#35d07f', { at: [0, -0.03, 0.066], lit: true, r: 0.004 }).done(false),
  frost: () => new Build()
    .box(0.09, 0.13, 0.3, COLOR.white, { at: [0, 0, -0.06] }).tube(0.05, 0.05, 0.22, '#7fe6ff', { at: [0, 0.1, -0.05], turn: [HALF, 0, 0], lit: true })
    .tube(0.055, 0.055, 0.03, COLOR.graphite, { at: [0, 0.1, 0.07], turn: [HALF, 0, 0] }).tube(0.055, 0.055, 0.03, COLOR.graphite, { at: [0, 0.1, -0.17], turn: [HALF, 0, 0] })
    .tube(0.075, 0.03, 0.16, COLOR.cobalt, { at: [0, 0, -0.32], turn: [-HALF, 0, 0] }).tube(0.05, 0.05, 0.01, '#c9f7ff', { at: [0, 0, -0.402], turn: [HALF, 0, 0], lit: true })
    .box(0.05, 0.16, 0.065, COLOR.graphite, { at: [0, -0.13, 0.03], turn: [-0.25, 0, 0] }).done(false),
};

export function arrowModel() {
  return new Build().tube(0.008, 0.008, 0.62, COLOR.wood, { turn: [HALF, 0, 0], sides: 6 })
    .add(new THREE.ConeGeometry(0.022, 0.07, 8), COLOR.cyan, { at: [0, 0, -0.34], turn: [-HALF, 0, 0], lit: true })
    .box(0.004, 0.05, 0.09, COLOR.orange, { at: [0, 0, 0.27], r: 0.001 }).box(0.05, 0.004, 0.09, COLOR.orange, { at: [0, 0, 0.27], r: 0.001 }).done(false);
}

// Flache Klinge aus einem Umriss, Schneide links.
function blade(points, rest) {
  const s = new THREE.Shape(points.map(([x, y]) => new THREE.Vector2(x, y)));
  return rest.add(new THREE.ExtrudeGeometry(s, { depth: 0.008, bevelEnabled: true, bevelSize: 0.004, bevelThickness: 0.004, bevelSegments: 1 }), '#dfe7f2', { at: [0, 0, -0.004] }).done(false);
}

const JACKET = '#20242e', GLOVE = COLOR.orange;
export function buildArm() {
  return new Build().box(0.105, 0.105, 0.36, JACKET, { at: [0, 0, 0.26] }).box(0.11, 0.03, 0.1, COLOR.white, { at: [0, 0.045, 0.2], r: 0.01 }).box(0.1, 0.1, 0.13, GLOVE, { at: [0, 0, 0.03] }).done(false);
}

// Die Spielfigur sieht man nur, wenn sie eliminiert wird, und im Menü.
export function buildAvatar() {
  const root = new THREE.Group(), parts = { root };
  const leg = () => new Build().box(0.27, 0.62, 0.27, '#39425a', { at: [0, -0.31, 0] }).box(0.34, 0.16, 0.29, COLOR.white, { at: [0.03, -0.68, 0] }).done();
  parts.legL = at(leg(), 0, 0.76, -0.15, root);
  parts.legR = at(leg(), 0, 0.76, 0.15, root);
  at(new Build().box(0.32, 0.66, 0.58, JACKET, { at: [0, 1.08, 0] }).box(0.34, 0.12, 0.59, COLOR.orange, { at: [0, 1.16, 0], r: 0.02 }).box(0.18, 0.44, 0.4, COLOR.orange, { at: [-0.22, 1.12, 0] }).done(), 0, 0, 0, root);
  const arm = () => new Build().box(0.2, 0.5, 0.2, JACKET, { at: [0, -0.2, 0] }).box(0.19, 0.16, 0.19, GLOVE, { at: [0, -0.52, 0] }).done();
  parts.armL = at(arm(), 0, 1.33, -0.4, root);
  parts.armR = at(arm(), 0, 1.33, 0.4, root);
  parts.head = at(new Build().box(0.38, 0.38, 0.4, COLOR.white, { at: [0, 0.2, 0], r: 0.09 }).box(0.08, 0.17, 0.34, '#0c0f16', { at: [0.17, 0.21, 0] }).box(0.02, 0.03, 0.28, COLOR.orange, { at: [0.212, 0.25, 0], lit: true }).box(0.4, 0.05, 0.09, COLOR.orange, { at: [0, 0.4, 0] }).done(), 0, 1.44, 0, root);
  // Die Waffe zeigt nach -z, der Arm hängt nach unten: beides zusammen ergibt „nach vorn“.
  parts.gun = weaponModels.rifle();
  parts.gun.rotation.set(-HALF, -HALF, 0, 'YXZ');
  parts.gun.position.set(0.1, -0.62, 0);
  parts.armR.add(parts.gun);
  return parts;
}

// Rampe als Keil. Maße in Metern, Ursprung in der Mitte am Boden, steigt in Richtung `up`.
export function buildRamp(w, h, d, up, topMaterial, sideMaterial) {
  const alongX = up[1] === 'x', len = alongX ? w : d, wide = alongX ? d : w, L = len / 2, B = wide / 2;
  // Gebaut mit Anstieg nach +x, danach gedreht.
  const quad = (points, uvs) => {
    const g = new THREE.BufferGeometry(), order = points.length === 4 ? [0, 1, 2, 0, 2, 3] : [0, 1, 2];
    g.setAttribute('position', new THREE.Float32BufferAttribute(order.flatMap((i) => points[i]), 3));
    g.setAttribute('uv', new THREE.Float32BufferAttribute(order.flatMap((i) => uvs[i]), 2));
    g.computeVertexNormals();
    return g;
  };
  const square = [[0, 0], [1, 0], [1, 1], [0, 1]], group = new THREE.Group();
  const parts = [
    [quad([[-L, 0, -B], [-L, 0, B], [L, h, B], [L, h, -B]], square), topMaterial],
    [quad([[-L, 0, B], [L, 0, B], [L, h, B]], square), sideMaterial],
    [quad([[L, 0, -B], [-L, 0, -B], [L, h, -B]], square), sideMaterial],
    [quad([[L, 0, B], [L, 0, -B], [L, h, -B], [L, h, B]], square), sideMaterial],
  ];
  for (const [geometry, material] of parts) {
    const m = new THREE.Mesh(geometry, material);
    m.castShadow = m.receiveShadow = true;
    group.add(m);
  }
  group.rotation.y = { '+x': 0, '-x': Math.PI, '+y': -HALF, '-y': HALF }[up];
  return group;
}

// ---------- Oberflächen ----------
function texture(size, draw, repeat = null) {
  const c = document.createElement('canvas');
  c.width = c.height = size;
  draw(c.getContext('2d'), size);
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace;
  t.anisotropy = 4;
  if (repeat) { t.wrapS = t.wrapT = THREE.RepeatWrapping; t.repeat.set(...repeat); }
  return t;
}
const grain = (g, s, n, a) => { for (let i = 0; i < n; i++) { g.fillStyle = Math.random() < 0.5 ? `rgba(0,0,0,${a})` : `rgba(255,255,255,${a})`; g.fillRect(Math.random() * s, Math.random() * s, 2 + Math.random() * 3, 1 + Math.random() * 2); } };

export const surfaces = {
  floor: () => texture(512, (g, s) => {
    g.fillStyle = '#a7afbb'; g.fillRect(0, 0, s, s);
    for (let i = 0; i < 4; i++) { g.fillStyle = ['#abb3bf', '#a3abb8', '#a9b0bc', '#a5adba'][i]; g.fillRect((i % 2) * s / 2, Math.floor(i / 2) * s / 2, s / 2, s / 2); }
    grain(g, s, 2600, 0.035);
    g.strokeStyle = '#858e9d'; g.lineWidth = 4; for (const v of [0, s / 2, s]) { g.beginPath(); g.moveTo(v, 0); g.lineTo(v, s); g.moveTo(0, v); g.lineTo(s, v); g.stroke(); }
    g.strokeStyle = '#c3cad4'; g.lineWidth = 1.5; for (const v of [4, s / 2 + 4]) { g.beginPath(); g.moveTo(v, 0); g.lineTo(v, s); g.moveTo(0, v); g.lineTo(s, v); g.stroke(); }
  }, [7.5, 5]),
  crate: () => texture(256, (g, s) => {
    g.fillStyle = '#b48152'; g.fillRect(0, 0, s, s);
    for (let i = 0; i < 5; i++) { g.fillStyle = ['#b98657', '#ab784a', '#b58253', '#a87547', '#bb895b'][i]; g.fillRect(0, i * s / 5, s, s / 5 - 3); g.fillStyle = '#6b4527'; g.fillRect(0, (i + 1) * s / 5 - 3, s, 3); }
    grain(g, s, 1100, 0.06);
    g.strokeStyle = '#8d5f38'; g.lineWidth = 30; g.strokeRect(15, 15, s - 30, s - 30);
    g.beginPath(); g.moveTo(24, s - 24); g.lineTo(s - 24, 24); g.stroke();
    g.strokeStyle = '#6b4527'; g.lineWidth = 2; g.strokeRect(30, 30, s - 60, s - 60); g.strokeRect(1, 1, s - 2, s - 2);
    g.fillStyle = '#d5dae2'; for (const x of [14, s - 14]) for (const y of [14, s - 14]) { g.beginPath(); g.arc(x, y, 4.5, 0, 7); g.fill(); }
  }),
  container: () => texture(256, (g, s) => {
    g.fillStyle = '#fff'; g.fillRect(0, 0, s, s);
    for (let x = 0; x < s; x += 32) { const l = g.createLinearGradient(x, 0, x + 32, 0); l.addColorStop(0, '#fff'); l.addColorStop(0.3, '#fff'); l.addColorStop(0.42, '#9aa0ab'); l.addColorStop(0.7, '#c4c8d0'); l.addColorStop(0.85, '#fff'); g.fillStyle = l; g.fillRect(x, 0, 32, s); }
    g.fillStyle = '#7d8390'; g.fillRect(0, 0, s, 13); g.fillRect(0, s - 13, s, 13);
    g.fillStyle = '#e7eaf0'; g.fillRect(0, 3, s, 4); g.fillRect(0, s - 10, s, 4);
    grain(g, s, 500, 0.05);
  }),
  // Metallrampe mit Trittleisten, orangefarbenen Rändern und Pfeilen bergauf (v = 1 ist oben).
  ramp: () => texture(512, (g, s) => {
    g.fillStyle = '#5a6475'; g.fillRect(0, 0, s, s);
    for (let y = 8; y < s; y += 32) { g.fillStyle = '#77839a'; g.fillRect(48, y, s - 96, 9); g.fillStyle = '#414a59'; g.fillRect(48, y + 9, s - 96, 4); }
    g.strokeStyle = '#ffffff'; g.lineWidth = 26; g.lineJoin = 'miter';
    for (const y of [130, 300, 470]) { g.beginPath(); g.moveTo(s * 0.36, y); g.lineTo(s / 2, y - 62); g.lineTo(s * 0.64, y); g.stroke(); }
    g.fillStyle = '#ff7a1c'; g.fillRect(0, 0, 36, s); g.fillRect(s - 36, 0, 36, s);
    grain(g, s, 1500, 0.05);
  }),
  // Dach eines Containers: Riffelblech mit gelb-schwarzer Kante, damit man sieht, wo es hinuntergeht.
  roof: (w, d, color) => {
    const c = document.createElement('canvas'), px = 90;
    c.width = w * px; c.height = d * px;
    const g = c.getContext('2d'), e = 13;
    g.fillStyle = color; g.fillRect(0, 0, c.width, c.height);
    g.fillStyle = 'rgba(0,0,0,.16)'; for (let x = 0; x < c.width; x += 24) g.fillRect(x, 0, 9, c.height);
    g.fillStyle = 'rgba(255,255,255,.13)'; for (let x = 9; x < c.width; x += 24) g.fillRect(x, 0, 4, c.height);
    g.fillStyle = '#ffc21a'; g.fillRect(0, 0, c.width, e); g.fillRect(0, c.height - e, c.width, e); g.fillRect(0, 0, e, c.height); g.fillRect(c.width - e, 0, e, c.height);
    const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 4; return t;
  },
  wall: () => texture(512, (g, s) => {
    g.fillStyle = '#dde3ec'; g.fillRect(0, 0, s, s);
    g.fillStyle = '#cbd3df'; g.fillRect(0, s * 0.72, s, s * 0.28);
    g.fillStyle = '#3a455c'; g.fillRect(0, s * 0.9, s, s * 0.1);
    g.fillStyle = '#ff7a1c'; g.fillRect(0, s * 0.69, s, s * 0.03);
    g.strokeStyle = '#a9b4c5'; g.lineWidth = 5; g.strokeRect(2, 2, s - 4, s - 4);
    g.fillStyle = '#9aa6b8'; for (const x of [26, s - 26]) for (const y of [26, s * 0.62]) { g.beginPath(); g.arc(x, y, 6, 0, 7); g.fill(); }
    grain(g, s, 900, 0.025);
  }),
  sky: () => {
    const t = texture(256, (g, s) => { const l = g.createLinearGradient(0, 0, 0, s); l.addColorStop(0, '#2f7fd8'); l.addColorStop(0.36, '#7dbcf0'); l.addColorStop(0.5, '#dcebf7'); l.addColorStop(1, '#c3cfdc'); g.fillStyle = l; g.fillRect(0, 0, s, s); });
    return t;
  },
  text: (words, color) => {
    const c = document.createElement('canvas'); c.width = 1024; c.height = 160;
    const g = c.getContext('2d'); g.font = 'italic 800 128px Barlow, sans-serif'; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillStyle = color; g.fillText(words, 512, 86);
    const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 4; return t;
  },
};
export { THREE };
