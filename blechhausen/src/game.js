// Spielablauf: Fahrphysik, Kamera, Aufträge, Autohaus, Anzeige.
'use strict';
const SAVE = 'blechhausen-1';
const FRESH = () => ({ money: 0, earned: 0, owned: ['rost'], car: 'rost', paint: {}, up: { motor: 0, nitro: 0, magnet: 0 }, stars: [], rides: 0, races: 0, sound: true, radio: 0, high: true });
const save = { data: FRESH(), load() { try { const d = JSON.parse(localStorage.getItem(SAVE)); if (d) this.data = { ...FRESH(), ...d, up: { ...FRESH().up, ...d.up } }; } catch (e) { /* ohne Speicher spielbar */ } }, put() { try { localStorage.setItem(SAVE, JSON.stringify(this.data)); } catch (e) { /* egal */ } } };
save.load();
const S = save.data;
const TUNE = {
  motor: { name: 'Motor', text: 'schneller und stärker', cost: [1500, 6000, 20000] },
  nitro: { name: 'Turbo', text: 'hält länger', cost: [1000, 5000, 16000] },
  magnet: { name: 'Geldmagnet', text: 'zieht Geld an', cost: [1200, 7000, 24000] },
};

const touch = matchMedia('(pointer:coarse)').matches;
if (touch) document.body.classList.add('touch');
const calm = matchMedia('(prefers-reduced-motion:reduce)').matches;

// ---------- Grafik ----------
const renderer = new THREE.WebGLRenderer({ canvas: $('stage'), antialias: true, powerPreference: 'high-performance' });
renderer.toneMapping = THREE.ACESFilmicToneMapping; renderer.toneMappingExposure = 1.05;
renderer.shadowMap.enabled = true; renderer.shadowMap.type = THREE.PCFShadowMap;
const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(62, 1, .3, 1500);

const p = { x: -14, z: 35.6, y: 0, h: Math.PI / 2, vx: 0, vz: 0, vy: 0, speed: 0, vf: 0, air: 0, nitro: 1, steer: 0, visY: 0, pitch: 0, roll: 0, siren: false, drift: 0 };
const input = { gas: 0, brake: 0, steer: 0, drift: false, nitro: false, keys: {}, pad: {}, stick: 0 };
let car = null, spec = CARS[0], mode = 'menu', camMode = 0, time = 0, shake = 0, combo = 0, comboT = 0, shopLock = false;

const game = {
  shout() { audio.shout(); pop(['Hey!', 'Huch!', 'Vorsicht!', 'Aufpassen!', 'Olé!'][Math.floor(Math.random() * 5)]); },
};

function resize() {
  renderer.setPixelRatio(Math.min(devicePixelRatio || 1, S.high ? (touch ? 1.6 : 2) : 1));
  renderer.setSize(innerWidth, innerHeight, false); camera.aspect = innerWidth / innerHeight; camera.updateProjectionMatrix();
  fx.m.uniforms.h.value = renderer.domElement.height / (2 * Math.tan(camera.fov * Math.PI / 360));
}

function setCar(id) {
  if (car) scene.remove(car.root);
  spec = CARS.find(c => c.id === id) || CARS[0]; car = buildCar(spec, S.paint[id]); scene.add(car.root);
  p.r = clamp(car.W / 2 + .05, .8, 1.5); p.siren = false; S.car = spec.id;
}
const upTop = () => spec.top * (1 + S.up.motor * .06), upAcc = () => spec.acc * (1 + S.up.motor * .12);

// ---------- Fahrphysik ----------
function step(dt) {
  const fx_ = Math.sin(p.h), fz = Math.cos(p.h);
  let vf = p.vx * fx_ + p.vz * fz, vl = p.vx * -fz + p.vz * fx_; // vl: nach rechts
  const grounded = p.air === 0, boost = input.nitro && p.nitro > 0 && mode === 'drive';
  const top = upTop() * (boost ? 1.38 : 1), acc = upAcc() * (boost ? 1.9 : 1);
  const gas = boost ? 1 : input.gas, wet = Math.max(Math.abs(p.x), Math.abs(p.z)) > WATER;
  if (grounded) {
    if (gas > 0) vf += acc * gas * Math.max(0, 1 - Math.max(0, vf) / top) * (vf < 0 ? 2 : 1.25) * dt;
    if (input.brake > 0) vf -= (vf > .5 ? 34 : acc * .8 * Math.max(0, 1 + vf / 11)) * input.brake * dt;
    vf *= Math.exp(-(gas ? .05 : .45) * dt); if (vf > top) vf = lerp(vf, top, 1 - Math.exp(-1.4 * dt)); if (wet) vf *= Math.exp(-2.5 * dt);
    const grip = spec.grip * (input.drift ? .24 : 1) * (Math.max(Math.abs(p.x), Math.abs(p.z)) > EDGE + 2 ? .6 : 1);
    const lost = vl * (1 - Math.exp(-grip * dt)); vl -= lost; vf += Math.sign(vf) * Math.abs(lost) * .35; // Schwung bleibt in der Kurve erhalten
    if (input.drift) vf *= Math.exp(-.35 * dt);
  }
  p.steer = damp(p.steer, input.steer, 9, dt);
  const sp = Math.abs(vf), rate = spec.turn * (input.drift ? 1.45 : 1) * clamp(sp / 7, 0, 1) / (1 + sp / 55) * Math.sign(vf || 1) * (grounded ? 1 : .35);
  p.h -= p.steer * rate * dt;
  p.vx = fx_ * vf - fz * vl; p.vz = fz * vf + fx_ * vl;
  p.vf = vf; p.slip = Math.abs(vl); p.speed = Math.hypot(p.vx, p.vz);
  if (boost) p.nitro = Math.max(0, p.nitro - dt / (2.6 + S.up.nitro * 1.1)); p.boost = boost;

  p.x += p.vx * dt; p.z += p.vz * dt;
  // Wände: je ein Kreis vorn und hinten
  const off = Math.max(.5, car.L / 2 - p.r);
  for (const q of [off, -off]) {
    const s = Math.sin(p.h) * q, c = Math.cos(p.h) * q, w = city.push(p.x + s, p.z + c, p.y, p.r);
    if (!w) continue;
    p.x = w.x - s; p.z = w.z - c; const d = p.vx * w.nx + p.vz * w.nz;
    if (d < 0) {
      p.vx -= 1.28 * d * w.nx; p.vz -= 1.28 * d * w.nz;
      if (q > 0 && p.speed > 2) { const t = Math.sign(p.vx * w.nz - p.vz * w.nx) || 1, want = Math.atan2(w.nz * t, -w.nx * t); if (Math.abs(angDiff(want, p.h)) < 1.4) p.h += angDiff(want, p.h) * clamp(-d * .035, 0, .25); }
      if (-d > 5) { const k = clamp(-d / 35, .1, 1); audio.crash(k); if (!calm) shake = Math.max(shake, k * .8); fx.burst(w.x - w.nx, p.y + .7, w.z - w.nz, ['#ffd98a', '#ff9a3c', '#c9cfd4'], 6 + k * 14, 4 + k * 8, .22); }
    }
  }
  // Höhe, Rampen, Flug
  const g = city.ground(p.x, p.z, p.y);
  p.vy -= 25 * dt; const ny = p.y + p.vy * dt;
  if (ny <= g + (p.air ? 0 : .03)) {
    const rise = (g - p.y) / dt; if (p.air > .25) land();
    p.vy = clamp(rise, -6, p.speed * .5); if (g - p.y > .4 && g - p.y < 0) p.vy = 0; p.y = g; p.air = 0;
  } else { p.y = ny; p.air += dt; p.peak = Math.max(p.peak || 0, p.air); }
  if (p.y < -.9) { audio.splash(); fx.burst(p.x, .2, p.z, ['#ffffff', '#bfe9f5'], 50, 11, .9); pop('Platsch!', true); toRoad(); }
}

function land() {
  const t = p.air; if (p.vy < -6) { fx.burst(p.x, p.y + .2, p.z, ['#cfc6b3'], 14, 5, .9, 3); audio.noise(500, .15, .35); if (!calm) shake = Math.max(shake, .25); }
  if (t > .75) { const b = Math.round(t * t * 60 / 10) * 10; earn(b, `${t.toLocaleString('de-DE', { maximumFractionDigits: 1 })} s Flug  +${euro(b)}`, true); p.nitro = Math.min(1, p.nitro + .3); }
}

function toRoad() { // nächste Kreuzung im Raster, Richtung Stadtmitte
  let bi = 0, bj = 0, bd = 1e9; for (let i = 0; i <= N; i++) for (let j = 0; j <= N; j++) { const d = Math.hypot(road(i) - p.x, road(j) - p.z); if (d < bd) { bd = d; bi = i; bj = j; } }
  p.x = road(bi); p.z = road(bj); p.y = .1; p.h = Math.abs(p.x) > Math.abs(p.z) ? (p.x > 0 ? -Math.PI / 2 : Math.PI / 2) : (p.z > 0 ? Math.PI : 0); p.vx = p.vz = p.vy = 0; p.air = 0; p.visY = .1; camSnap = true;
}

function hitTraffic(dt) {
  for (const c of traffic.cars) {
    if (c.off > 0 || c.flat > 0) continue;
    const dx = c.x - p.x, dz = c.z - p.z; if (dx * dx + dz * dz > 64 || Math.abs(p.y - c.y) > 1.5) continue;
    const oc = c.L / 2 - .9, op = car.L / 2 - p.r;
    for (const a of [oc, -oc]) for (const b of [op, -op]) {
      const ex = c.x + Math.sin(c.h) * a - p.x - Math.sin(p.h) * b, ez = c.z + Math.cos(c.h) * a - p.z - Math.cos(p.h) * b, d = Math.hypot(ex, ez) || .01, R = p.r + .95;
      if (d >= R) continue;
      const nx = ex / d, nz = ez / d, cvx = c.out > 0 ? c.vx : Math.sin(c.h) * c.v, cvz = c.out > 0 ? c.vz : Math.cos(c.h) * c.v, rel = (p.vx - cvx) * nx + (p.vz - cvz) * nz;
      if (spec.id === 'monster' && !c.van && p.speed > 6) { c.flat = 6; traffic.free(c); p.vy = 5; p.y += .05; audio.crash(.7); fx.burst(c.x, 1, c.z, ['#ffd98a', '#c9cfd4', '#ff9a3c'], 24, 8, .35); for (let i = 0; i < 2; i++) money.drop('bill', c.x, 1.2, c.z, 5); pop('Platt!', true); return; }
      const m1 = spec.mass || 1, m2 = c.van ? 2 : 1, k = m2 / (m1 + m2), over = R - d;
      p.x -= nx * over * k; p.z -= nz * over * k; c.x += nx * over * (1 - k); c.z += nz * over * (1 - k);
      if (rel > .5) {
        const J = rel * 1.35; p.vx -= nx * J * k; p.vz -= nz * J * k; traffic.free(c);
        c.vx = cvx + nx * J * (1 - k) * 1.2; c.vz = cvz + nz * J * (1 - k) * 1.2; c.spin = clamp((ex * Math.cos(c.h) - ez * Math.sin(c.h)) * a * rel * .05, -4, 4); 
        if (rel > 4 && !(c.cool > time)) {
          c.cool = time + .6; const v = clamp(rel / 32, .15, 1); audio.crash(v); if (!calm) shake = Math.max(shake, v * .7); fx.burst(p.x + ex * .6, p.y + .8, p.z + ez * .6, ['#ffd98a', '#ff9a3c', '#ffffff'], 8 + v * 14, 7, .25);
          if (c.van && rel > 6) {
            c.hits--; for (let i = 0; i < 7; i++) money.drop(i < 4 ? 'bill' : 'coin', c.x, 2.4, c.z, 9); audio.bag();
            if (c.hits <= 0) { for (let i = 0; i < 3; i++) money.drop('bag', c.x, 2.4, c.z, 8); fx.burst(c.x, 1.5, c.z, ['#57b26a', '#ffe14a', '#ffffff'], 50, 11, .5); pop('Geldtransporter geknackt!', true); c.o.visible = false; c.off = 45; traffic.free(c); return; }
            pop(`Noch ${c.hits}-mal rammen!`);
          }
        }
        if (rel > 3) c.out = Math.max(c.out, .5 + clamp(rel / 14, 0, 1.6));
      }
    }
  }
}

// ---------- Geld ----------
function pop(text, big) { const e = document.createElement('b'); e.textContent = text; if (big) e.className = 'big'; e.style.left = (Math.random() - .5) * 90 + 'px'; e.style.top = -(pop.n = ((pop.n || 0) + 1) % 4) * 34 + 'px'; const h = $('pops'); h.append(e); while (h.children.length > 5) h.firstChild.remove(); setTimeout(() => e.remove(), 950); }
let shown = S.money;
function earn(n, text, big) { if (spec.id === 'gold') n *= 2; S.money += n; S.earned += n; if (text) pop(spec.id === 'gold' ? `${text} ×2` : text, big); const e = $('purse'); e.classList.remove('hit'); void e.offsetWidth; e.classList.add('hit'); return n; }
const multi = () => 1 + Math.min(4, Math.floor(combo / 8));
function pick(it) {
  const m = multi(); combo++; comboT = 3.2; let v = WORTH[it.kind] * m;
  if (it.kind === 'star') { S.stars.push(it.star); v = WORTH.star; hint(S.stars.length === city.stars.length ? 'Alle Sterne gefunden! 25.000 € extra!' : `Stern gefunden! Noch ${city.stars.length - S.stars.length} sind versteckt.`, 4); if (S.stars.length === city.stars.length) earn(25000); audio.win(); fx.burst(it.x, it.y, it.z, ['#ffe14a', '#ffffff'], 40, 9, .5); save.put(); }
  else if (it.kind === 'coin') audio.coin(combo); else audio.bag();
  const got = earn(v); if (it.kind === 'coin' ? combo % 4 === 0 : true) pop('+' + euro(got), it.kind === 'bag' || it.kind === 'star');
  fx.burst(it.x, it.y, it.z, it.kind === 'bill' ? ['#57b26a', '#d9f2df'] : ['#ffe14a', '#fff6c9'], it.kind === 'coin' ? 5 : 14, 4, .28);
  p.nitro = Math.min(1, p.nitro + (it.kind === 'coin' ? .02 : .06));
}

// ---------- Aufträge ----------
const NAMES = ['Oma Käthe', 'Herr Schraubzwinge', 'Bäckerin Brösel', 'Professor Kabelsalat', 'Tante Trude', 'DJ Dachlatte', 'Kapitän Knäckebrot', 'Frau Dr. Pflaster'];
const quest = {
  now: null, marks: [], rainT: 35, rain: null,
  init() {
    const beam = new THREE.CylinderGeometry(1, 1, 1, 32, 1, true).translate(0, .5, 0);
    const tex = canvasTex(4, 64, g => { const l = g.createLinearGradient(0, 0, 0, 64); l.addColorStop(0, 'rgba(255,255,255,0)'); l.addColorStop(1, 'rgba(255,255,255,.95)'); g.fillStyle = l; g.fillRect(0, 0, 4, 64); });
    this.beam = (color, r, h) => { const m = new THREE.Mesh(beam, new THREE.MeshBasicMaterial({ map: tex, color, transparent: true, depthWrite: false, side: THREE.DoubleSide, fog: false })); m.scale.set(r, h, r); m.renderOrder = 4; scene.add(m); return m; };
    for (const kind of ['ride', 'ride', 'ride', 'race', 'race']) { const m = { kind, mesh: this.beam(kind === 'ride' ? '#2f8cff' : '#ff3d2e', 4, 14) }; this.marks.push(m); this.move(m); }
    this.goal = this.beam('#2fd15a', 5, 26); this.goal.visible = false; this.next = this.beam('#ffffff', 4, 14); this.next.visible = false;
    this.shop = this.beam('#ffe14a', 4.5, 9); this.shop.position.set(city.shop.x, .2, city.shop.z);
    const a = new Batch(); a.at(new THREE.ConeGeometry(.42, .95, 4), 0, 0, .55, '#2fd15a', Math.PI / 2); a.box(0, -.12, -.3, .3, .24, .9, '#2fd15a');
    this.arrow = new THREE.Mesh(a.build(), new THREE.MeshBasicMaterial({ vertexColors: true, depthTest: false, transparent: true, fog: false })); this.arrow.renderOrder = 9; scene.add(this.arrow);
  },
  spot(minD, maxD, from = p) { // Stelle am Fahrbahnrand
    for (let k = 0; k < 200; k++) { const i = Math.floor(Math.random() * 10), j = Math.floor(Math.random() * 9), al = Math.random() < .5, s = Math.random() < .5 ? 4 : -4, a = block(j) + (Math.random() - .5) * 24, x = al ? road(i) + s : a, z = al ? a : road(i) + s, d = Math.hypot(x - from.x, z - from.z); if (d > minD && d < maxD && this.marks.every(m => m.x === undefined || Math.hypot(m.x - x, m.z - z) > 40)) return { x, z }; }
    return { x: road(4) + 4, z: road(4) + 20 };
  },
  move(m) { Object.assign(m, this.spot(m.x === undefined && m === this.marks[0] ? 30 : 60, 230)); m.mesh.position.set(m.x, 0, m.z); },
  start(m) {
    this.mark = m; audio.bag();
    if (m.kind === 'ride') {
      const g = this.spot(140, 380), d = Math.abs(g.x - p.x) + Math.abs(g.z - p.z); const who = NAMES[Math.floor(Math.random() * NAMES.length)];
      this.now = { kind: 'ride', who, ...g, left: d / (upTop() * .42) + 14, pay: Math.round((250 + d * 1.6) / 10) * 10 }; hint(`${who} steigt ein. Fahr schnell zum grünen Licht!`, 3.5);
    } else {
      let i = clamp(Math.round(p.x / P + 4.5), 0, N), j = clamp(Math.round(p.z / P + 4.5), 0, N), last = -1, d = Math.hypot(road(i) - p.x, road(j) - p.z), run = 0; const c = [];
      for (let k = 0; c.length < 8 && k < 80; k++) { const o = [0, 1, 2, 3].filter(q => (last < 0 || q !== (last + 2) % 4) && i + DIR[q][0] >= 0 && i + DIR[q][0] <= N && j + DIR[q][1] >= 0 && j + DIR[q][1] <= N); last = last >= 0 && o.includes(last) && Math.random() < .45 ? last : o[Math.floor(Math.random() * o.length)]; i += DIR[last][0]; j += DIR[last][1]; d += P; if (++run % 2 === 0 || Math.random() < .4) c.push([road(i), road(j)]); }
      this.now = { kind: 'race', c, i: 0, x: c[0][0], z: c[0][1], left: d / (upTop() * .5) + 9, pay: 700 }; hint('Rennen! Fahr durch alle grünen Lichter.', 3);
    }
    for (const q of this.marks) q.mesh.visible = false;
  },
  end(won) {
    const q = this.now; this.now = null; if (!q) return;
    if (won) {
      let n = q.pay + Math.ceil(q.left) * (q.kind === 'race' ? 30 : 15); if (q.kind === 'ride') { S.rides++; if (spec.id === 'taxi') n *= 2; } else S.races++;
      earn(n, `${q.kind === 'ride' ? 'Angekommen!' : 'Ziel!'} +${euro(n)}`, true); audio.win(); fx.burst(p.x, p.y + 2, p.z, ['#ffe14a', '#ec5fa3', '#28b7ff', '#57b26a', '#ffffff'], 80, 12, .4);
    } else { audio.lose(); hint(q.kind === 'ride' ? `${q.who} nimmt doch lieber den Bus.` : 'Zeit abgelaufen. Nächstes Mal!', 3); }
    this.move(this.mark); for (const m of this.marks) m.mesh.visible = true; this.goal.visible = this.next.visible = false; save.put();
  },
  update(dt) {
    const slow = p.speed < 6, q = this.now, pulse = 1 + Math.sin(time * 4) * .05;
    if (!q) {
      for (const m of this.marks) { m.mesh.scale.x = m.mesh.scale.z = 4 * pulse; if (Math.hypot(m.x - p.x, m.z - p.z) < 5.5) { if (slow) { this.start(m); break; } hint(m.kind === 'ride' ? 'Fahrgast! Anhalten zum Einsteigen.' : 'Rennen! Anhalten zum Starten.', .3); } }
    } else {
      q.left -= dt; const d = Math.hypot(q.x - p.x, q.z - p.z); this.goal.visible = true; this.goal.position.set(q.x, 0, q.z); this.goal.scale.x = this.goal.scale.z = (q.kind === 'race' ? 8 : 5) * pulse;
      if (q.kind === 'race') {
        const n = q.c[q.i + 1]; this.next.visible = !!n; if (n) this.next.position.set(n[0], 0, n[1]);
        if (d < 9.5) { q.i++; audio.coin(q.i); fx.burst(p.x, p.y + 1, p.z, ['#2fd15a', '#ffffff'], 24, 8, .4); if (q.i >= q.c.length) return this.end(true); [q.x, q.z] = q.c[q.i]; }
      } else if (d < 6.5) { if (slow) return this.end(true); hint('Anhalten zum Aussteigen.', .3); }
      if (q.left <= 0) this.end(false);
    }
    // Geldregen
    this.rainT -= dt;
    if (!this.rain && this.rainT < 0) { const s = this.spot(60, 170); this.rain = { ...s, t: 26 }; hint('Geldregen! Schau auf die Karte.', 4); audio.win(); }
    if (this.rain) { const r = this.rain; r.t -= dt; if (Math.random() < dt * 4.5) { const a = Math.random() * TAU, d = Math.sqrt(Math.random()) * 17, x = r.x + Math.cos(a) * d, z = r.z + Math.sin(a) * d; if (!city.inside(x, z, 1)) { const it = money.put(Math.random() < .3 ? 'bill' : 'coin', x, z, { life: 20 }); it.y = 30; it.fall = true; it.vy = -4; } } if (r.t < 0) { this.rain = null; this.rainT = 80 + Math.random() * 40; } }
    // Autohaus
    const near = Math.hypot(city.shop.x - p.x, city.shop.z - p.z) < 5; if (!near) shopLock = false; else if (!shopLock && !q) { if (slow) openShop(); else hint('Autohaus: anhalten zum Einkaufen.', .3); }
    this.arrow.visible = !!q; if (q) { this.arrow.position.set(p.x, p.visY + car.H + 1.9, p.z); this.arrow.rotation.y = Math.atan2(q.x - p.x, q.z - p.z); }
  },
};

// ---------- Anzeige ----------
let hintT = 0;
function hint(t, s = 3) { if (s < 1 && hintT > 1) return; $('hint').textContent = t; $('hint').classList.add('on'); hintT = s; }
const mini = $('mini').getContext('2d'); let miniT = 0;
function drawMini() {
  const g = mini, W = 320, k = 1.5; g.setTransform(1, 0, 0, 1, 0, 0); g.fillStyle = '#3fa4c4'; g.fillRect(0, 0, W, W);
  g.translate(W / 2, W * .6); g.rotate(p.h + Math.PI); g.scale(k, k); g.translate(-p.x, -p.z); g.drawImage(city.map, -360, -360);
  const cs = Math.cos(p.h + Math.PI), sn = Math.sin(p.h + Math.PI);
  // Punkt auf der Karte; außerhalb liegende Ziele kleben am Rand
  const at = (x, z, stick) => { const dx = (x - p.x) * k, dz = (z - p.z) * k; let a = W / 2 + dx * cs - dz * sn, b = W * .6 + dx * sn + dz * cs; if (stick) { a = clamp(a, 20, W - 20); b = clamp(b, 20, W - 20); } return [a, b]; };
  g.setTransform(1, 0, 0, 1, 0, 0);
  const dot = (x, z, r, c, stick, txt) => { const [a, b] = at(x, z, stick); if (a < -20 || b < -20 || a > W + 20 || b > W + 20) return; g.beginPath(); g.arc(a, b, r, 0, TAU); g.fillStyle = c; g.fill(); if (r > 5) { g.lineWidth = 3; g.strokeStyle = '#fff'; g.stroke(); } if (txt) { g.fillStyle = '#fff'; g.font = '800 20px Barlow'; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText(txt, a, b + 1); } };
  for (const it of money.items) if (it.on && Math.abs(it.x - p.x) < 130 && Math.abs(it.z - p.z) < 130) { if (it.kind === 'star') continue; dot(it.x, it.z, it.kind === 'coin' ? 2.5 : it.kind === 'bill' ? 4 : 6, it.kind === 'bill' ? '#1f8a3f' : '#ffc21a'); }
  for (const c of traffic.cars) if (!c.off && !c.van) dot(c.x, c.z, 4, '#e9edf0');
  if (!traffic.van.off) dot(traffic.van.x, traffic.van.z, 11, '#1f8a3f', Math.hypot(traffic.van.x - p.x, traffic.van.z - p.z) < 220, '€');
  if (quest.rain) dot(quest.rain.x, quest.rain.z, 13, '#e08a00', true, '☂');
  const q = quest.now; if (!q) { for (const m of quest.marks) dot(m.x, m.z, 11, m.kind === 'ride' ? '#1c6fd8' : '#d3271b', false, m.kind === 'ride' ? 'F' : 'R'); dot(city.shop.x, city.shop.z, 12, '#c3161c', true, 'A'); } else dot(q.x, q.z, 13, '#1fae48', true);
  g.save(); g.translate(W / 2, W * .6); g.beginPath(); g.moveTo(0, -17); g.lineTo(12, 13); g.lineTo(0, 7); g.lineTo(-12, 13); g.closePath(); g.fillStyle = '#16181b'; g.fill(); g.lineWidth = 4; g.strokeStyle = '#fff'; g.stroke(); g.restore();
}
function hud(dt) {
  shown = Math.abs(S.money - shown) < 1 ? S.money : damp(shown, S.money, 10, dt); $('money').textContent = euro(shown);
  $('kmh').textContent = Math.round(Math.abs(p.vf) * 4); $('nitro').firstChild.style.width = p.nitro * 100 + '%'; $('nitro').classList.toggle('on', !!p.boost);
  if (hintT > 0 && (hintT -= dt) <= 0) $('hint').classList.remove('on');
  comboT -= dt; if (comboT <= 0) combo = 0; const m = multi(), c = $('combo'); c.style.opacity = m > 1 ? 1 : 0; c.querySelector('b').textContent = `Geld ×${m}`; c.querySelector('i').style.width = clamp(comboT / 3.2, 0, 1) * 100 + '%';
  $('stars').lastChild.textContent = `${S.stars.length}/${city.stars.length}`; $('stars').style.left = m > 1 ? '' : 'calc(18px + env(safe-area-inset-left))';
  const q = quest.now, t = $('task'); t.hidden = !q; document.body.classList.toggle('tasking', !!q); // während eines Auftrags hat das Autohaus zu
  if (q) { t.children[0].textContent = q.kind === 'ride' ? q.who : `Rennen, Tor ${q.i + 1} von ${q.c.length}`; t.children[1].textContent = q.kind === 'ride' ? `noch ${Math.round(Math.hypot(q.x - p.x, q.z - p.z) / 10) * 10} m, Lohn ${euro(q.pay * (spec.id === 'taxi' ? 2 : 1))}` : `Preisgeld ${euro(q.pay)} und Zeitbonus`; t.children[2].textContent = Math.max(0, Math.ceil(q.left)) + ' s'; t.classList.toggle('late', q.left < 8); }
  if ((miniT += dt) > .045) { miniT = 0; drawMini(); }
}

// ---------- Kamera und Auto darstellen ----------
let camSnap = true, camH = Math.PI / 2; const camP = new THREE.Vector3(), look = new THREE.Vector3(), prevW = [null, null]; let wheelA = 0, exT = 0;
function pose(dt) {
  p.visY = p.air ? p.y : damp(p.visY, p.y, 22, dt); if (Math.abs(p.visY - p.y) > 1.2) p.visY = p.y;
  const s = Math.sin(p.h), c = Math.cos(p.h), l = car.L * .36; let tp;
  if (!p.air) tp = -Math.atan2(city.ground(p.x + s * l, p.z + c * l, p.y + .3) - city.ground(p.x - s * l, p.z - c * l, p.y + .3), 2 * l); else tp = clamp(-p.vy * .02, -.3, .35);
  if (Math.abs(tp) > .6) tp = 0; p.pitch = damp(p.pitch, tp, p.air ? 3 : 12, dt);
  const r = car.root; r.position.set(p.x, p.visY, p.z); r.rotation.set(p.pitch, p.h, 0, 'YXZ');
  const lean = clamp(p.steer * p.speed * .0028, -.09, .09), dive = clamp((input.brake * .03 - input.gas * .015) * Math.min(1, p.speed / 8) - (p.boost ? .03 : 0), -.05, .05);
  car.body.rotation.z = damp(car.body.rotation.z, lean, 7, dt); car.body.rotation.x = damp(car.body.rotation.x, dive, 6, dt); car.body.position.y = Math.sin(time * 38) * (spec.id === 'rost' ? .008 : .002);
  wheelA += p.vf * dt / car.wheelR; for (const w of car.wheels) { w.piv.rotation.y = w.front ? -p.steer * .45 : 0; w.mesh.rotation.x = wheelA; }
  car.brake.visible = input.brake > 0 && p.vf > 1 || input.drift;
  if (car.siren) car.siren.forEach((m, i) => m.material.color.set(p.siren && Math.floor(time * 7) % 2 === i ? '#8fd0ff' : '#1237a0'));

  // Reifenspuren, Qualm, Auspuff
  const slip = !p.air && (p.slip > 3.2 || (input.drift && p.speed > 6)); p.skidding = slip;
  [car.wheels[2], car.wheels[3]].forEach((w, i) => { const o = w.piv.position, a = { x: p.x + c * o.x + s * o.z, y: p.y + .04, z: p.z - s * o.x + c * o.z }; if (slip) { if (prevW[i]) fx.skid(prevW[i], a, .13); if (Math.random() < .5) fx.add(a.x, a.y + .2, a.z, (Math.random() - .5), 1, (Math.random() - .5), '#e6e6e6', .8, .7, 0, 2.6); } prevW[i] = slip ? a : null; });
  exT += dt; if (p.boost || exT > (spec.id === 'rost' ? .1 : .3)) { exT = 0; for (const [ex, ey, ez] of car.exhaust) { const x = p.x + c * ex + s * ez, z = p.z - s * ex + c * ez, y = p.visY + ey; if (p.boost) for (let i = 0; i < 2; i++) fx.add(x, y, z, p.vx * .6 - s * 7 + (Math.random() - .5) * 2, (Math.random() - .3), p.vz * .6 - c * 7 + (Math.random() - .5) * 2, ['#fff3c0', '#ffb02e', '#ff6a1c', '#58b4ff'][Math.floor(Math.random() * 4)], spec.id === 'rakete' ? 1.1 : .6, .28, 0, -1); else if (p.speed < 30) fx.add(x, y, z, -s, .5, -c, spec.id === 'rost' ? '#6b655f' : '#c9c9c9', .3, .7, 0, 1); } }
  if (!p.air && p.speed > 9 && Math.max(Math.abs(p.x), Math.abs(p.z)) > EDGE + 1 && Math.random() < .5) fx.add(p.x - s * 2, .3, p.z - c * 2, (Math.random() - .5) * 2, 1.5, (Math.random() - .5) * 2, '#ecd29a', 1, .8, 0, 3);
}
function cam(dt) {
  const vh = p.speed > 4 && p.vf > 0 ? Math.atan2(p.vx, p.vz) : p.h, tgt = p.h + clamp(angDiff(vh, p.h), -.6, .6) * .55;
  camH = camSnap ? p.h : camH + angDiff(tgt, camH) * (1 - Math.exp(-5.5 * dt));
  const big = car.H > 2 ? 1.35 : 1, D = [8.2, 13, 0][camMode] * big + p.speed * .035, H = [3.3, 6.5, 0][camMode] * big, s = Math.sin(camH), c = Math.cos(camH);
  if (camMode === 2) { camP.set(p.x + Math.sin(p.h) * .35, p.visY + car.H + .15, p.z + Math.cos(p.h) * .35); look.set(p.x + Math.sin(p.h) * 20, p.visY + car.H - 1 - p.pitch * 20, p.z + Math.cos(p.h) * 20); }
  else {
    let d = D; for (let k = 2; k <= D; k += .5) if (city.inside(p.x - s * k, p.z - c * k, p.visY + H * Math.min(1, k / D * 1.1))) { d = Math.max(2.6, k - .7); break; }
    cam.d = camSnap || d < cam.d ? d : damp(cam.d, d, 3, dt); const t = cam.d / D;
    camP.set(p.x - s * cam.d, p.visY + lerp(H * 1.15, H, t), p.z - c * cam.d); look.set(p.x + s * 4, p.visY + 1.2, p.z + c * 4);
  }
  camera.position.copy(camP); if (shake > 0) { shake = Math.max(0, shake - dt * 1.8); camera.position.x += (Math.random() - .5) * shake; camera.position.y += (Math.random() - .5) * shake; }
  camera.position.y = Math.max(camera.position.y, .7); camera.lookAt(look);
  const f = (innerWidth < innerHeight ? 74 : 60) + (calm ? 0 : clamp(p.speed / 60, 0, 1) * 12 + (p.boost ? 7 : 0)); camera.fov = camSnap ? f : damp(camera.fov, f, 4, dt); camera.updateProjectionMatrix(); camSnap = false;
}

// ---------- Eingabe ----------
const KEY = { ArrowUp: 'gas', KeyW: 'gas', ArrowDown: 'brake', KeyS: 'brake', ArrowLeft: 'left', KeyA: 'left', ArrowRight: 'right', KeyD: 'right', Space: 'drift', ShiftLeft: 'nitro', ShiftRight: 'nitro' };
const horn = () => { audio.horn(spec.id); if (spec.id === 'polizei') { p.siren = !p.siren; hint(p.siren ? 'Blaulicht an!' : 'Blaulicht aus.', 1.5); } };
addEventListener('keydown', e => {
  if (e.ctrlKey || e.metaKey || e.altKey) return;
  if (mode === 'drive' && KEY[e.code]) { input.keys[KEY[e.code]] = true; e.preventDefault(); return; }
  if (e.repeat) return;
  if (mode === 'menu' && (e.code === 'Enter' || e.code === 'Space')) { e.preventDefault(); begin(); }
  else if (mode === 'drive') { if (e.code === 'KeyE') openShop(); else if (e.code === 'KeyH') horn(); else if (e.code === 'KeyC') nextCam(); else if (e.code === 'KeyM') nextRadio(); else if (e.code === 'KeyR') toRoad(); else if (e.code === 'Escape' || e.code === 'KeyP') setPause(true); }
  else if (mode === 'shop') { if (e.code === 'Escape' || e.code === 'KeyE') closeShop(); else if (e.code === 'ArrowRight' || e.code === 'ArrowLeft') { e.preventDefault(); choose((CARS.indexOf(sel) + (e.code === 'ArrowRight' ? 1 : CARS.length - 1)) % CARS.length); } }
  else if (mode === 'pause' && (e.code === 'Escape' || e.code === 'KeyP')) setPause(false);
});
addEventListener('keyup', e => { if (KEY[e.code]) input.keys[KEY[e.code]] = false; });
const release = () => { input.keys = {}; input.pad = {}; input.stick = 0; $('stick').firstElementChild.style.transform = ''; document.querySelectorAll('#pads .on').forEach(b => b.classList.remove('on')); };
addEventListener('blur', release);
for (const n of ['pointerdown', 'pointerup', 'keydown']) addEventListener(n, () => audio.wake(), true);
document.addEventListener('visibilitychange', () => { if (document.hidden) audio.sleep(); else audio.wake(); if (document.hidden && mode === 'drive') setPause(true); });
for (const [id, k] of [['tGas', 'gas'], ['tBrake', 'brake'], ['tNitro', 'nitro'], ['tDrift', 'drift']]) { const b = $(id), set = v => e => { e.preventDefault(); input.pad[k] = v; b.classList.toggle('on', v); if (v) b.setPointerCapture(e.pointerId); }; b.addEventListener('pointerdown', set(true)); for (const n of ['pointerup', 'pointercancel']) b.addEventListener(n, set(false)); }
$('tHorn').addEventListener('pointerdown', horn);
{ const st = $('stick'); let id = null; const mv = e => { const r = st.getBoundingClientRect(), v = clamp((e.clientX - r.left - r.width / 2) / (r.width * .36), -1, 1); input.stick = v; st.firstElementChild.style.transform = `translateX(${v * r.width * .27}px)`; };
  st.addEventListener('pointerdown', e => { id = e.pointerId; st.setPointerCapture(id); mv(e); }); st.addEventListener('pointermove', e => { if (e.pointerId === id) mv(e); });
  for (const n of ['pointerup', 'pointercancel']) st.addEventListener(n, () => { id = null; input.stick = 0; st.firstElementChild.style.transform = ''; }); }
document.addEventListener('contextmenu', e => e.preventDefault());
function readInput() {
  const k = input.keys, q = input.pad; let gp = null; try { gp = [...(navigator.getGamepads?.() || [])].find(Boolean); } catch (e) { /* im Rahmen gesperrt */ }
  const ax = gp && Math.abs(gp.axes[0]) > .12 ? gp.axes[0] : 0, b = i => gp?.buttons[i]?.value || 0;
  input.gas = Math.max(k.gas || q.gas ? 1 : 0, b(7)); input.brake = Math.max(k.brake || q.brake ? 1 : 0, b(6)); input.steer = clamp((k.right ? 1 : 0) - (k.left ? 1 : 0) + Math.sign(input.stick) * Math.abs(input.stick) ** 1.4 + ax, -1, 1);
  input.drift = !!(k.drift || q.drift || b(0)); input.nitro = !!(k.nitro || q.nitro || b(2) || b(5));
}
const radioName = () => STATIONS[S.radio]?.name || 'aus';
const nextRadio = () => { S.radio = (S.radio + 1) % (STATIONS.length + 1); audio.tune(S.radio); hint(`Radio: ${radioName()}`, 2); $('bRadio2').textContent = `Radio: ${radioName()}`; save.put(); };
const nextCam = () => { camMode = (camMode + 1) % 3; camSnap = true; };

// ---------- Autohaus ----------
const show = new THREE.Scene(), showCam = new THREE.PerspectiveCamera(32, 1, .1, 100); let sel = CARS[0], showCar = null, thumbs = {}, showA = .7;
function initShow() {
  show.background = new THREE.Color('#bcd9e6'); show.environment = scene.environment;
  const f = new THREE.Mesh(new THREE.CircleGeometry(40, 48).rotateX(-Math.PI / 2), new THREE.MeshLambertMaterial({ color: '#d9e6ea' })); f.receiveShadow = true;
  const d = new THREE.Mesh(new THREE.CylinderGeometry(3.9, 4.1, .3, 64), new THREE.MeshLambertMaterial({ color: '#f6c915' })); d.position.y = .15; d.receiveShadow = true;
  const d2 = new THREE.Mesh(new THREE.CylinderGeometry(3.6, 3.6, .02, 64), new THREE.MeshLambertMaterial({ color: '#ffffff' })); d2.position.y = .31; d2.receiveShadow = true;
  const l = new THREE.DirectionalLight('#fff', 2); l.position.set(5, 9, 6); l.castShadow = true; l.shadow.mapSize.set(1024, 1024); Object.assign(l.shadow.camera, { left: -6, right: 6, top: 6, bottom: -6 }); l.shadow.normalBias = .03;
  show.fog = new THREE.Fog('#bcd9e6', 16, 40); show.add(f, d, d2, l, new THREE.HemisphereLight('#fff', '#a9b7bd', .9));
}
function makeThumbs() { // kleine Bilder für das Regal
  const rt = new THREE.WebGLRenderTarget(240, 112, { samples: 4 }), s = new THREE.Scene(), c = new THREE.PerspectiveCamera(24, 240 / 112, .1, 60); s.environment = scene.environment; const l = new THREE.DirectionalLight('#fff', 3); l.position.set(3, 6, 5); s.add(l, new THREE.HemisphereLight('#fff', '#999', 1.5));
  const buf = new Uint8Array(240 * 112 * 4), cv = document.createElement('canvas'); cv.width = 240; cv.height = 112; const g = cv.getContext('2d'); const enc = v => 255 * Math.pow(v / 255, 1 / 2.2);
  for (const q of CARS) {
    const k = buildCar(q); k.root.rotation.y = .95; s.add(k.root); const R = Math.max(k.L, 4) * 1.95; c.position.set(0, R * .3, R); c.lookAt(0, k.H * .47, 0);
    renderer.setRenderTarget(rt); renderer.setClearColor(0, 0); renderer.clear(); renderer.render(s, c); renderer.readRenderTargetPixels(rt, 0, 0, 240, 112, buf); renderer.setRenderTarget(null);
    const im = g.createImageData(240, 112); for (let y = 0; y < 112; y++) for (let x = 0; x < 240; x++) { const a = ((111 - y) * 240 + x) * 4, b = (y * 240 + x) * 4; for (let i = 0; i < 3; i++) im.data[b + i] = enc(buf[a + i]); im.data[b + 3] = buf[a + 3]; }
    g.putImageData(im, 0, 0); thumbs[q.id] = cv.toDataURL(); s.remove(k.root); k.root.traverse(o => o.geometry && o.geometry !== Batch.unit && o.geometry.dispose());
  }
  rt.dispose();
}
function choose(i) {
  sel = CARS[i]; if (showCar) show.remove(showCar.root); showCar = buildCar(sel, S.paint[sel.id]); showCar.root.position.y = .32; show.add(showCar.root);
  const own = S.owned.includes(sel.id), miss = sel.price - S.money;
  $('cName').textContent = sel.name; $('cPerk').textContent = sel.perk;
  $('cStats').innerHTML = [['Tempo', sel.top / 64], ['Antritt', sel.acc / 46], ['Kurven', (sel.grip / 9.5 + sel.turn / 2.7) / 2]].map(([n, v]) => `<dt>${n}</dt><dd><i style="width:${Math.round(v * 100)}%"></i></dd>`).join('');
  $('paints').hidden = !own || sel.id === 'gold';
  $('paints').innerHTML = PAINTS.map((c, k) => `<button data-c="${k}" style="background:${c || sel.color}" aria-label="${c ? 'Farbe ' + k : 'Originalfarbe'}" aria-pressed="${(S.paint[sel.id] || null) === c}"></button>`).join('');
  const b = $('buy'); b.textContent = own ? (S.car === sel.id ? 'Damit fahre ich' : 'Einsteigen') : miss > 0 ? `Es fehlen ${euro(miss)}` : `Kaufen für ${euro(sel.price)}`; b.classList.toggle('no', !own && miss > 0);
  $('shopMoney').textContent = euro(S.money);
  $('tuning').innerHTML = Object.entries(TUNE).map(([k, t]) => { const n = S.up[k], c = t.cost[n]; return `<button data-t="${k}" ${c ? '' : 'disabled'}><strong>${t.name}</strong><span>${t.cost.map((_, i) => `<i class="${i < n ? 'on' : ''}"></i>`).join('')}</span><small>${c ? `${t.text}, ${euro(c)}` : 'voll ausgebaut'}</small></button>`; }).join('');
  const sh = $('shelf'), sc = sh.scrollLeft; sh.innerHTML = CARS.map((q, k) => { const o = S.owned.includes(q.id); return `<button data-i="${k}" class="${o ? 'mine' : q.price > S.money ? 'poor' : ''}" aria-pressed="${q === sel}"><img src="${thumbs[q.id]}" alt="">${q.name}<small>${o ? 'gehört dir' : euro(q.price)}</small></button>`; }).join(''); sh.scrollLeft = sc;
  const e = sh.children[i]; sh.scrollTo({ left: e.offsetLeft - sh.clientWidth / 2 + e.clientWidth / 2, behavior: calm ? 'auto' : 'smooth' });
}
$('shelf').addEventListener('click', e => { const b = e.target.closest('button'); if (b) { audio.click(); choose(+b.dataset.i); } });
$('paints').addEventListener('click', e => { const b = e.target.closest('button'); if (!b) return; const c = PAINTS[+b.dataset.c]; if (c) S.paint[sel.id] = c; else delete S.paint[sel.id]; audio.noise(5000, .3, .12); if (S.car === sel.id) setCar(sel.id); choose(CARS.indexOf(sel)); save.put(); });
$('tuning').addEventListener('click', e => { const b = e.target.closest('button'); if (!b) return; const k = b.dataset.t, c = TUNE[k].cost[S.up[k]]; if (!c || c > S.money) return audio.no(); S.money -= c; S.up[k]++; money.magnet = S.up.magnet * 3; audio.buy(); choose(CARS.indexOf(sel)); save.put(); });
$('buy').addEventListener('click', () => {
  if (!S.owned.includes(sel.id)) { if (sel.price > S.money) return audio.no(); S.money -= sel.price; S.owned.push(sel.id); setCar(sel.id); audio.buy(); choose(CARS.indexOf(sel)); showA += TAU; save.put(); return; }
  setCar(sel.id); save.put(); closeShop();
});
function openShop() { if (quest.now) { hint('Erst den Auftrag fertig fahren.', 2); return; } mode = 'shop'; shopLock = true; release(); $('shop').hidden = false; document.body.classList.add('shopping'); choose(Math.max(0, CARS.findIndex(c => c.id === S.car))); }
function closeShop() { mode = 'drive'; shown = S.money; $('shop').hidden = true; document.body.classList.remove('shopping'); p.vx = p.vz = 0; camSnap = true; hint(spec.id === 'polizei' ? (touch ? 'Hupe schaltet das Blaulicht.' : 'H schaltet das Blaulicht.') : spec.perk, 3); }
$('bLeave').addEventListener('click', closeShop);

// ---------- Menü und Pause ----------
function begin() { if (mode !== 'menu') return; audio.start(); audio.mute(!S.sound); audio.tune(S.radio); mode = 'drive'; document.body.classList.remove('menu'); camSnap = true; hint(S.earned ? 'Willkommen zurück!' : 'Sammel Geld ein! Beim roten A auf der Karte gibt es neue Autos.', 6); document.activeElement?.blur(); }
$('start').addEventListener('click', begin);
let resetAsk = false;
function setPause(v) {
  mode = v ? 'pause' : 'drive'; $('pause').hidden = !v; release(); resetAsk = false;
  audio.duck(v ? 'pause' : '');
  if (!v) return;
  audio.engine(spec.id, 0, 1, 0, 0, 0, true); $('bRadio2').textContent = `Radio: ${radioName()}`; $('bReset').textContent = 'Neu anfangen'; $('bSound').textContent = S.sound ? 'Ton: an' : 'Ton: aus'; $('bGfx').textContent = S.high ? 'Grafik: schön' : 'Grafik: schnell';
  $('totals').innerHTML = [['Verdient', euro(S.earned)], ['Autos', `${S.owned.length} von ${CARS.length}`], ['Sterne', `${S.stars.length} von ${city.stars.length}`], ['Fahrgäste', S.rides], ['Rennen', S.races]].map(([a, b]) => `<dt>${a}</dt><dd>${b}</dd>`).join(''); save.put();
}
$('bPause').addEventListener('click', () => setPause(true)); $('resume').addEventListener('click', () => setPause(false));
$('bShop').addEventListener('click', openShop); $('bCam').addEventListener('click', nextCam); $('bRadio').addEventListener('click', nextRadio); $('bRadio2').addEventListener('click', nextRadio); $('cancel').addEventListener('click', () => quest.end(false));
$('bSound').addEventListener('click', () => { S.sound = !S.sound; audio.mute(!S.sound); $('bSound').textContent = S.sound ? 'Ton: an' : 'Ton: aus'; });
function quality() { renderer.shadowMap.enabled = S.high; sky.sun.castShadow = S.high; scene.traverse(o => { if (o.material) for (const m of [].concat(o.material)) m.needsUpdate = true; }); resize(); }
$('bGfx').addEventListener('click', () => { S.high = !S.high; $('bGfx').textContent = S.high ? 'Grafik: schön' : 'Grafik: schnell'; quality(); });
$('bReset').addEventListener('click', () => { if (!resetAsk) { resetAsk = true; $('bReset').textContent = 'Wirklich alles löschen?'; return; } save.data = FRESH(); save.put(); location.reload(); });

// ---------- Ablauf ----------
let acc = 0, saveT = 0, last = 0, beepAt = 0;
function sounds(dt) {
  audio.duck('');
  let water = 0; for (const o of city.props) if (o.water > 0) water = Math.max(water, 1 - Math.hypot(o.hx - p.x, o.hz - p.z) / 40);
  audio.ambient(dt, clamp((Math.max(Math.abs(p.x), Math.abs(p.z)) - 270) / 55, 0, 1), sky.night, water, p.siren);
  const left = quest.now ? Math.ceil(quest.now.left) : 0; if (left && left <= 6 && left !== beepAt) audio.beep(); beepAt = left; // letzte Sekunden
}
function tick(dt) {
  time += dt;
  if (mode === 'drive' || mode === 'menu') {
    if (mode === 'drive') {
      readInput(); acc = Math.min(acc + dt, .1); while (acc >= 1 / 120) { step(1 / 120); acc -= 1 / 120; }
      hitTraffic(dt); quest.update(dt); money.update(dt, p, p.r, pick);
      if (p.skidding && p.speed > 8 && p.slip > 3) { p.drift += dt; p.nitro = Math.min(1, p.nitro + dt * .12); } else { if (p.drift > 1.1) { const b = Math.round(p.drift * p.drift * 14) * 10 * (spec.id === 'rallye' ? 2 : 1); earn(b, `Drift! +${euro(b)}`, true); } p.drift = 0; }
      p.nitro = Math.min(1, p.nitro + dt * (spec.id === 'formel' ? .07 : .035) * (p.boost ? 0 : 1));
      sounds(dt); audio.engine(spec.id, p.speed, upTop(), input.gas, p.skidding ? clamp(p.slip / 9, .3, 1) : 0, p.boost); hud(dt);
      if ((saveT += dt) > 8) { saveT = 0; save.put(); }
    } else money.update(dt, { x: 1e4, y: 0, z: 1e4 }, 0, () => {});
    traffic.update(dt, p); people.update(dt, p, time); props.update(dt, p, p.r); pose(dt); fx.update(dt); sky.update(dt, p);
    if (mode === 'menu') { const a = .55 + Math.sin(time * .12) * .5; camera.fov = innerWidth < innerHeight ? 74 : 50; camera.updateProjectionMatrix(); camera.position.set(p.x + Math.sin(a) * 8.5, 1.9, p.z + Math.cos(a) * 8.5 - 1); camera.lookAt(p.x - (innerWidth > innerHeight ? 1.8 : 0), 2.1, p.z); }
    else cam(dt);
    city.sea.position.y = -.45 + Math.sin(time * .7) * .06;
    const L = lamp; L.intensity = sky.night * 260; if (sky.night > .02) { L.position.set(p.x + Math.sin(p.h) * 1.5, p.visY + 1.3, p.z + Math.cos(p.h) * 1.5); L.target.position.set(p.x + Math.sin(p.h) * 20, p.visY, p.z + Math.cos(p.h) * 20); }
    renderer.render(scene, camera);
  } else if (mode === 'shop') {
    audio.engine(spec.id, 0, 1, 0, 0, 0, true); audio.duck('shop'); showA += dt * .45; showCar.root.rotation.y = showA; for (const w of showCar.wheels) w.piv.rotation.y = w.front ? .35 : 0;
    const port = innerWidth < innerHeight, a = innerWidth / innerHeight; showCam.aspect = a; showCam.fov = port ? 46 : 32; showCam.position.set(0, 3.6, port ? 17 : 14); showCam.lookAt(0, port ? -1.5 : .6, 0); showCam.updateProjectionMatrix(); renderer.render(show, showCam);
  }
}
function frame(t) { requestAnimationFrame(frame); const dt = Math.min(.05, (t - last) / 1000 || .016); last = t; if (mode !== 'pause') tick(dt); }

const lamp = new THREE.SpotLight('#fff0c8', 0, 60, .5, .6, 1.4); scene.add(lamp, lamp.target);
document.fonts.ready.then(() => Promise.all([document.fonts.load('800 20px Barlow'), document.fonts.load('600 20px Barlow')]).catch(() => {})).then(() => {
  sky.init(scene, touch ? 1024 : 2048);
  // Umgebungslicht für Lack und Glas: heller Himmel, dunkler Boden
  const env = new THREE.Scene(), eg = new THREE.SphereGeometry(50, 32, 16), ec = [], c1 = new THREE.Color('#5fa6e0'), c2 = new THREE.Color('#f4fbff'), c3 = new THREE.Color('#5a5c5e'); for (let i = 0; i < eg.attributes.position.count; i++) { const y = eg.attributes.position.getY(i) / 50, c = y < -.02 ? c3 : c2.clone().lerp(c1, clamp(y * 1.5, 0, 1)); ec.push(c.r, c.g, c.b); } eg.setAttribute('color', new THREE.Float32BufferAttribute(ec, 3)); env.add(new THREE.Mesh(eg, new THREE.MeshBasicMaterial({ vertexColors: true, side: THREE.BackSide })));
  const pan = new THREE.Mesh(new THREE.PlaneGeometry(30, 12), new THREE.MeshBasicMaterial({ color: new THREE.Color(5, 5, 5), side: THREE.DoubleSide })); pan.position.set(10, 34, 12); pan.lookAt(0, 0, 0); env.add(pan);
  const pm = new THREE.PMREMGenerator(renderer); scene.environment = pm.fromScene(env, .02).texture;
  buildCity(scene); fx.init(scene); money.init(scene, S.stars); money.magnet = S.up.magnet * 3; traffic.init(scene, touch ? 20 : 30); people.init(scene, touch ? 40 : 70); props.init(); quest.init();
  // Ausstellungsstücke im Autohaus
  [['sport', -13], ['formel', -4.5], ['rakete', 4.5], ['muskel', 13]].forEach(([id, x], i) => { const k = buildCar(CARS.find(c => c.id === id)); k.root.position.set(city.shop.x + x, .45, city.shop.z - 20.5); k.root.rotation.y = .5 - i * .3; scene.add(k.root); });
  setCar(S.car); initShow(); makeThumbs(); if (!S.high) quality(); resize(); addEventListener('resize', resize);
  window.__spiel = { p, S, city, traffic, money, quest, sky, input, tick, step, setCar, openShop, closeShop, begin, get mode() { return mode; }, stop() { frame = () => {}; } }; // für Tests
  requestAnimationFrame(frame);
});
