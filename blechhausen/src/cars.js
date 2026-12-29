// Autos: Werte und Modelle. Alle Modelle entstehen aus Seitenprofilen im Code.
'use strict';

// top in m/s, acc in m/s², grip = Seitenhalt, turn = Lenkrate in rad/s
const CARS = [
  { id: 'rost', name: 'Rostlaube', price: 0, top: 23, acc: 9, grip: 4.2, turn: 2.0, color: '#b5623a', body: 'hatch', perk: 'Klappert, aber fährt.' },
  { id: 'knirps', name: 'Knirps', price: 800, top: 26, acc: 12, grip: 6.5, turn: 2.6, color: '#e9d9a8', body: 'mini', perk: 'Winzig und sehr wendig.' },
  { id: 'taxi', name: 'Taxi', price: 2000, top: 30, acc: 13, grip: 5.6, turn: 2.2, color: '#f6c915', body: 'sedan', perk: 'Doppelter Lohn für jeden Fahrgast.' },
  { id: 'pickup', name: 'Packesel', price: 4000, top: 32, acc: 15, grip: 5.0, turn: 2.1, color: '#2f6f8f', body: 'pickup', perk: 'Schwer: schiebt andere Autos zur Seite.', mass: 2 },
  { id: 'rallye', name: 'Rallyekiste', price: 6500, top: 36, acc: 19, grip: 7.0, turn: 2.6, color: '#1f55c4', body: 'rally', perk: 'Doppelter Bonus fürs Driften.' },
  { id: 'polizei', name: 'Streifenwagen', price: 10000, top: 40, acc: 20, grip: 6.4, turn: 2.3, color: '#f4f6f7', body: 'police', perk: 'Mit Blaulicht macht der Verkehr Platz.' },
  { id: 'muskel', name: 'Donnerkeil', price: 15000, top: 45, acc: 25, grip: 4.4, turn: 2.2, color: '#c3161c', body: 'muscle', perk: 'Viel Kraft, schwänzelt gern.' },
  { id: 'monster', name: 'Monstertruck', price: 22000, top: 38, acc: 24, grip: 5.4, turn: 2.2, color: '#5fae2b', body: 'monster', perk: 'Walzt den Verkehr platt. Gibt Geld!', mass: 6 },
  { id: 'sport', name: 'Pfeilschnell', price: 35000, top: 52, acc: 30, grip: 7.6, turn: 2.4, color: '#ff6a00', body: 'sport', perk: 'Klebt in der Kurve.' },
  { id: 'formel', name: 'Formelflitzer', price: 60000, top: 58, acc: 38, grip: 9.5, turn: 2.7, color: '#d4123c', body: 'formula', perk: 'Lädt den Turbo doppelt so schnell.' },
  { id: 'rakete', name: 'Raketenauto', price: 100000, top: 64, acc: 46, grip: 7.0, turn: 2.4, color: '#e8ecef', body: 'rocket', perk: 'Der Turbo ist eine echte Rakete.' },
  { id: 'gold', name: 'Goldstück', price: 180000, top: 62, acc: 42, grip: 8.8, turn: 2.6, color: '#e0a920', body: 'gold', perk: 'Alles Geld zählt doppelt.' },
];
const PAINTS = [null, '#c3161c', '#ff6a00', '#f6c915', '#3aa345', '#12a5a0', '#1f55c4', '#7a3cc2', '#ec5fa3', '#f4f6f7', '#22262b'];

// Seitenprofile: z nach vorn, y nach oben. top läuft von vorn nach hinten,
// cab = [z vorn unten, z vorn oben, z hinten oben, z hinten unten, y unten, y oben, Verjüngung]
const BODIES = {
  hatch: { L: 3.9, W: 1.75, g: .28, r: .34, zf: 1.22, zr: -1.2, top: [[1.95, .5], [1.9, .78], [1.0, .98], [-1.8, 1.0], [-1.95, .6]], cab: [1.05, .4, -1.35, -1.75, .95, 1.55, .16] },
  mini: { L: 3.2, W: 1.65, g: .26, r: .32, zf: 1.0, zr: -1.0, top: [[1.6, .45], [1.5, .78], [1.1, .95], [-1.3, .98], [-1.55, .8], [-1.6, .45]], cab: [.95, .35, -.85, -1.4, .92, 1.6, .22] },
  sedan: { L: 4.6, W: 1.85, g: .28, r: .36, zf: 1.45, zr: -1.4, top: [[2.3, .5], [2.22, .8], [1.2, .98], [-1.5, 1.0], [-2.2, .98], [-2.3, .55]], cab: [1.2, .45, -.95, -1.65, .95, 1.5, .18] },
  pickup: { L: 5.1, W: 2.0, g: .42, r: .44, zf: 1.6, zr: -1.6, top: [[2.55, .6], [2.5, 1.05], [1.3, 1.2], [-.55, 1.2], [-.56, 1.22], [-2.5, 1.22], [-2.55, .7]], cab: [1.35, .75, -.4, -.6, 1.15, 1.85, .16] },
  rally: { L: 4.0, W: 1.85, g: .3, r: .37, zf: 1.25, zr: -1.25, top: [[2.0, .48], [1.95, .78], [1.0, .97], [-1.75, 1.02], [-2.0, .6]], cab: [1.0, .35, -1.25, -1.75, .93, 1.5, .18] },
  muscle: { L: 4.8, W: 1.95, g: .26, r: .4, zf: 1.55, zr: -1.4, top: [[2.4, .5], [2.35, .84], [.8, .98], [-1.4, 1.04], [-2.35, 1.0], [-2.4, .55]], cab: [.7, 0, -.9, -1.9, .95, 1.4, .2] },
  monster: { L: 4.7, W: 2.0, g: 1.25, r: .95, zf: 1.6, zr: -1.6, arch: .55, wx: 1.25, wy: .95, ww: .85, top: [[2.35, 1.4], [2.3, 1.85], [1.2, 2.0], [-.7, 2.0], [-2.3, 2.02], [-2.35, 1.5]], cab: [1.2, .6, -.5, -.7, 1.95, 2.7, .16] },
  sport: { L: 4.5, W: 2.0, g: .2, r: .38, zf: 1.4, zr: -1.35, top: [[2.25, .34], [2.1, .5], [1.0, .82], [.2, .88], [-1.6, 1.0], [-2.2, .92], [-2.25, .45]], cab: [.95, -.1, -.75, -1.9, .8, 1.2, .26] },
  rocket: { L: 5.4, W: 1.8, g: .24, r: .38, zf: 1.7, zr: -1.7, top: [[2.7, .34], [2.4, .52], [1.2, .85], [-1.8, .98], [-2.4, .9], [-2.6, .5]], cab: [.95, .2, -.5, -1.3, .8, 1.3, .34] },
};
BODIES.police = BODIES.sedan; BODIES.gold = BODIES.sport;

function carBodyParts(kind, color) {
  const paint = new Batch(), trim = new Batch(), wheel = new Batch();
  const cyl = (r, w, n = 18) => new THREE.CylinderGeometry(r, r, w, n);
  const B = BODIES[kind];
  const Q = Math.PI / 2;
  const mk = (r, w) => {
    wheel.at(cyl(r, w), 0, 0, 0, '#17191c', 0, 0, Q);
    wheel.at(cyl(r * .62, w + .03), 0, 0, 0, kind === 'gold' ? '#e8c060' : '#c9cfd4', 0, 0, Q);
    wheel.at(cyl(r * .5, w + .04), 0, 0, 0, '#3a3f45', 0, 0, Q);
    for (let i = 0; i < 5; i++) wheel.at(Batch.unit, 0, 0, 0, '#dfe4e8', i * TAU / 10, 0, 0, w + .06, r * 1.1, r * .16);
  };

  if (kind === 'formula') {
    const nose = new THREE.CylinderGeometry(.16, .42, 2.3, 10);
    paint.at(nose, 0, .46, 1.35, color, Q);
    paint.box(0, .22, -.6, .9, .55, 2.6, color);
    paint.box(.62, .2, -.5, .5, .42, 1.7, color); paint.box(-.62, .2, -.5, .5, .42, 1.7, color);
    paint.box(0, .75, -1.0, .36, .55, 1.3, color);
    trim.box(0, .74, .25, .56, .1, .9, '#15171a');
    trim.at(new THREE.SphereGeometry(.2, 12, 10), 0, .98, .0, '#ffd400');
    trim.at(new THREE.TorusGeometry(.36, .045, 6, 14, Math.PI), 0, .82, .25, '#22262b', -.25);
    paint.box(0, .18, 2.45, 2.0, .07, .5, color); trim.box(1.0, .15, 2.45, .05, .28, .6, '#22262b'); trim.box(-1.0, .15, 2.45, .05, .28, .6, '#22262b');
    paint.box(0, 1.12, -2.1, 1.5, .07, .5, color); trim.box(.75, .5, -2.1, .06, .75, .6, '#22262b'); trim.box(-.75, .5, -2.1, .06, .75, .6, '#22262b');
    trim.box(0, .42, 0, 1.75, .06, 3.3, '#2b2f34'); trim.box(0, .42, 1.55, 1.7, .05, .08, '#2b2f34');
    trim.box(0, .5, -1.95, .24, .12, .06, '#ff2a1c');
    paint.box(0, .72, 1.2, .3, .03, 1.2, '#ffffff', 0, .1);
    mk(.42, .46);
    return { paint, trim, wheel, wheels: [[.92, .42, 1.6], [-.92, .42, 1.6], [.92, .42, -1.65], [-.92, .42, -1.65]], L: 5, W: 2.1, H: 1.2, exhaust: [[0, .55, -2.2]] };
  }

  // Unterkörper mit Radausschnitten
  const s = new THREE.Shape(), ar = B.arch || B.r + .07, H = B.L / 2;
  s.moveTo(-H + .08, B.g);
  s.lineTo(B.zr - ar, B.g); s.absarc(B.zr, B.g + .02, ar, Math.PI, 0, true);
  s.lineTo(B.zf - ar, B.g); s.absarc(B.zf, B.g + .02, ar, Math.PI, 0, true);
  s.lineTo(H - .08, B.g);
  for (const [z, y] of B.top) s.lineTo(z, y);
  s.closePath();
  const extrude = (shape, w, bevel) => {
    const g = new THREE.ExtrudeGeometry(shape, { depth: w - bevel * 2, bevelEnabled: bevel > 0, bevelSize: bevel, bevelThickness: bevel, bevelSegments: 2, curveSegments: 10 });
    g.rotateY(-Math.PI / 2); g.translate(w / 2 - bevel, 0, 0);
    return g;
  };
  const I = new THREE.Matrix4();
  paint.geo(extrude(s, B.W, .07), I, color);
  trim.box(0, B.g + .04, 0, B.W - .34, .35, B.L - .5, '#101214');

  // Kabine: Glas, darüber Dach und Holme in Wagenfarbe, nach oben schmaler
  const [z0, z1, z2, z3, y0, y1, tp] = B.cab;
  const taper = g => {
    const P = g.attributes.position;
    for (let i = 0; i < P.count; i++) P.setX(i, P.getX(i) * (1 - tp * clamp((P.getY(i) - y0) / (y1 - y0), 0, 1.2)));
    g.computeVertexNormals(); return g;
  };
  const poly = pts => { const q = new THREE.Shape(); pts.forEach(([a, b], i) => i ? q.lineTo(a, b) : q.moveTo(a, b)); q.closePath(); return q; };
  const cw = B.W - .16;
  trim.geo(taper(extrude(poly([[z3, y0], [z0, y0], [z1, y1], [z2, y1]]), cw, .03)), I, '#1a2733');
  const roofT = .07;
  paint.geo(taper(extrude(poly([[z2 - .1, y1 - .02], [z1 + .08, y1 - .02], [z1 - .02, y1 + roofT], [z2 + .02, y1 + roofT]]), cw + .05, .02)), I, color);
  const pillar = (a, b, w) => paint.geo(taper(extrude(poly([[a - w, y0], [a + w, y0], [b + w, y1], [b - w, y1]]), cw + .035, 0)), I, color);
  const mid = (z0 + z3) / 2 + .05;
  if (kind !== 'pickup' && kind !== 'monster') pillar(mid, (z1 + z2) / 2, .05);
  // A- und C-Säulen nur an den Kanten, damit die Scheiben frei bleiben
  for (const sx of [1, -1]) for (const [a, b] of [[z0, z1], [z3, z2]]) {
    const len = Math.hypot(b - a, y1 - y0), x0 = cw / 2 - .02, x1 = x0 * (1 - tp);
    const g = new THREE.BoxGeometry(.08, len, .09);
    const m = new THREE.Matrix4().lookAt(new THREE.Vector3(sx * x0, y0, a), new THREE.Vector3(sx * x1, y1, b), new THREE.Vector3(1, 0, 0));
    m.multiply(new THREE.Matrix4().makeRotationX(Q)); m.setPosition(sx * (x0 + x1) / 2, (y0 + y1) / 2, (a + b) / 2);
    paint.geo(g, m, color);
  }

  // Leuchten, Stoßstangen, Spiegel, Türgriffe, Kennzeichen
  const fz = B.top[0][0], fy = (B.top[0][1] + B.top[1][1]) / 2, bz = B.top.at(-1)[0], by = (B.top.at(-1)[1] + B.top.at(-2)[1]) / 2;
  for (const sx of [1, -1]) {
    if (kind === 'mini' || kind === 'hatch') trim.at(cyl(.15, .1), sx * (B.W / 2 - .3), fy + .06, fz + .03, '#fff6d8', Q);
    else trim.box(sx * (B.W / 2 - .33), fy - .06, fz - .02, .44, .13, .12, '#fff6d8');
    trim.box(sx * (B.W / 2 - .28), by - .08, bz - .01, .36, .15, .12, '#d3170f');
    paint.box(sx * (B.W / 2 + .06), y0 + .02, z0 - .22, .2, .13, .1, color);
    trim.box(sx * (B.W / 2 + .005), y0 - .17, mid - .35, .03, .04, .2, '#c9cfd4');
  }
  const dark = kind === 'hatch' || kind === 'pickup' || kind === 'rally' || kind === 'monster' ? '#24282c' : '#c9cfd4';
  trim.box(0, B.g + .03, H - .06, B.W - .1, .17, .2, dark); trim.box(0, B.g + .03, -H + .06, B.W - .1, .17, .2, dark);
  trim.box(0, fy - .1, fz - .0, B.W * .36, .15, .1, '#14171a');
  trim.box(0, B.g + .2, -H - .02, .5, .12, .04, '#fbfbf5'); trim.box(0, B.g + .04, H + .04, .5, .12, .03, '#fbfbf5');

  const exhaust = [[.45, B.g + .05, -H - .1], [-.45, B.g + .05, -H - .1]];
  const wing = (y, z, w, c = color) => { paint.box(0, y, z, w, .06, .4, c); for (const q of [1, -1]) trim.box(q * w * .34, y - .3, z + .05, .06, .32, .22, '#1b1e21'); };
  const stripes = (c, x = .22, w = .2) => { // Rallyestreifen über Haube, Dach und Heck
    for (const q of [x, -x]) {
      for (let i = 1; i < B.top.length - 2; i++) {
        const [a, ya] = B.top[i], [b, yb] = B.top[i + 1], len = Math.hypot(a - b, ya - yb);
        paint.at(Batch.unit, q, (ya + yb) / 2 + .075, (a + b) / 2, c, Math.atan2(yb - ya, a - b), 0, 0, w, .012, len);
      }
      paint.box(q, y1 + roofT + .02, (z1 + z2) / 2, w, .012, z1 - z2 - .05, c);
    }
  };

  if (kind === 'hatch') { // Rostflecken, eine andersfarbige Tür
    for (const [x, y, z, w, h] of [[1, .5, 1.7, .3, .2], [1, .45, -.1, .5, .15], [-1, .5, -1.7, .3, .3], [-1, .6, .6, .3, .2]]) paint.box(x * (B.W / 2 + .001), y, z, .015, h, w, '#5d2f1b');
    paint.box(-(B.W / 2 + .004), .42, -.1, .012, .5, .95, '#8a9a98');
    trim.box(.3, y1 + .1, -.4, .9, .16, .7, '#7c5a36'); trim.box(.3, y1 + .1, -.4, .06, .175, .72, '#3c2c1c');
  }
  if (kind === 'mini') { stripes('#c3161c', 0, .34); trim.box(0, y1 + .16, -.3, .9, .22, .5, '#a8703d'); trim.box(.25, y1 + .16, -.3, .06, .24, .52, '#5a3517'); trim.box(-.25, y1 + .16, -.3, .06, .24, .52, '#5a3517'); }
  if (kind === 'sedan') {
    trim.box(0, y1 + .09, -.25, .75, .22, .26, '#fff6d0'); trim.box(0, y1 + .14, -.25, .5, .1, .28, '#22262b');
    for (const q of [1, -1]) for (let i = 0; i < 14; i++) trim.box(q * (B.W / 2 + .004), .66 + (i % 2) * .08, 1.0 - i * .16, .012, .08, .16, '#17191c');
  }
  if (kind === 'police') {
    trim.box(0, y1 + .07, -.2, 1.25, .06, .3, '#2b2f34');
    for (const q of [1, -1]) { paint.box(q * (B.W / 2 + .003), .52, -.1, .012, .32, 2.7, '#1f55c4'); paint.box(q * (B.W / 2 + .006), .62, -.1, .012, .05, 2.7, '#e6f23a'); }
    paint.box(0, .955, 1.6, 1.4, .03, .5, '#1f55c4', 0, .17);
  }
  if (kind === 'pickup') {
    trim.box(0, 1.2, -1.55, 1.7, .04, 1.8, '#1b1e21');
    for (const q of [1, -1]) paint.box(q * .93, 1.18, -1.55, .12, .22, 1.95, color);
    paint.box(0, 1.18, -2.47, 1.9, .22, .1, color);
    trim.box(.3, 1.22, -1.2, .8, .55, .7, '#a8703d'); trim.box(-.45, 1.22, -1.9, .6, .4, .6, '#7d8c3a');
    trim.at(new THREE.TorusGeometry(.8, .05, 6, 12, Math.PI), 0, 1.25, -.68, '#c9cfd4');
  }
  if (kind === 'rally') {
    wing(1.62, -1.8, 1.7, '#ffffff'); stripes('#ffffff', .32, .24);
    for (const x of [-.55, -.2, .2, .55]) trim.at(cyl(.13, .12), x, .9, 1.95, '#ffe27a', Q);
    paint.box(0, y1 + .08, .15, .5, .14, .5, color); trim.box(0, y1 + .1, .41, .4, .08, .02, '#14171a');
    for (const q of [1, -1]) trim.at(new THREE.CircleGeometry(.27, 18), q * (B.W / 2 + .012), .68, -.1, '#ffffff', 0, q * Q);
  }
  if (kind === 'muscle') {
    stripes('#f6f1e4'); paint.box(0, .96, 1.35, .62, .18, .9, '#22262b', 0, .06);
    trim.box(0, 1.08, 1.5, .42, .2, .5, '#c9cfd4'); wing(1.32, -2.15, 1.7);
    for (const q of [1, -1]) trim.at(cyl(.07, 1.7), q * (B.W / 2 + .02), .3, .05, '#dfe4e8', Q);
  }
  if (kind === 'monster') {
    for (const z of [B.zf, B.zr]) { trim.at(cyl(.13, 2.6), 0, .95, z, '#9aa2a8', 0, 0, Q); for (const q of [1, -1]) { trim.box(q * .65, 1.0, z, .14, .7, .14, '#ffcf1a', 0, 0, q * .3); } }
    for (const x of [-.6, -.2, .2, .6]) trim.at(cyl(.14, .14), x, 2.92, .35, '#ffe27a', Q);
    trim.at(new THREE.TorusGeometry(.85, .06, 6, 12, Math.PI), 0, 2.05, -.85, '#22262b');
    for (const q of [1, -1]) for (let i = 0; i < 4; i++) paint.box(q * 1.003, 1.5 + (i % 2) * .1, 1.1 - i * .42, .015, .22, .5, i % 2 ? '#ffcf1a' : '#ff6a00', 0, .5);
  }
  if (kind === 'sport' || kind === 'gold') {
    wing(1.28, -2.05, 1.85, kind === 'gold' ? '#fff0b8' : '#1b1e21'); trim.box(0, .2, 2.2, 1.9, .05, .3, '#1b1e21');
    for (const q of [1, -1]) { trim.box(q * (B.W / 2 + .003), .5, -.65, .015, .22, .6, '#14171a', 0, .3); trim.box(q * .55, .93, -1.6, .5, .05, .7, '#14171a', 0, .1); }
    if (kind === 'gold') { stripes('#fff0b8', 0, .3); trim.at(new THREE.OctahedronGeometry(.17), 0, .86, 1.65, '#bdf3ff', 0, 0, 0, 1, 1.4, 1); }
  }
  if (kind === 'rocket') {
    for (const q of [1, -1]) {
      paint.at(cyl(.3, 2.2), q * .72, 1.12, -1.5, '#c3161c', Q); paint.at(new THREE.ConeGeometry(.3, .7, 18), q * .72, 1.12, -.05, '#f4f6f7', Q);
      trim.at(new THREE.CylinderGeometry(.24, .34, .35, 18, 1), q * .72, 1.12, -2.7, '#3a3f45', Q);
      paint.box(q * 1.1, 1.05, -2.2, .7, .06, .6, '#c3161c');
    }
    paint.box(0, 1.0, -2.0, .08, 1.0, .8, '#c3161c', 0, -.35); stripes('#c3161c', 0, .34);
  }
  const ww = B.ww || .28, wx = B.wx || B.W / 2 - ww / 2 + .03, wy = B.wy || B.r;
  mk(B.r, ww);
  return {
    paint, trim, wheel, L: B.L, W: B.W + (kind === 'monster' ? 1.1 : 0), H: y1,
    wheels: [[wx, wy, B.zf], [-wx, wy, B.zf], [wx, wy, B.zr], [-wx, wy, B.zr]],
    exhaust: kind === 'rocket' ? [[.72, 1.12, -2.9], [-.72, 1.12, -2.9]] : exhaust,
  };
}

const carMats = {
  paint: new THREE.MeshStandardMaterial({ vertexColors: true, metalness: .25, roughness: .28 }),
  gold: new THREE.MeshStandardMaterial({ vertexColors: true, metalness: .6, roughness: .2, emissive: '#4a3000', emissiveIntensity: .5 }),
  trim: new THREE.MeshStandardMaterial({ vertexColors: true, metalness: .3, roughness: .25 }),
  brake: new THREE.MeshBasicMaterial({ color: '#ff3a20' }),
};

// Vollständiges Auto mit drehbaren Rädern (Spieler, Autohaus)
function buildCar(spec, color) {
  const k = carBodyParts(spec.body, color || spec.color);
  const root = new THREE.Group(), body = new THREE.Group();
  root.add(body);
  const add = (b, m, parent) => { const o = new THREE.Mesh(b.build(), m); o.castShadow = true; o.receiveShadow = true; parent.add(o); return o; };
  add(k.paint, spec.body === 'gold' ? carMats.gold : carMats.paint, body);
  add(k.trim, carMats.trim, body);
  const wg = k.wheel.build(), wheels = k.wheels.map(([x, y, z]) => {
    const piv = new THREE.Group(); piv.position.set(x, y, z);
    const m = new THREE.Mesh(wg, carMats.trim); m.castShadow = true; piv.add(m); root.add(piv);
    return { piv, mesh: m, front: z > 0 };
  });
  const B = BODIES[spec.body], brake = new THREE.Group();
  if (B) for (const q of [1, -1]) {
    const m = new THREE.Mesh(Batch.unit, carMats.brake); m.scale.set(.38, .16, .05);
    const t = B.top; m.position.set(q * (B.W / 2 - .28), (t.at(-1)[1] + t.at(-2)[1]) / 2, t.at(-1)[0] - .07); brake.add(m);
  }
  brake.visible = false; body.add(brake);
  let siren = null;
  if (spec.body === 'police') {
    siren = [1, -1].map(q => {
      const m = new THREE.Mesh(Batch.unit, new THREE.MeshBasicMaterial({ color: '#1a5cff' }));
      m.scale.set(.5, .15, .26); m.position.set(q * .36, B.cab[5] + .2, -.2); body.add(m); return m;
    });
  }
  return { root, body, wheels, brake, siren, wheelR: k.wheels[0][1], L: k.L, W: k.W, H: k.H, exhaust: k.exhaust };
}

// Verkehrsauto: alles in zwei Meshes
function trafficGeo(kind, color) {
  const k = carBodyParts(kind, color);
  const w = k.wheel.build();
  for (const [x, y, z] of k.wheels) for (let i = 0; i < w.attributes.position.count; i++) {
    const P = w.attributes.position, N = w.attributes.normal, C = w.attributes.color;
    k.trim.p.push(P.getX(i) + x, P.getY(i) + y, P.getZ(i) + z); k.trim.n.push(N.getX(i), N.getY(i), N.getZ(i));
    k.trim.u.push(0, 0); k.trim.c.push(C.getX(i), C.getY(i), C.getZ(i));
  }
  return { paint: k.paint.build(), trim: k.trim.build(), L: k.L, W: k.W };
}

// Geldtransporter: Kastenwagen
function vanGeo() {
  const paint = new Batch(), trim = new Batch(), c = '#3f8f5a';
  paint.box(0, .45, -.5, 2.1, 1.95, 3.6, c); paint.box(0, .45, 1.9, 2.0, .85, 1.3, c);
  paint.at(Batch.unit, 0, 2.05, 1.4, c, 0, 0, 0, 1.9, .5, .4);
  trim.box(0, 1.25, 1.75, 1.85, .72, .85, '#1a2733');
  for (const q of [1, -1]) {
    trim.at(new THREE.CircleGeometry(.62, 24), q * 1.062, 1.45, -.6, '#fff4c9', 0, q * Math.PI / 2);
    trim.box(q * 1.07, 1.12, -.68, .02, .66, .12, c); trim.box(q * 1.07, 1.24, -.55, .02, .1, .42, c); trim.box(q * 1.07, 1.5, -.55, .02, .1, .42, c);
    trim.box(q * .7, .85, 2.55, .36, .18, .06, '#fff6d8'); trim.box(q * .8, .8, -2.3, .24, .3, .05, '#d3170f');
    for (const z of [1.7, -1.4]) { trim.at(new THREE.CylinderGeometry(.42, .42, .32, 16), q * .92, .42, z, '#17191c', 0, 0, Math.PI / 2); trim.at(new THREE.CylinderGeometry(.24, .24, .35, 12), q * .92, .42, z, '#c9cfd4', 0, 0, Math.PI / 2); }
  }
  trim.box(0, .4, 2.55, 2.0, .2, .15, '#22262b'); trim.box(0, 2.42, .8, .3, .16, .3, '#ffae1a');
  return { paint: paint.build(), trim: trim.build(), L: 5, W: 2.1 };
}
