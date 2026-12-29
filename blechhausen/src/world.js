// Belebte Welt: Himmel, Verkehr, Fußgänger, Geld, Effekte.
'use strict';

// ---------- Himmel und Tageszeit ----------
const sky = {
  t: .3, night: 0,
  // Zeit, Zenit, Horizont, Sonnenfarbe, Sonne, Umgebung, Nacht
  keys: [
    [0, '#0a1230', '#25315c', '#9fb4ff', .55, .75, 1], [.13, '#1b2a5c', '#c4708a', '#ff9a6a', .7, .9, .8], [.2, '#3d79bd', '#ffd3a0', '#ffc58a', 2.2, 1.3, .1],
    [.32, '#2f86d6', '#cfe9f5', '#fff1d6', 3.2, 1.7, 0], [.62, '#2f7fd0', '#d9ecf2', '#ffeccb', 3.2, 1.7, 0], [.76, '#3a5fa8', '#ffb070', '#ff9c4e', 2.5, 1.2, .15],
    [.84, '#2a2f6b', '#e8687a', '#ff7a55', 1, .9, .75], [.92, '#0a1230', '#25315c', '#9fb4ff', .55, .75, 1], [1, '#0a1230', '#25315c', '#9fb4ff', .55, .75, 1]],
  init(scene, shadowSize) {
    this.scene = scene;
    this.u = { top: { value: new THREE.Color() }, hor: { value: new THREE.Color() }, sun: { value: new THREE.Vector3(0, 1, 0) }, sc: { value: new THREE.Color() }, night: { value: 0 } };
    this.dome = new THREE.Mesh(new THREE.SphereGeometry(900, 32, 20), new THREE.ShaderMaterial({
      side: THREE.BackSide, depthWrite: false, fog: false, uniforms: this.u,
      vertexShader: 'varying vec3 d;void main(){d=normalize(position);gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}',
      fragmentShader: `varying vec3 d;uniform vec3 top,hor,sun,sc;uniform float night;
        float h(vec2 p){return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5);}
        float n(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y);}
        void main(){vec3 v=normalize(d);float y=max(v.y,0.);vec3 c=mix(hor,top,pow(smoothstep(0.,.62,y),.62));
        float s=max(dot(v,sun),0.);c+=sc*(pow(s,900.)*3.+pow(s,14.)*.22)*(1.-night*.6);
        if(y>.02){vec2 p=v.xz/(y+.16)*1.5;float q=n(p)*.55+n(p*2.3)*.3+n(p*5.1)*.15;float k=smoothstep(.55,.8,q)*smoothstep(.02,.2,y);c=mix(c,mix(vec3(1.),hor,.35)*(1.-night*.8),k*.75);
        vec2 g=floor(v.xz/(y+.3)*90.);c+=vec3(step(.9965,h(g)))*night*(1.-k)*smoothstep(.05,.3,y);}
        gl_FragColor=vec4(c,1.);
        #include <colorspace_fragment>
        }`,
    }));
    this.dome.frustumCulled = false; scene.add(this.dome);
    this.sun = new THREE.DirectionalLight('#fff', 3); this.sun.castShadow = true; this.sun.shadow.mapSize.set(shadowSize, shadowSize);
    const c = this.sun.shadow.camera; c.left = c.bottom = -75; c.right = c.top = 75; c.near = 10; c.far = 420; this.sun.shadow.bias = -.0006; this.sun.shadow.normalBias = .12;
    this.hemi = new THREE.HemisphereLight('#fff', '#8a7a66', 1.5); scene.add(this.sun, this.sun.target, this.hemi);
    scene.fog = new THREE.Fog('#cfe9f5', 160, 620);
  },
  update(dt, pos) {
    this.t = (this.t + dt / 300) % 1;
    const K = this.keys; let i = 0; while (i < K.length - 2 && K[i + 1][0] <= this.t) i++;
    const a = K[i], b = K[i + 1], k = (this.t - a[0]) / (b[0] - a[0]), C = n => new THREE.Color(a[n]).lerp(new THREE.Color(b[n]), k);
    this.u.top.value.copy(C(1)); this.u.hor.value.copy(C(2)); this.u.sc.value.copy(C(3)); this.sun.color.copy(C(3));
    this.sun.intensity = lerp(a[4], b[4], k); this.hemi.intensity = lerp(a[5], b[5], k); this.night = this.u.night.value = lerp(a[6], b[6], k);
    this.hemi.color.copy(C(1)).lerp(new THREE.Color('#fff8ee'), .78);
    const ang = clamp((this.t - .14) / .72, 0, 1) * Math.PI, el = this.night > .9 ? .9 : Math.max(.22, Math.sin(ang) * 1.05);
    const dir = new THREE.Vector3(Math.cos(this.night > .9 ? 1.1 : ang) * .9, el, .55).normalize();
    this.u.sun.value.copy(dir); this.dome.position.set(pos.x, 0, pos.z);
    const gx = Math.round(pos.x / 4) * 4, gz = Math.round(pos.z / 4) * 4; // grobe Schritte, sonst flimmern die Schatten
    this.sun.target.position.set(gx, 0, gz); this.sun.position.set(gx, 0, gz).addScaledVector(dir, 200);
    this.scene.fog.color.copy(this.u.hor.value);
    this.scene.environmentIntensity = lerp(.85, .18, this.night);
    for (const m of city.windowMats) m.emissiveIntensity = m.userData.sign ? .1 + this.night * .6 : this.night * .95;
    city.glassMat.emissiveIntensity = this.night * .55; city.halo.material.opacity = this.night * .8; city.pool.material.opacity = this.night * .5;
  },
};

// ---------- Partikel, Reifenspuren ----------
const fx = {
  n: 500, i: 0, skidI: 0,
  init(scene) {
    const n = this.n; this.v = new Float32Array(n * 3); this.life = new Float32Array(n); this.max = new Float32Array(n).fill(1); this.grav = new Float32Array(n); this.sz = new Float32Array(n); this.grow = new Float32Array(n);
    const g = this.g = new THREE.BufferGeometry();
    for (const [k, s] of [['position', 3], ['color', 3], ['data', 2]]) g.setAttribute(k, new THREE.BufferAttribute(new Float32Array(n * s), s).setUsage(THREE.DynamicDrawUsage));
    this.m = new THREE.ShaderMaterial({
      transparent: true, depthWrite: false, uniforms: { map: { value: city.dot }, h: { value: 800 } },
      vertexShader: 'attribute vec3 color;attribute vec2 data;uniform float h;varying vec4 c;void main(){c=vec4(color,data.y);vec4 p=modelViewMatrix*vec4(position,1.);gl_PointSize=data.x*h/max(1.,-p.z);gl_Position=projectionMatrix*p;}',
      fragmentShader: 'uniform sampler2D map;varying vec4 c;void main(){float a=smoothstep(.0,.6,texture2D(map,gl_PointCoord).a)*c.a;if(a<.01)discard;gl_FragColor=vec4(c.rgb,a);\n#include <colorspace_fragment>\n}',
    });
    const p = new THREE.Points(g, this.m); p.frustumCulled = false; p.renderOrder = 5; scene.add(p);
    const S = this.S = 700; this.sp = new Float32Array(S * 18); const sg = this.sg = new THREE.BufferGeometry(); sg.setAttribute('position', new THREE.BufferAttribute(this.sp, 3).setUsage(THREE.DynamicDrawUsage));
    const sm = new THREE.Mesh(sg, new THREE.MeshBasicMaterial({ color: '#15171a', transparent: true, opacity: .42, depthWrite: false, side: THREE.DoubleSide, polygonOffset: true, polygonOffsetFactor: -3 })); sm.frustumCulled = false; scene.add(sm);
  },
  add(x, y, z, vx, vy, vz, color, size, life, grav = 0, grow = 0) {
    const i = this.i = (this.i + 1) % this.n, P = this.g.attributes.position, c = fx.c.set(color);
    P.setXYZ(i, x, y, z); this.v.set([vx, vy, vz], i * 3); this.life[i] = this.max[i] = life; this.grav[i] = grav; this.sz[i] = size; this.grow[i] = grow;
    this.g.attributes.color.setXYZ(i, c.r, c.g, c.b);
  },
  c: new THREE.Color(),
  burst(x, y, z, colors, n, sp = 5, size = .35, grav = 9) { for (let i = 0; i < n; i++) { const a = Math.random() * TAU, u = Math.random(); this.add(x, y, z, Math.cos(a) * sp * u, sp * (.4 + Math.random() * .8), Math.sin(a) * sp * u, colors[i % colors.length], size, .5 + Math.random() * .5, grav); } },
  skid(a, b, w) { // Viereck zwischen zwei Radpositionen
    const dx = b.x - a.x, dz = b.z - a.z, l = Math.hypot(dx, dz) || 1, nx = -dz / l * w, nz = dx / l * w, o = this.skidI = (this.skidI + 1) % this.S;
    this.sp.set([a.x + nx, a.y, a.z + nz, a.x - nx, a.y, a.z - nz, b.x + nx, b.y, b.z + nz, b.x + nx, b.y, b.z + nz, a.x - nx, a.y, a.z - nz, b.x - nx, b.y, b.z - nz], o * 18); this.sg.attributes.position.needsUpdate = true;
  },
  update(dt) {
    const P = this.g.attributes.position, D = this.g.attributes.data;
    for (let i = 0; i < this.n; i++) {
      if (this.life[i] <= 0) { D.setXY(i, 0, 0); continue; }
      this.life[i] -= dt; const o = i * 3; this.v[o + 1] -= this.grav[i] * dt; this.sz[i] += this.grow[i] * dt;
      P.setXYZ(i, P.getX(i) + this.v[o] * dt, Math.max(.1, P.getY(i) + this.v[o + 1] * dt), P.getZ(i) + this.v[o + 2] * dt);
      D.setXY(i, this.sz[i], Math.max(0, this.life[i] / this.max[i]) * (this.grav[i] ? 1 : .5));
    }
    P.needsUpdate = D.needsUpdate = this.g.attributes.color.needsUpdate = true;
  },
};

// ---------- Geld ----------
const WORTH = { coin: 10, bill: 50, bag: 250, star: 1000 };
const money = {
  items: [], magnet: 0, M: new THREE.Matrix4(), q: new THREE.Quaternion(), e: new THREE.Euler(), s: new THREE.Vector3(), v: new THREE.Vector3(), time: 0,
  init(scene, foundStars) {
    const G = {}, coinFace = q => { const b = q; for (const s of [1, -1]) { b.at(new THREE.TorusGeometry(.52, .05, 3, 14), 0, 0, s * .08, '#fff0a0'); b.box(-.05, -.02, s * .1, .36, .07, .03, '#8a5a00'); b.box(-.05, .13, s * .1, .36, .07, .03, '#8a5a00'); b.at(new THREE.TorusGeometry(.24, .05, 3, 8, Math.PI * 1.35), .08, .08, s * .1, '#8a5a00', 0, 0, Math.PI * .33); } };
    let b = G.coin = new Batch(); b.at(new THREE.CylinderGeometry(.6, .6, .14, 16), 0, 0, 0, '#ffc21a', Math.PI / 2); coinFace(b);
    b = G.bill = new Batch(); for (let i = 0; i < 3; i++) { b.box(0, -.25 + i * .2, 0, 1.5, .16, .8, '#57b26a', i * .12); b.box(0, -.255 + i * .2, 0, .3, .172, .82, '#f4efe2', i * .12); }
    b = G.bag = new Batch(); b.at(new THREE.SphereGeometry(.75, 14, 12), 0, 0, 0, '#c79a5b', 0, 0, 0, 1, .95, 1); b.at(new THREE.CylinderGeometry(.42, .25, .4, 10), 0, .88, 0, '#c79a5b'); b.at(new THREE.TorusGeometry(.27, .07, 6, 12), 0, .72, 0, '#c3161c', Math.PI / 2); for (const s of [1, -1]) { b.at(new THREE.CylinderGeometry(.42, .42, .06, 18), 0, 0, s * .72, '#ffc21a', Math.PI / 2); b.box(0, -.16, s * .76, .1, .32, .03, '#8a5a00'); b.box(0, -.08, s * .76, .28, .06, .03, '#8a5a00'); b.box(0, .04, s * .76, .28, .06, .03, '#8a5a00'); }
    b = G.star = new Batch(); const sh = new THREE.Shape(); for (let i = 0; i < 10; i++) { const r = i % 2 ? .5 : 1.1, a = i * TAU / 10 + Math.PI / 2; i ? sh.lineTo(Math.cos(a) * r, Math.sin(a) * r) : sh.moveTo(Math.cos(a) * r, Math.sin(a) * r); } b.at(new THREE.ExtrudeGeometry(sh, { depth: .3, bevelSize: .08, bevelThickness: .08, bevelSegments: 1 }), 0, 0, -.15, '#ffe14a');
    const cap = { coin: 420, bill: 220, bag: 60, star: 12 }; this.mesh = {}; this.used = {};
    for (const k in G) {
      const m = new THREE.InstancedMesh(G[k].build(), new THREE.MeshStandardMaterial({ vertexColors: true, metalness: k === 'coin' || k === 'star' ? .55 : .05, roughness: .35, emissive: k === 'coin' ? '#7a4a00' : k === 'star' ? '#8a5a00' : '#2a2008', emissiveIntensity: .7 }), cap[k]);
      m.castShadow = true; m.frustumCulled = false; m.count = 0; scene.add(m); this.mesh[k] = m; m.userData.cap = cap[k];
    }
    for (const [x, z, y] of city.bags) this.put('bag', x, z, { y, home: true });
    for (const [x, y, z] of city.flyers) this.put('bag', x, z, { y: y - 1, home: true });
    for (const [x, z] of city.bills) this.put('bill', x, z, { home: true });
    city.stars.forEach(([x, y, z], i) => { if (!foundStars.includes(i)) this.put('star', x, z, { y, star: i }); });
    for (let i = 0; i < 46; i++) this.trail();
  },
  put(kind, x, z, o = {}) { const it = { kind, x, z, y: (o.y ?? city.ground(x, z, .3)) + (kind === 'star' ? 1.5 : 1), on: true, rt: 0, vy: 0, life: Infinity, ph: x + z, ...o, y0: 0 }; it.y0 = it.y = (o.y ?? city.ground(x, z, .3)) + (kind === 'star' ? 1.5 : 1); this.items.push(it); return it; },
  // Münzreihe auf einer Fahrspur; ist sie leer, entsteht sie woanders neu
  trail() {
    const g = { n: 0 }; const i = Math.floor(Math.random() * 10), j = Math.floor(Math.random() * 9), along = Math.random() < .5, side = [-3.6, 3.6, 0][Math.floor(Math.random() * 3)], wave = Math.random() < .3 ? 2.5 : 0;
    for (let k = 0; k < 7; k++) { const a = block(j) - 15 + k * 5, c = road(i) + side * (wave ? 0 : 1) + Math.sin(k * 1.05) * wave; this.put('coin', along ? c : a, along ? a : c, { trail: g }); g.n++; }
  },
  drop(kind, x, y, z, sp = 6, life = 25) { const a = Math.random() * TAU; const it = this.put(kind, x, z, { life }); it.y = y; it.vy = 5 + Math.random() * 5; it.vx = Math.cos(a) * sp * Math.random(); it.vz = Math.sin(a) * sp * Math.random(); it.fall = true; it.wait = .5; return it; },
  update(dt, p, r, onGet) {
    this.time += dt; const count = { coin: 0, bill: 0, bag: 0, star: 0 }, R = r + 1.0; let trails = 0, dead = false;
    for (const it of this.items) {
      if (!it.on) { if (it.home && (it.rt -= dt) < 0 && Math.hypot(it.x - p.x, it.z - p.z) > 45) { it.on = true; it.y = it.y0; it.x = it.hx ?? it.x; it.z = it.hz ?? it.z; } else continue; }
      if (it.life !== Infinity && (it.life -= dt) < 0) { it.on = false; it.gone = dead = true; continue; }
      if (it.fall) { it.vy -= 16 * dt; it.y += it.vy * dt; if (it.vx) { const nx = it.x + it.vx * dt, nz = it.z + it.vz * dt; if (!city.inside(nx, nz, it.y)) { it.x = nx; it.z = nz; } } const g = city.ground(it.x, it.z, it.y) + 1; if (it.y < g) { it.y = g; it.vy = Math.abs(it.vy) > 3 ? -it.vy * .4 : 0; it.vx = (it.vx || 0) * .5; it.vz = (it.vz || 0) * .5; if (!it.vy) it.fall = false; } }
      if (it.wait > 0) it.wait -= dt;
      const dx = p.x - it.x, dy = p.y + .8 - it.y, dz = p.z - it.z, d = Math.hypot(dx, dz);
      if (!(it.wait > 0) && Math.abs(dy) < 2.6) {
        if (d < R) {
          it.on = false; it.rt = 50; onGet(it);
          if (it.trail && --it.trail.n === 0) trails++;
          if (!it.home) it.gone = dead = true; continue;
        }
        if (this.magnet && it.kind !== 'star' && d < R + this.magnet) { if (it.home && it.hx === undefined) { it.hx = it.x; it.hz = it.z; } const k = (18 + p.speed) * dt / d; it.x += dx * k; it.z += dz * k; }
      }
      if (d > 190 || (it.life < 4 && Math.floor(it.life * 6) % 2)) continue;
      const m = this.mesh[it.kind], c = count[it.kind]; if (c >= m.userData.cap) continue;
      this.e.set(0, this.time * 2.6 + it.ph, 0); this.M.compose(this.v.set(it.x, it.y + Math.sin(this.time * 3 + it.ph) * .14, it.z), this.q.setFromEuler(this.e), this.s.setScalar(it.kind === 'star' ? 1.2 : 1));
      m.setMatrixAt(c, this.M); count[it.kind]++;
    }
    if (dead) this.items = this.items.filter(i => !i.gone);
    while (trails--) this.trail();
    for (const k in count) { this.mesh[k].count = count[k]; this.mesh[k].instanceMatrix.needsUpdate = true; }
  },
};

// ---------- Verkehr ----------
const DIR = [[0, 1], [1, 0], [0, -1], [-1, 0]];
const traffic = {
  cars: [], held: {},
  init(scene, n) {
    const kinds = ['mini', 'hatch', 'sedan', 'pickup', 'muscle', 'rally'], cols = ['#c8d2d8', '#2b5f8f', '#a33b32', '#3c7a4a', '#e2ded4', '#7d5a8a', '#d98a3a', '#2f3a45', '#5aa7a0'];
    const geos = kinds.flatMap((k, i) => [0, 1].map(q => trafficGeo(k, cols[(i * 2 + q) % cols.length])));
    this.mats = [new THREE.MeshLambertMaterial({ vertexColors: true }), new THREE.MeshLambertMaterial({ vertexColors: true })];
    for (let i = 0; i <= n; i++) {
      const van = i === n, g = van ? vanGeo() : geos[i % geos.length], o = new THREE.Group();
      for (const [b, m] of [[g.paint, this.mats[0]], [g.trim, this.mats[1]]]) { const q = new THREE.Mesh(b, m); q.castShadow = true; q.receiveShadow = true; o.add(q); }
      scene.add(o);
      const c = { o, van, L: g.L, W: g.W, x: 0, z: 0, y: 0, vy: 0, h: 0, v: 0, vx: 0, vz: 0, spin: 0, out: 0, flat: 0, hits: 5, off: 0, cruise: van ? 13 : 8 + Math.random() * 4, node: null };
      this.cars.push(c); this.place(c, null);
    }
    this.van = this.cars.at(-1);
  },
  place(c, p) { // an zufälliger Straße einsetzen, nicht vor der Nase des Spielers
    for (let k = 0; k < 40; k++) {
      const i = Math.floor(Math.random() * 10), j = Math.floor(Math.random() * 10), d = Math.floor(Math.random() * 4), bi = i + DIR[d][0], bj = j + DIR[d][1];
      if (bi < 0 || bi > N || bj < 0 || bj > N) continue;
      const f = DIR[d], x = road(i) + f[0] * (14 + Math.random() * 30) - f[1] * 3.6, z = road(j) + f[1] * (14 + Math.random() * 30) + f[0] * 3.6;
      if (p && Math.hypot(x - p.x, z - p.z) < 110 || this.cars.some(q => q !== c && Math.hypot(x - q.x, z - q.z) < 12) || Math.hypot(x + 20, z - 36) < 25) continue;
      this.free(c); Object.assign(c, { x, z, y: 0, vy: 0, h: Math.atan2(f[0], f[1]), v: c.cruise, vx: 0, vz: 0, spin: 0, out: 0, flat: 0, hits: 5, off: 0, dir: d, bi, bj, turning: false, stuck: 0 }); this.aim(c); c.o.visible = true; return;
    }
  },
  free(c) { if (c.node && this.held[c.node] === c) delete this.held[c.node]; c.node = null; },
  aim(c) { const f = DIR[c.dir]; const q = c.turning ? 11 : -11; c.tx = road(c.bi) + f[0] * q - f[1] * 3.6; c.tz = road(c.bj) + f[1] * q + f[0] * 3.6; },
  update(dt, p) {
    for (const c of this.cars) {
      if (c.off > 0) { c.off -= dt; if (c.off <= 0) this.place(c, p); continue; }
      if (c.flat > 0) { c.flat -= dt; if (c.flat <= 0) { fx.burst(c.x, .6, c.z, ['#ffffff', '#c9cfd4'], 14, 4, 1, 1); c.o.visible = false; c.off = 3; } c.o.scale.y = .3; c.o.position.set(c.x, .05, c.z); continue; }
      if (c.out > 0) { // angestoßen: rutschen, dann weiterfahren
        c.out -= dt; c.x += c.vx * dt; c.z += c.vz * dt; c.h += c.spin * dt; const k = Math.exp(-1.6 * dt); c.vx *= k; c.vz *= k; c.spin *= k;
        const w = city.push(c.x, c.z, 0, 1.4); if (w) { c.x = w.x; c.z = w.z; const d = c.vx * w.nx + c.vz * w.nz; if (d < 0) { c.vx -= 1.5 * d * w.nx; c.vz -= 1.5 * d * w.nz; } }
        c.v = 0;
      } else {
        const dx = c.tx - c.x, dz = c.tz - c.z, d = Math.hypot(dx, dz), fx_ = Math.sin(c.h), fz = Math.cos(c.h); let want = c.cruise;
        const key = c.bi + '_' + c.bj;
        if (d < 3.2 || (d < 9 && dx * fx_ + dz * fz < 0)) {
          if (c.turning) { this.free(c); const f = DIR[c.dir]; c.bi += f[0]; c.bj += f[1]; c.turning = false; this.aim(c); }
          else if (!this.held[key] || this.held[key] === c || this.held[key].node !== key) {
            const o = [0, 1, 3].map(q => (c.dir + q) % 4).filter(q => { const a = c.bi + DIR[q][0], b = c.bj + DIR[q][1]; return a >= 0 && a <= N && b >= 0 && b <= N; });
            this.held[key] = c; c.node = key; c.dir = o[Math.floor(Math.random() * o.length)]; c.turning = true; this.aim(c);
          } else want = 0;
        } else if (!c.turning && d < 14 && this.held[key] && this.held[key] !== c) want = 4;
        if (c.turning) want = Math.min(want, 7);
        for (const q of this.cars) if (q !== c && !q.off) { const ax = q.x - c.x, az = q.z - c.z, a = ax * fx_ + az * fz; if (a > 0 && a < 11 && Math.abs(ax * fz - az * fx_) < 2 && Math.cos(q.h - c.h) > -.3) want = Math.min(want, Math.max(0, (a - 6.5) * 2)); }
        { const ax = p.x - c.x, az = p.z - c.z, a = ax * fx_ + az * fz, s = Math.abs(ax * fz - az * fx_); if (!c.van && a > 0 && a < 13 && s < 2.4 && p.y < 2) { want = Math.min(want, Math.max(0, (a - 7) * 2)); if (c.v < 1 && !p.siren && (c.wait = (c.wait || 0) + dt) > 2.5) { c.wait = -3; if (mode === 'drive') audio.horn('auto', .6); } } if (p.siren && a < 25 && a > -40 && s < 8) want = 0; if (c.van && Math.hypot(ax, az) < 35) want *= 1.35; }
        c.stuck = c.v < .5 ? c.stuck + dt : 0; if (c.stuck > 14 && Math.hypot(p.x - c.x, p.z - c.z) > 60) { this.place(c, p); continue; }
        c.v = lerp(c.v, want, 1 - Math.exp(-(want < c.v ? 5 : 1.6) * dt));
        c.h += clamp(angDiff(Math.atan2(dx, dz), c.h) * 3.4, -2.2, 2.2) * dt * clamp(c.v / 4, 0, 1); c.x += Math.sin(c.h) * c.v * dt; c.z += Math.cos(c.h) * c.v * dt;
      }
      c.vy -= 25 * dt; c.y += c.vy * dt; const g = city.ground(c.x, c.z, .2); if (c.y < g) { c.y = g; c.vy = 0; }
      c.o.scale.y = 1; c.o.position.set(c.x, c.y, c.z); c.o.rotation.set(0, c.h, c.out > 0 ? clamp(c.spin * .04, -.2, .2) : 0);
    }
  },
};

// ---------- Fußgänger: weichen immer rechtzeitig aus ----------
const people = {
  list: [],
  init(scene, n) {
    const cols = ['#c8372d', '#2b7a78', '#e3a72f', '#31538f', '#7a3f73', '#f4efe2', '#ec5fa3', '#3c7a4a'], skin = ['#f2c9a0', '#d79b6c', '#8d5a3a', '#f7d9bd'];
    const M = c => new THREE.MeshLambertMaterial(c ? { color: c } : {});
    const body = new THREE.CapsuleGeometry(.24, .5, 3, 8), head = new THREE.SphereGeometry(.21, 10, 8), leg = new THREE.BoxGeometry(.15, .55, .18).translate(0, -.27, 0);
    this.m = [new THREE.InstancedMesh(body, M(), n), new THREE.InstancedMesh(head, M(), n), new THREE.InstancedMesh(leg, M('#2f3a45'), n * 2)];
    for (const m of this.m) { m.frustumCulled = false; m.castShadow = true; scene.add(m); }
    for (let i = 0; i < n; i++) {
      this.m[0].setColorAt(i, new THREE.Color(cols[i % cols.length])); this.m[1].setColorAt(i, new THREE.Color(skin[i % 4]));
      this.list.push({ bx: block(Math.floor(Math.random() * 9)), bz: block(Math.floor(Math.random() * 9)), s: Math.random() * 180, d: Math.random() < .5 ? 1 : -1, v: 1.1 + Math.random() * .8, ox: 0, oz: 0, jy: 0, jv: 0, x: 0, z: 0 });
    }
  },
  M: new THREE.Matrix4(), Q: new THREE.Quaternion(), E: new THREE.Euler(), V: new THREE.Vector3(), S: new THREE.Vector3(1, 1, 1), A: new THREE.Matrix4(),
  update(dt, p, time) {
    const r = 21.8;
    this.list.forEach((a, i) => {
      a.s = (a.s + a.v * a.d * dt + 8 * r) % (8 * r); const k = Math.floor(a.s / (2 * r)), u = a.s % (2 * r) - r;
      const [lx, lz, h] = [[u, -r, Math.PI / 2], [r, u, 0], [-u, r, -Math.PI / 2], [-r, -u, Math.PI]][k];
      let x = a.bx + lx + a.ox, z = a.bz + lz + a.oz; const dx = x - p.x, dz = z - p.z, d = Math.hypot(dx, dz) || 1;
      if (d < 3.2 + p.speed * .22 && Math.abs(p.y) < 2.5 && (d < 3.4 || p.vx * dx + p.vz * dz > 0)) { // Hechtsprung quer zur Fahrtrichtung
        const s = Math.sign(p.vx * dz - p.vz * dx) || 1, q = (p.speed || 1), w = 9 * dt; a.ox += (-p.vz / q * s * .8 + dx / d * .5) * w; a.oz += (p.vx / q * s * .8 + dz / d * .5) * w; if (a.jy <= 0) { a.jv = 4.5; if (p.speed > 8 && Math.random() < .3) game.shout(); }
      } else { a.ox *= 1 - .6 * dt; a.oz *= 1 - .6 * dt; }
      a.jv -= 14 * dt; a.jy = Math.max(0, a.jy + a.jv * dt); if (!a.jy) a.jv = 0; a.x = x; a.z = z;
      const run = a.jy > 0, y = .15 + a.jy, face = a.d > 0 ? h : h + Math.PI, sw = Math.sin(time * 7 + i) * .5;
      this.E.set(run ? .5 : 0, face, 0, 'YXZ'); this.Q.setFromEuler(this.E); this.M.compose(this.V.set(x, y, z), this.Q, this.S);
      this.m[0].setMatrixAt(i, this.A.copy(this.M).multiply(tmpT(0, .98, 0))); this.m[1].setMatrixAt(i, this.A.copy(this.M).multiply(tmpT(0, 1.62, 0)));
      for (const q of [0, 1]) this.m[2].setMatrixAt(i * 2 + q, this.A.copy(this.M).multiply(tmpT(q ? .11 : -.11, .6, 0)).multiply(tmpR.makeRotationX(q ? sw : -sw)));
    });
    for (const m of this.m) m.instanceMatrix.needsUpdate = true;
  },
};
const tmpM = new THREE.Matrix4(), tmpR = new THREE.Matrix4(), tmpT = (x, y, z) => tmpM.makeTranslation(x, y, z);

// ---------- Umfahrbare Gegenstände ----------
const props = {
  M: new THREE.Matrix4(), Q: new THREE.Quaternion(), E: new THREE.Euler(), V: new THREE.Vector3(), S: new THREE.Vector3(1, 1, 1),
  set(p) { this.E.set(p.rx || 0, p.ry, p.rz || 0, 'YXZ'); this.M.compose(this.V.set(p.x, p.y, p.z), this.Q.setFromEuler(this.E), this.S); p.mesh.setMatrixAt(p.i, this.M); p.mesh.instanceMatrix.needsUpdate = true; },
  init() { for (const p of city.props) { p.y = p.y0 = city.ground(p.x, p.z, .3); this.set(p); } },
  halo(p, on) { if (p.halo === undefined) return; const a = city.halo.geometry.attributes.position; a.setY(p.halo, on ? 5.35 : -50); a.needsUpdate = true; tmpM.makeTranslation(p.hx + Math.cos(p.hry) * 2, on ? .24 : -50, p.hz - Math.sin(p.hry) * 2); city.pool.setMatrixAt(p.halo, tmpM); city.pool.instanceMatrix.needsUpdate = true; },
  update(dt, c, r) {
    for (const p of city.props) {
      const dx = p.x - c.x, dz = p.z - c.z, d = Math.hypot(dx, dz), ball = p.kind === 'ball', R = r + (ball ? 1.3 : .35);
      if (d < R && c.y < 1.6 && (ball || !p.down) && c.speed > 1.5) {
        const s = c.speed; p.down = .001; p.moving = true; p.vx = c.vx * (ball ? 1.3 : .9) + dx * 2; p.vz = c.vz * (ball ? 1.3 : .9) + dz * 2; p.vy = 2 + s * (ball ? .22 : .16); p.wx = (Math.random() - .3) * s * .35; p.wz = (Math.random() - .5) * s * .35;
        if (!ball) { audio.crash(.25); this.halo(p, false); c.vx *= .97; c.vz *= .97; }
        if (p.kind === 'crate') { fx.burst(p.x, 1, p.z, ['#b98146', '#8c5b2c'], 14, 7, .5); for (let i = 0; i < 4; i++) money.drop('coin', p.x + dx, 1, p.z + dz, 7); p.moving = false; p.y = -20; this.set(p); }
        if (p.kind === 'hydrant') p.water = 7;
      }
      if (p.water > 0) { p.water -= dt; for (let i = 0; i < 2; i++) fx.add(p.hx, .3, p.hz, (Math.random() - .5) * 3, 11 + Math.random() * 3, (Math.random() - .5) * 3, '#c4ecff', .5, 1.3, 14); }
      if (p.moving) {
        p.vy -= 20 * dt; p.x += p.vx * dt; p.y += p.vy * dt; p.z += p.vz * dt; p.rx = (p.rx || 0) + p.wx * dt; p.rz = (p.rz || 0) + p.wz * dt;
        const w = city.push(p.x, p.z, p.y, .4); if (w) { p.x = w.x; p.z = w.z; const q = p.vx * w.nx + p.vz * w.nz; if (q < 0) { p.vx -= 1.6 * q * w.nx; p.vz -= 1.6 * q * w.nz; } }
        const g = city.ground(p.x, p.z, p.y + .5) + (ball ? 0 : .18); if (p.y < g) { p.y = g; p.vy = Math.abs(p.vy) > 2 ? -p.vy * (ball ? .6 : .35) : 0; const f = ball ? .985 : .7; p.vx *= f; p.vz *= f; p.wx *= f; p.wz *= f; if (ball) { p.wx = 0; p.wz = 0; } else if (Math.abs(p.vx) + Math.abs(p.vz) < .3) { p.moving = false; if (p.kind === 'lamp') { p.rx = Math.PI / 2; p.rz = 0; } } }
        this.set(p);
      }
      if (p.down && (p.down += dt) > 35 && d > 70) { Object.assign(p, { x: p.hx, y: p.y0, z: p.hz, ry: p.hry, rx: 0, rz: 0, down: 0, moving: false, water: 0 }); this.set(p); this.halo(p, true); }
    }
  },
};
