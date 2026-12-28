// Zeichnet die Runde aus der Ego-Sicht (Three.js). Bekommt den Stand aus sim.js und dessen Ereignisse,
// ändert selbst nichts an den Regeln. Wird es zu langsam, sinken Auflösung und Schatten.
import { ARENA, FORMS, MAP, PLAYER, ROBOT, WEAPONS } from './balance.js';
import { angleDiff, clamp } from './geometry.js';
import { robotShieldUp } from './robot.js';
import { COLOR, M, THREE, arrowModel, buildArm, buildAvatar, buildRamp, buildRobot, surfaces, weaponModels } from './models.js';

const SCALES = [2, 1.6, 1.25, 1];
const MAX_BITS = 220;
const SLASH = { knife: 0.2, katana: 0.28 }; // Dauer des Hiebs, sonst Sense
const TRACER = { pistol: 1.5, revolver: 2, sniper: 1.6, smg: 0.8, shotgun: 0.6, katana: 2.2 }; // Größe der Leuchtspur
const PUFFS = 11; // Ballen je Rauchwolke
const BLADES = ['scythe', 'knife', 'katana', 'bow', 'medkit'];
const KICK = { rifle: 0.55, smg: 0.4, bow: 0.5, shotgun: 1.9, sniper: 2.2, revolver: 1.7 };
const HALF = Math.PI / 2;
const lerp = (a, b, t) => a + (b - a) * t;
const flat = (color, opacity) => new THREE.MeshBasicMaterial({ color, transparent: true, opacity, depthWrite: false, side: THREE.DoubleSide, toneMapped: false });

export class View {
  constructor(canvas) {
    this.canvas = canvas;
    this.gl = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: 'high-performance' });
    this.gl.shadowMap.enabled = true;
    this.gl.shadowMap.type = THREE.PCFShadowMap;
    this.gl.toneMapping = THREE.ACESFilmicToneMapping;
    this.gl.toneMappingExposure = 1.12;
    this.gl.autoClear = false;
    this.quality = 0;
    this.slowT = 0;
    this.time = 0;
    this.icons = this.renderIcons();

    this.scene = new THREE.Scene();
    this.scene.fog = new THREE.Fog('#cfe0ef', 30, 95);
    this.camera = new THREE.PerspectiveCamera(PLAYER.view, 1, 0.05, 160);
    this.camera.rotation.order = 'YXZ';
    this.hands = new THREE.Scene();
    this.handCamera = new THREE.PerspectiveCamera(56, 1, 0.01, 10);
    this.buildWorld();
    this.buildHands();
    this.buildEffects();
    this.robots = new Map();
    this.avatar = buildAvatar();
    this.avatar.root.visible = false;
    this.scene.add(this.avatar.root);
    this.reset();
    this.resize();
  }

  // ---------- Aufbau ----------

  lights(scene, shadow) {
    scene.add(new THREE.HemisphereLight('#dcecff', '#8b8f9c', 1.9));
    const sun = new THREE.DirectionalLight('#fff1d8', 2.7);
    sun.position.set(-9, 22, -13);
    scene.add(sun);
    if (!shadow) return;
    sun.castShadow = true;
    sun.shadow.mapSize.set(2048, 2048);
    Object.assign(sun.shadow.camera, { left: -20, right: 20, top: 15, bottom: -15, near: 4, far: 50 });
    sun.shadow.bias = -0.0006;
    sun.shadow.normalBias = 0.03;
    const mid = new THREE.Object3D();
    mid.position.set((ARENA.w * M) / 2, 0, (ARENA.h * M) / 2);
    sun.position.add(mid.position);
    sun.target = mid;
    scene.add(mid);
  }

  buildWorld() {
    const { scene } = this, W = ARENA.w * M, H = ARENA.h * M;
    this.lights(scene, true);
    const sky = new THREE.Mesh(new THREE.SphereGeometry(120, 24, 16), new THREE.MeshBasicMaterial({ map: surfaces.sky(), side: THREE.BackSide, fog: false, toneMapped: false }));
    sky.position.set(W / 2, 0, H / 2);
    scene.add(sky);

    const ground = new THREE.Mesh(new THREE.PlaneGeometry(W, H), new THREE.MeshStandardMaterial({ map: surfaces.floor(), roughness: 0.85 }));
    ground.rotation.x = -HALF;
    ground.position.set(W / 2, 0, H / 2);
    ground.receiveShadow = true;
    scene.add(ground);
    const outside = new THREE.Mesh(new THREE.CircleGeometry(118, 32), new THREE.MeshLambertMaterial({ color: '#8a97a8' }));
    outside.rotation.x = -HALF;
    outside.position.set(W / 2, -0.06, H / 2);
    scene.add(outside);

    // Linien auf dem Boden
    const mark = (geometry, color, opacity, x, z) => {
      const m = new THREE.Mesh(geometry, new THREE.MeshLambertMaterial({ color, transparent: true, opacity, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 }));
      m.rotation.x = -HALF; m.position.set(x, 0.006, z); m.receiveShadow = true; scene.add(m); return m;
    };
    mark(new THREE.RingGeometry(4.4, 4.62, 64), '#ffffff', 0.85, W / 2, H / 2);
    for (const s of [-1, 1]) mark(new THREE.PlaneGeometry(0.2, H / 2 - 4.6), '#ffffff', 0.85, W / 2, H / 2 + s * (H / 4 + 2.3));
    for (const [p, c] of [[MAP.playerStart, COLOR.orange], [MAP.robotStart, COLOR.cobalt]]) {
      mark(new THREE.CircleGeometry(1.35, 40), c, 0.35, p.x * M, p.y * M);
      mark(new THREE.RingGeometry(1.35, 1.52, 40), c, 1, p.x * M, p.y * M);
    }

    // Wände mit Schriftzügen
    const tex = surfaces.wall(), tall = 3.4, thick = 0.5;
    for (const [w, x, z, turn] of [[W, W / 2, -thick / 2, 0], [W, W / 2, H + thick / 2, Math.PI], [H, -thick / 2, H / 2, HALF], [H, W + thick / 2, H / 2, -HALF]]) {
      const map = tex.clone();
      map.repeat.set(Math.round(w / 3.4), 1);
      map.wrapS = THREE.RepeatWrapping;
      const side = new THREE.MeshStandardMaterial({ map, roughness: 0.7 }), cap = new THREE.MeshStandardMaterial({ color: '#3a455c', roughness: 0.6 });
      const wall = new THREE.Mesh(new THREE.BoxGeometry(w + thick * 2, tall, thick), [cap, cap, cap, cap, side, side]);
      wall.position.set(x, tall / 2, z);
      wall.rotation.y = turn;
      wall.receiveShadow = wall.castShadow = true;
      scene.add(wall);
      const words = surfaces.text(w === W ? "PEER'S KAMPFARENA" : 'KOBOLT GEGEN DICH', '#2c3850');
      const sign = new THREE.Mesh(new THREE.PlaneGeometry(8.4, 1.31), new THREE.MeshBasicMaterial({ map: words, transparent: true, opacity: 0.9 }));
      sign.position.set(x, 2.55 - 0.72, z).add(new THREE.Vector3(0, 0, thick / 2 + 0.012).applyAxisAngle(new THREE.Vector3(0, 1, 0), turn));
      sign.rotation.y = turn;
      scene.add(sign);
    }

    // Stadt drumherum: ein einziges Instanz-Netz
    const towers = new THREE.InstancedMesh(new THREE.BoxGeometry(1, 1, 1), new THREE.MeshLambertMaterial(), 90), m = new THREE.Matrix4(), c = new THREE.Color();
    let s = 9;
    const rnd = () => (s = (s * 16807) % 2147483647) / 2147483647;
    for (let i = 0; i < 90; i++) {
      const a = (i / 90) * Math.PI * 2 + rnd() * 0.05, d = 27 + rnd() * 34, w = 4 + rnd() * 6, h = 5 + rnd() * rnd() * 26 + (d - 27) * 0.2;
      m.makeScale(w, h, 4 + rnd() * 6).setPosition(W / 2 + Math.cos(a) * d, h / 2 - 0.1, H / 2 + Math.sin(a) * d * 0.9);
      towers.setMatrixAt(i, m);
      towers.setColorAt(i, c.set(['#e8edf4', '#cdd8e6', '#b4c4d8', '#dfe5ec', '#97acc6', '#f0c9a6'][Math.floor(rnd() * 6)]));
    }
    scene.add(towers);

    // Deckungen
    const container = surfaces.container(), crate = new THREE.MeshStandardMaterial({ map: surfaces.crate(), roughness: 0.8 });
    const paint = ['#3c6fd1', '#e0642f', '#e0642f', '#2f9e8f', '#2f9e8f'];
    const rampTop = new THREE.MeshStandardMaterial({ map: surfaces.ramp(), roughness: 0.7 }), rampSide = new THREE.MeshStandardMaterial({ color: '#66738b', roughness: 0.65 });
    let boxes = 0;
    this.covers = MAP.covers.map((q) => {
      const w = q.w * M, h = q.height * M, d = q.h * M;
      let mesh;
      if (q.up) {
        mesh = buildRamp(w, h, d, q.up, rampTop, rampSide);
        mesh.position.set((q.x + q.w / 2) * M, 0, (q.y + q.h / 2) * M);
        scene.add(mesh);
        return mesh;
      }
      if (q.solid) {
        const color = paint[boxes++];
        const side = (len) => { const t = container.clone(); t.wrapS = THREE.RepeatWrapping; t.repeat.set(Math.max(1, Math.round(len / 2)), 1); return new THREE.MeshStandardMaterial({ map: t, color, roughness: 0.55, metalness: 0.15 }); };
        const top = new THREE.MeshStandardMaterial({ map: surfaces.roof(w, d, color), roughness: 0.6 });
        mesh = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), [side(d), side(d), top, top, side(w), side(w)]);
        const rim = new THREE.LineSegments(new THREE.EdgesGeometry(mesh.geometry), new THREE.LineBasicMaterial({ color: new THREE.Color(color).multiplyScalar(0.45) }));
        mesh.add(rim);
      } else mesh = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), crate.clone());
      mesh.position.set((q.x + q.w / 2) * M, h / 2, (q.y + q.h / 2) * M);
      mesh.castShadow = mesh.receiveShadow = true;
      scene.add(mesh);
      return mesh;
    });
  }

  buildHands() {
    this.lights(this.hands, false);
    this.held = new THREE.Group();
    this.hands.add(this.held);
    this.weapons = {};
    // Lage der Waffe und der beiden Hände je Waffe
    const poses = {
      rifle: { at: [0.25, -0.27, -0.66], turn: [0, 0.06, 0], right: [0, -0.17, 0.07, -0.25, 0.1], left: [-0.03, -0.09, -0.4, -0.35, -0.55], tip: -0.86 },
      pistol: { at: [0.2, -0.22, -0.68], turn: [0, 0.05, 0], right: [0, -0.15, 0.03, -0.25, 0.05], left: [-0.05, -0.17, 0.02, -0.3, -0.45], tip: -0.4 },
      scythe: { at: [0.42, -0.36, -0.95], turn: [-0.35, 0.3, -0.3], right: [0, -0.18, 0.02, -0.4, 0.1], left: [0, 0.24, 0.02, -0.5, -0.5] },
      bomb: { at: [0.3, -0.31, -0.88], turn: [0.1, 0, -0.2], right: [0, -0.09, 0.07, -0.35, 0.1], left: null },
      bow: { at: [0.16, -0.2, -0.78], turn: [0, 0.05, -0.35], right: null, left: [0, -0.02, 0.05, -0.3, -0.35] },
      shotgun: { at: [0.25, -0.27, -0.66], turn: [0, 0.06, 0], right: [0, -0.16, 0.1, -0.25, 0.1], left: [-0.03, -0.09, -0.42, -0.35, -0.55], tip: -0.84 },
      sniper: { at: [0.24, -0.27, -0.62], turn: [0, 0.05, 0], right: [0, -0.16, 0.11, -0.25, 0.1], left: [-0.03, -0.08, -0.42, -0.35, -0.55], tip: -1.18 },
      flare: { at: [0.2, -0.22, -0.68], turn: [0, 0.05, 0], right: [0, -0.15, 0.05, -0.25, 0.05], left: null, tip: -0.36 },
      smg: { at: [0.21, -0.23, -0.66], turn: [0, 0.06, 0], right: [0, -0.15, 0.05, -0.25, 0.05], left: [-0.02, -0.2, -0.14, -0.4, -0.45], tip: -0.4 },
      revolver: { at: [0.2, -0.22, -0.68], turn: [0, 0.05, 0], right: [0, -0.15, 0.07, -0.25, 0.05], left: null, tip: -0.46 },
      knife: { at: [0.27, -0.24, -0.68], turn: [-0.7, 0.2, 0.25], right: [0.02, -0.06, 0.02, -1.25, 0.05], left: null },
      katana: { at: [0.3, -0.33, -0.8], turn: [-0.45, 0.25, 0.2], right: [0, -0.02, 0.02, -0.75, 0.1], left: [0, -0.16, 0.02, -0.75, -0.45] },
      chainsaw: { at: [0.27, -0.3, -0.72], turn: [0.05, 0.12, 0], right: [0, 0, 0.18, -0.2, 0.1], left: [0, 0.17, -0.02, -0.5, -0.5] },
      smoke: { at: [0.3, -0.31, -0.88], turn: [0.1, 0, -0.2], right: [0, -0.1, 0.05, -0.35, 0.1], left: null },
      medkit: { at: [0.22, -0.32, -0.84], turn: [0.15, -0.1, 0], right: [0.18, -0.03, 0.04, -0.3, 0.2], left: [-0.18, -0.03, 0.04, -0.3, -0.3] },
      frost: { at: [0.22, -0.25, -0.7], turn: [0, 0.06, 0], right: [0, -0.16, 0.05, -0.25, 0.05], left: [-0.03, -0.09, -0.16, -0.35, -0.5], tip: -0.44 },
    };
    for (const [id, pose] of Object.entries(poses)) {
      const g = new THREE.Group();
      const model = weaponModels[id]();
      g.add(model);
      for (const side of ['right', 'left']) if (pose[side]) {
        const [x, y, z, up, turn] = pose[side], arm = buildArm();
        arm.position.set(x, y, z);
        arm.rotation.set(-up, turn, 0, 'YXZ');
        g.add(arm);
      }
      g.visible = false;
      this.held.add(g);
      this.weapons[id] = { g, pose, model };
    }
    this.muzzle = new THREE.Mesh(new THREE.IcosahedronGeometry(0.05, 0), new THREE.MeshBasicMaterial({ color: '#ffe9a0', toneMapped: false }));
    this.held.add(this.muzzle);
    const arc = new THREE.RingGeometry(0.55, 0.95, 26, 1, 0, 2.3);
    this.slashMesh = new THREE.Mesh(arc, flat(COLOR.cyan, 0.5));
    this.slashMesh.position.set(0, -0.12, -0.9);
    this.slashMesh.rotation.set(-1.25, 0, 0);
    this.hands.add(this.slashMesh);
  }

  buildEffects() {
    const { scene } = this, cube = new THREE.BoxGeometry(1, 1, 1);
    this.chunks = new THREE.InstancedMesh(cube, new THREE.MeshLambertMaterial(), MAX_BITS);
    this.sparks = new THREE.InstancedMesh(cube, new THREE.MeshBasicMaterial({ toneMapped: false }), MAX_BITS);
    for (const m of [this.chunks, this.sparks]) { m.frustumCulled = false; m.setColorAt(0, new THREE.Color()); scene.add(m); }

    const mine = new THREE.MeshBasicMaterial({ color: '#ffe27a', toneMapped: false }), core = new THREE.MeshBasicMaterial({ color: '#fff2ee', toneMapped: false });
    this.myShots = Array.from({ length: 26 }, () => { const m = new THREE.Mesh(new THREE.BoxGeometry(0.8, 0.026, 0.026), mine); scene.add(m); return m; });
    this.hisShots = Array.from({ length: 20 }, () => {
      const m = new THREE.Mesh(new THREE.SphereGeometry(1, 12, 9), core);
      m.add(new THREE.Mesh(new THREE.SphereGeometry(1.75, 12, 9), flat(COLOR.red, 0.55)));
      scene.add(m); return m;
    });
    this.bombMeshes = Array.from({ length: 2 }, () => { const m = weaponModels.bomb(); m.scale.setScalar(2); scene.add(m); return m; });
    this.blasts = Array.from({ length: 3 }, () => { const m = new THREE.Mesh(new THREE.IcosahedronGeometry(1, 3), flat('#ffb04a', 0.8)); m.visible = false; scene.add(m); return m; });
    this.blastLight = new THREE.PointLight('#ffb35c', 0, 14, 1.6);
    scene.add(this.blastLight);

    // Besondere Geschosse, Strahlen, Rauch, Eis
    this.arrows = Array.from({ length: 3 }, () => { const m = arrowModel(); m.scale.setScalar(1.5); scene.add(m); return m; });
    this.flares = Array.from({ length: 3 }, () => { const m = new THREE.Mesh(new THREE.SphereGeometry(0.1, 10, 8), new THREE.MeshBasicMaterial({ color: '#fff0b0', toneMapped: false })); m.add(new THREE.Mesh(new THREE.SphereGeometry(0.2, 10, 8), flat('#ff5a2a', 0.5))); scene.add(m); return m; });
    const rod = new THREE.BoxGeometry(1, 1, 1).translate(0.5, 0, 0);
    this.sight = new THREE.Mesh(rod, flat(COLOR.cyan, 0.65));
    this.beam = new THREE.Mesh(rod, flat('#9ff0ff', 0.75));
    this.beamGlow = new THREE.Mesh(rod, flat(COLOR.cyan, 0.28));
    for (const m of [this.sight, this.beam, this.beamGlow]) { m.visible = false; m.frustumCulled = false; scene.add(m); }
    this.puffs = new THREE.InstancedMesh(new THREE.IcosahedronGeometry(1, 2), new THREE.MeshLambertMaterial({ color: '#dfe6ee', transparent: true, opacity: 0.36, depthWrite: false }), PUFFS * 2);
    this.puffs.frustumCulled = false;
    this.puffs.count = 0;
    scene.add(this.puffs);
    this.ice = new THREE.Mesh(new THREE.IcosahedronGeometry(1, 1), flat('#9fe8ff', 0.3));
    this.ice.visible = false;
    scene.add(this.ice);

    // Vorwarnungen am Boden und Ziellinie
    const floorFlat = (g, mat, y) => { const m = new THREE.Mesh(g, mat); m.rotation.x = -HALF; m.position.y = y; const holder = new THREE.Group(); holder.add(m); holder.visible = false; scene.add(holder); return holder; };
    const lane = () => new THREE.PlaneGeometry(1, 1, 40, 1).translate(0.5, 0, 0);
    this.lane = floorFlat(lane(), flat(COLOR.red, 0.4), 0.02);
    this.laneFill = floorFlat(lane(), flat(COLOR.red, 0.6), 0.03);
    const { arc } = ROBOT.swing, fan = new THREE.CircleGeometry(1, 30, -arc, arc * 2);
    this.fan = floorFlat(fan, flat(COLOR.red, 0.35), 0.02);
    this.fanFill = floorFlat(fan, flat(COLOR.red, 0.6), 0.03);
    this.laser = new THREE.Mesh(new THREE.BoxGeometry(1, 1, 1).translate(0.5, 0, 0), flat(COLOR.red, 0.8));
    this.laser.visible = false;
    scene.add(this.laser);
    this.target = floorFlat(new THREE.RingGeometry(0.94, 1, 48), flat(COLOR.orange, 0.95), 0.03);
    this.target.add(...[flat(COLOR.orange, 0.25)].map((mat) => { const m = new THREE.Mesh(new THREE.CircleGeometry(1, 48), mat); m.rotation.x = -HALF; m.position.y = 0.025; return m; }));
    this.arcDots = Array.from({ length: 12 }, () => { const m = new THREE.Mesh(new THREE.SphereGeometry(0.035, 8, 6), new THREE.MeshBasicMaterial({ color: '#ffffff', toneMapped: false })); m.visible = false; scene.add(m); return m; });
  }

  // Symbole für die Knöpfe: dieselben Modelle, einmal beim Start fotografiert.
  renderIcons() {
    const size = 240, scene = new THREE.Scene(), out = {};
    this.lights(scene, false);
    this.gl.setPixelRatio(1);
    this.gl.setSize(size, size, false);
    for (const [id, make] of Object.entries(weaponModels)) {
      const g = make(), cam = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 10), holder = new THREE.Group();
      holder.add(g);
      if (BLADES.includes(id)) { holder.rotation.z = id === 'medkit' ? 0 : -0.6; if (id === 'bow') g.rotation.y = HALF; cam.position.set(0, id === 'medkit' ? 0.8 : 0, 5); } else { holder.rotation.x = 0.32; cam.position.set(5, 0.9, 0.9); }
      holder.updateMatrixWorld(true);
      const box = new THREE.Box3().setFromObject(holder), mid = box.getCenter(new THREE.Vector3()), dim = box.getSize(new THREE.Vector3());
      const half = Math.max(dim.y, BLADES.includes(id) ? dim.x : dim.z) * 0.56;
      Object.assign(cam, { left: -half, right: half, top: half, bottom: -half });
      cam.updateProjectionMatrix();
      cam.position.add(mid);
      cam.lookAt(mid);
      scene.add(holder);
      this.gl.setClearColor(0, 0);
      this.gl.clear();
      this.gl.render(scene, cam);
      out[id] = this.canvas.toDataURL();
      scene.remove(holder);
    }
    return out;
  }

  robotFor(form) {
    let r = this.robots.get(form.version);
    if (!r) {
      r = buildRobot(form);
      r.root.visible = false;
      this.scene.add(r.root);
      this.robots.set(form.version, r);
    }
    return r;
  }

  // Alle Fassungen vorab bauen und Shader übersetzen, damit im Kampf nichts ruckelt.
  warmUp() {
    if (this.warm) return;
    this.warm = true;
    for (const f of FORMS) this.robotFor(f).root.visible = true;
    this.gl.compile(this.scene, this.camera);
    this.gl.compile(this.hands, this.handCamera);
    for (const f of FORMS) this.robotFor(f).root.visible = false;
  }

  reset() {
    this.bits = [];
    this.booms = [];
    this.shake = this.kick = this.roll = this.hurt = 0;
    this.slash = this.robotKick = this.robotSlash = this.blockT = 0;
    this.walk = this.robotWalk = 0;
    this.deadT = 0;
    this.drawT = 1;
    this.aimLag = { yaw: 0, pitch: 0 };
    this.lastYaw = null;
    this.robotYaw = null;
  }

  resize() {
    this.dpr = Math.min(window.devicePixelRatio || 1, SCALES[this.quality]);
    this.w = window.innerWidth;
    this.h = window.innerHeight;
    this.gl.setPixelRatio(this.dpr);
    this.gl.setSize(this.w, this.h, false);
    for (const cam of [this.camera, this.handCamera]) { cam.aspect = this.w / this.h; cam.updateProjectionMatrix(); }
  }

  watchSpeed(ms) {
    if (ms > 21 && ms < 200) this.slowT += ms; else this.slowT = Math.max(0, this.slowT - ms * 0.7);
    if (this.slowT < 1500) return;
    this.slowT = 0;
    if (this.quality < SCALES.length - 1) {
      do this.quality++; while (this.quality < SCALES.length - 1 && SCALES[this.quality] >= this.dpr);
      this.resize();
    } else if (this.gl.shadowMap.autoUpdate) {
      // Letzte Stufe: Schatten nur noch einmal, dann stehen sie.
      this.gl.shadowMap.autoUpdate = false;
      this.gl.shadowMap.needsUpdate = true;
    }
  }

  // Bildschirmposition eines Weltpunkts, `front` = vor der Kamera.
  project(x, y, z) {
    const v = (this.tmp ??= new THREE.Vector3()).set(x * M, z * M, y * M).project(this.camera);
    return { x: (v.x * 0.5 + 0.5) * this.w, y: (-v.y * 0.5 + 0.5) * this.h, front: v.z < 1 };
  }

  // ---------- Effekte ----------

  bit(o) {
    if (this.bits.length >= MAX_BITS) this.bits.shift();
    this.bits.push({ vx: 0, vy: 0, vz: 0, t: 0, life: 0.6, size: 0.06, gravity: 9, color: '#ffffff', lit: false, long: 1, spin: Math.random() * 9, ...o });
  }

  burst(x, y, z, n, { colors, speed = 4, up = 1.5, size = 0.06, life = 0.6, lit = false, gravity = 9, angle = null, spread = 1.4, long = 1 }) {
    for (let i = 0; i < n; i++) {
      const a = angle === null ? Math.random() * 6.283 : angle + (Math.random() - 0.5) * spread, v = speed * (0.3 + Math.random() * 0.8);
      this.bit({ x: x * M, y: z * M, z: y * M, vx: Math.cos(a) * v, vz: Math.sin(a) * v, vy: up * (Math.random() * 1.6 - 0.3), size: size * (0.6 + Math.random() * 0.8), life: life * (0.6 + Math.random() * 0.8), color: colors[Math.floor(Math.random() * colors.length)], lit, gravity, long });
    }
  }

  handle(e, round) {
    const metal = [COLOR.steel, COLOR.steelDark, COLOR.white, COLOR.cobalt], fire = ['#fff1b8', '#ffc24a', '#ff8a2a'], r = round.robot;
    const base = ['ko', 'shieldBreak', 'crash', 'dodge'].includes(e.type) ? r.z : e.type === 'playerDown' ? round.player.z : 0;
    switch (e.type) {
      case 'intro': this.reset(); break;
      case 'shot':
        if (e.by === 'player') { this.kick = KICK[e.weapon] ?? 1; this.flash = e.weapon === 'bow' ? 0 : 0.05; if (this.kick > 1.5) this.shake = Math.max(this.shake, 0.3); if (e.bullet) e.bullet.fromGun = true; } else { this.robotKick = e.weapon === 'heavy' ? 1.6 : 0.8; if (e.weapon === 'heavy') this.shake = Math.max(this.shake, 0.35); }
        break;
      case 'swing': if (e.by === 'player') this.slash = SLASH[e.weapon] ?? 0.34; else this.robotSlash = 0.3; break;
      case 'switch': this.drawT = 0; break;
      case 'hit': {
        if (e.burn) break;
        const big = e.damage > 20;
        this.burst(e.x, e.y, e.z, big ? 14 : 6, { colors: fire, speed: big ? 7 : 5, size: 0.03, life: 0.3, lit: true, angle: e.angle, long: 4 });
        this.burst(e.x, e.y, e.z, big ? 7 : 2, { colors: metal, speed: 3, size: 0.07, life: 0.8, angle: e.angle, spread: 2 });
        break;
      }
      case 'block':
        this.blockT = 0.12;
        this.burst(e.x, e.y, e.z, 5, { colors: [COLOR.cyan, '#ffffff'], speed: 5, size: 0.03, life: 0.25, lit: true, angle: e.angle, long: 4 });
        break;
      case 'deflect': this.guardT = 0.16; this.burst(e.x, e.y, e.z, 12, { colors: ['#ffffff', COLOR.cyan, '#ffe27a'], speed: 6, size: 0.03, life: 0.3, lit: true, angle: e.angle, long: 4 }); break;
      case 'smoke': this.burst(e.x, e.y, e.z + 20, 16, { colors: ['#dfe6ee', '#c2ccd8'], speed: 5, up: 1.5, size: 0.24, life: 0.7, gravity: 0 }); break;
      case 'playerHit': this.hurt = Math.min(1, 0.45 + e.damage / 45); this.shake = Math.max(this.shake, e.damage > 18 ? 0.9 : 0.4); break;
      case 'playerDown':
        this.burst(e.x, e.y, base + 60, 90, { colors: ['#ffffff', COLOR.cyan, '#ffd9a8'], speed: 2.4, up: 2.6, size: 0.075, life: 1.5, lit: true, gravity: -1.2 });
        break;
      case 'dodge': this.burst(e.x, e.y, base + 14, 9, { colors: ['#d8dde6', '#b9c0cc'], speed: 2.4, size: 0.13, life: 0.45, gravity: 0, angle: e.angle + Math.PI }); break;
      case 'coverHit': case 'spark':
        this.burst(e.x, e.y, Math.max(2, e.z ?? 60), 4, { colors: e.solid === false ? [COLOR.wood, '#7a5230'] : fire, speed: 3, size: e.solid === false ? 0.06 : 0.028, life: 0.35, lit: e.solid !== false, angle: e.angle + Math.PI, long: e.solid === false ? 1 : 3 });
        break;
      case 'coverBreak': this.burst(e.x, e.y, 46, 26, { colors: [COLOR.wood, '#a5713f', '#7a5230'], speed: 5, up: 3, size: 0.17, life: 0.95, long: 2.4 }); break;
      case 'explode': {
        this.booms.push({ x: e.x, y: e.y, z: e.z, r: e.r * M, t: 0 });
        const d = Math.hypot(e.x - round.player.x, e.y - round.player.y);
        this.shake = Math.max(this.shake, clamp(1.6 - d / 500, 0.3, 1.4));
        this.burst(e.x, e.y, e.z + 25, 34, { colors: fire, speed: 11, up: 5, size: 0.06, life: 0.55, lit: true, long: 3 });
        this.burst(e.x, e.y, e.z + 20, 18, { colors: ['#5b6270', '#7b8393', '#454b57'], speed: 4, up: 3, size: 0.28, life: 0.9, gravity: 1 });
        break;
      }
      case 'shieldBreak': this.burst(e.x, e.y, base + 60, 34, { colors: [COLOR.cyan, '#ffffff', COLOR.yellow, COLOR.graphite], speed: 7, up: 3.5, size: 0.12, life: 1 }); break;
      case 'crash': this.shake = Math.max(this.shake, 0.9); this.burst(e.x, e.y, base + 60, 16, { colors: metal, speed: 5, up: 3, size: 0.09, life: 0.9 }); break;
      case 'ko':
        if (e.winner !== 'player') break;
        this.booms.push({ x: e.x, y: e.y, z: base, r: 1.9, t: 0 });
        this.shake = 1;
        this.burst(e.x, e.y, base + 60, 60, { colors: [...metal, COLOR.cobaltDark, COLOR.graphite], speed: 7, up: 5, size: 0.13, life: 1.9 });
        this.burst(e.x, e.y, base + 60, 34, { colors: fire, speed: 11, up: 5, size: 0.05, life: 0.7, lit: true, long: 4 });
        break;
      default:
    }
    if (e.type === 'charge') this.shake = Math.max(this.shake, 0.3);
    if (e.type === 'telegraph') r.warnT = this.time;
  }

  updateBits(dt) {
    const m = (this.m ??= new THREE.Matrix4()), q = (this.q ??= new THREE.Quaternion()), p = (this.v ??= new THREE.Vector3()), s = (this.s ??= new THREE.Vector3()), dir = (this.d ??= new THREE.Vector3()), X = (this.X ??= new THREE.Vector3(1, 0, 0)), c = (this.c ??= new THREE.Color());
    const eye = this.camera.position;
    let a = 0, b = 0, keep = 0;
    for (const o of this.bits) {
      o.t += dt;
      if (o.t >= o.life) continue;
      this.bits[keep++] = o;
      o.vy -= o.gravity * dt;
      const drag = Math.exp(-1.6 * dt);
      o.vx *= drag; o.vz *= drag;
      o.x += o.vx * dt; o.y += o.vy * dt; o.z += o.vz * dt;
      if (o.y < o.size / 2 && o.vy < 0) { o.y = o.size / 2; o.vy *= -0.4; o.vx *= 0.7; o.vz *= 0.7; }
      // Direkt vor der Linse würden Trümmer das ganze Bild verdecken.
      const near = Math.hypot(o.x - eye.x, o.y - eye.y, o.z - eye.z);
      if (near < 0.7) continue;
      const f = o.t / o.life, size = o.size * (f > 0.65 ? (1 - f) / 0.35 : 1) * Math.min(1, near / 2.2);
      dir.set(o.vx, o.vy, o.vz).normalize();
      if (o.lit && o.long > 1) q.setFromUnitVectors(X, dir); else q.setFromAxisAngle(dir, o.spin * o.t);
      m.compose(p.set(o.x, o.y, o.z), q, s.set(size * o.long, size, size));
      const mesh = o.lit ? this.sparks : this.chunks, i = o.lit ? a++ : b++;
      mesh.setMatrixAt(i, m);
      mesh.setColorAt(i, c.set(o.color));
    }
    this.bits.length = keep;
    this.sparks.count = a; this.chunks.count = b;
    for (const mesh of [this.sparks, this.chunks]) if (mesh.count) { mesh.instanceMatrix.needsUpdate = true; mesh.instanceColor.needsUpdate = true; }

    this.booms = this.booms.filter((o) => (o.t += dt) < 0.42);
    this.blasts.forEach((mesh, i) => {
      const o = this.booms[i];
      mesh.visible = !!o;
      if (!o) return;
      const f = o.t / 0.42;
      mesh.position.set(o.x * M, 0.5 + o.z * M, o.y * M);
      mesh.scale.setScalar(o.r * (0.35 + 0.65 * Math.sqrt(f)));
      mesh.material.opacity = (Math.hypot(o.x * M - eye.x, o.y * M - eye.z) < o.r * 1.1 ? 0.3 : 0.85) * (1 - f) ** 1.4;
      mesh.material.color.set(f < 0.2 ? '#fff3c4' : f < 0.5 ? '#ffab3d' : '#ff6a2a');
    });
    const o = this.booms[0];
    this.blastLight.intensity = o ? 60 * (1 - o.t / 0.42) : 0;
    if (o) this.blastLight.position.set(o.x * M, 1.1 + o.z * M, o.y * M);
  }

  // ---------- Roboter ----------

  poseRobot(parts, r, dt) {
    const { form } = r, a = r.action, dashing = a?.type === 'charge' && a.phase === 'dash';
    this.robotKick = Math.max(0, this.robotKick - dt * 7);
    this.robotSlash = Math.max(0, this.robotSlash - dt);
    this.blockT = Math.max(0, this.blockT - dt);
    if (r.moving || dashing) this.robotWalk += dt * (dashing ? 22 : form.speed / 17);
    const wind = a && a.phase !== 'recover' && a.phase !== 'dash' ? clamp(a.t / a.windup, 0, 1) : 0;
    const step = Math.sin(this.robotWalk) * (r.moving || dashing ? 0.6 : 0), t = this.time, b = parts.body;
    parts.legL.rotation.z = step;
    parts.legR.rotation.z = -step;
    b.position.y = r.moving ? Math.abs(Math.cos(this.robotWalk)) * 0.05 : Math.sin(t * 2.2) * 0.012;
    let lean = r.moving ? -0.06 : 0, tilt = 0, armL = r.moving ? -step * 0.7 : 0.08, armR = form.shots > 0 ? 1.42 : -armL, head = 0;
    if (a?.type === 'swing') { const up = a.phase === 'windup' ? 2.7 * wind : 2.7 - 2 * clamp(1 - this.robotSlash / 0.3, 0, 1) * 1.05; armL = up; if (!form.shots) armR = up; lean = 0.18 * wind - (a.phase === 'recover' ? 0.35 : 0); }
    if (a?.type === 'charge') { lean = dashing ? -0.55 : -0.42 * wind; armL = dashing ? 1.3 : -0.9 * wind; if (!form.shots) armR = armL; }
    if (r.stunT > 0) { lean = 0.16 + Math.sin(t * 5) * 0.06; tilt = Math.cos(t * 5) * 0.12; armL = armR = 0.25 + Math.sin(t * 6) * 0.2; head = Math.sin(t * 7) * 0.3; }
    if (r.dodge) tilt = 0.4 * Math.sign(Math.sin(angleDiff(r.angle, Math.atan2(r.dodge.y, r.dodge.x))) || 1);
    if (r.booting) { lean = -0.12; armL = 0.05; armR = 0.05; }
    const k = 1 - Math.exp(-16 * dt), to = (o, axis, v) => { o.rotation[axis] += (v - o.rotation[axis]) * k; };
    to(b, 'z', lean); to(b, 'x', tilt); to(parts.armL, 'z', armL); to(parts.armR, 'z', armR); to(parts.head, 'y', head); to(parts.head, 'z', r.booting ? -0.5 : 0);
    if (form.shots > 0) parts.armR.position.x = -this.robotKick * 0.1;
    const jitter = wind > 0.3 && a.type !== 'burst' ? Math.sin(t * 80) * 0.025 * wind : 0;
    b.position.x = jitter;

    const mood = r.booting ? 'off' : r.stunT > 0 ? 'dizzy' : a && a.type !== 'burst' ? 'angry' : 'normal';
    for (const [name, mesh] of Object.entries(parts.eyes)) mesh.visible = name === mood;
    if (parts.charge) {
      const load = a && (a.type === 'burst' || a.type === 'heavy') ? wind : 0;
      parts.charge.visible = load > 0;
      parts.charge.scale.setScalar(Math.max(0.01, load * (a?.type === 'heavy' ? 1.5 : 0.75)));
    }
    if (parts.flames) { parts.flames.scale.y = r.booting ? 0.01 : (r.dodge ? 2.2 : r.moving ? 1.1 : 0.6) + Math.sin(t * 50) * 0.18; }
    if (parts.shield) {
      parts.shield.visible = r.shield;
      to(parts.shield, 'y', robotShieldUp(r) ? 0 : 1.75);
      parts.shieldGlass.opacity = 0.26 + this.blockT * 4.5;
    }
    if (r.booting) return;
    if (r.burn) for (let i = 0; i < 2; i++) if (Math.random() < dt * 45) this.bit({ x: r.x * M + (Math.random() - 0.5) * 0.9, y: r.z * M + 0.5 + Math.random() * 1.3, z: r.y * M + (Math.random() - 0.5) * 0.9, vy: 1.6, gravity: -3, size: 0.13, life: 0.45, lit: true, color: ['#fff1b8', '#ffc24a', '#ff6a2a'][Math.floor(Math.random() * 3)] });
    this.ice.visible = r.frost > 0.05;
    if (this.ice.visible) {
      this.ice.position.set(parts.root.position.x, parts.root.position.y + 1.05, parts.root.position.z);
      this.ice.scale.set(0.85, 1.3, 0.85);
      this.ice.material.opacity = 0.34 * r.frost;
      if (Math.random() < dt * 20 * r.frost) this.bit({ x: r.x * M + Math.random() - 0.5, y: r.z * M + 0.3 + Math.random() * 1.6, z: r.y * M + Math.random() - 0.5, vy: -0.2, gravity: 0.4, size: 0.05, life: 0.8, lit: true, color: '#c9f7ff' });
    }
    if ((form.broken || r.hp < r.maxHp * 0.3) && Math.random() < dt * 9) this.burst(r.x, r.y, r.z + 50 + Math.random() * 45, 6, { colors: ['#fff6c9', '#ffd257'], speed: 3.4, up: 2, size: 0.025, life: 0.35, lit: true, long: 4 });
    if (form.broken && Math.random() < dt * 12) this.bit({ x: r.x * M, y: r.z * M + 1.9, z: r.y * M, vy: 0.9, vx: Math.random() * 0.5 - 0.25, vz: Math.random() * 0.5 - 0.25, gravity: -0.6, size: 0.13, life: 1, color: '#4a505c' });
    if (dashing) this.bit({ x: r.x * M, y: r.z * M + 0.1, z: r.y * M, vy: 0.8, vx: Math.random() - 0.5, vz: Math.random() - 0.5, gravity: 0, size: 0.24, life: 0.5, color: '#c7cdd8' });
  }

  drawWarnings(round, x, y, z) {
    const r = round.robot, a = r.action, active = a && !r.dead;
    for (const m of [this.lane, this.laneFill, this.fan, this.fanFill]) m.visible = false;
    this.laser.visible = false;
    if (!active) return;
    const t = clamp(a.t / a.windup, 0, 1), blink = 0.7 + 0.3 * Math.sin(this.time * 30);
    const place = (m, sx, sz) => { m.visible = true; m.position.set(x * M, z * M, y * M); m.rotation.y = -r.angle; m.scale.set(sx, 1, sz); };
    // Die Bahn legt sich über Rampen und Container.
    const drape = (m) => {
      const q = m.children[0].geometry.attributes.position, c = Math.cos(r.angle), s = Math.sin(r.angle);
      for (let i = 0; i < q.count; i++) { const t = (q.getX(i) * m.scale.x) / M; q.setZ(i, (round.groundAt(x + c * t, y + s * t) - z) * M); }
      q.needsUpdate = true;
      m.children[0].geometry.boundingSphere = null;
    };
    if (a.type === 'charge') {
      const len = a.phase === 'dash' ? Math.max(1, a.left) : ROBOT.charge.distance;
      place(this.lane, len * M, 84 * M);
      drape(this.lane);
      if (a.phase === 'windup') { place(this.laneFill, len * M * t, 84 * M); drape(this.laneFill); }
      this.lane.children[0].material.opacity = 0.42 * blink;
    } else if (a.type === 'swing' && a.phase === 'windup') {
      const R = (ROBOT.swing.reach + 14) * M;
      place(this.fan, R, R);
      place(this.fanFill, R * t, R * t);
    } else if (a.type === 'heavy') {
      const locked = a.phase === 'locked', w = locked ? 0.055 : 0.015 + 0.02 * t, side = r.angle + HALF;
      const p = round.player, slope = (p.floor + 45 - r.z - ROBOT.muzzle) / Math.max(120, Math.hypot(p.x - r.x, p.y - r.y));
      const len = round.rayLength(r.x, r.y, r.z + ROBOT.muzzle, r.angle, slope, 1300) * M;
      this.laser.visible = true;
      // Startet an der Kanone (rechter Arm) und läuft auf die Schusslinie zu.
      const sx = (x + Math.cos(side) * 34 + Math.cos(r.angle) * 50) * M, sz = (y + Math.sin(side) * 34 + Math.sin(r.angle) * 50) * M;
      const ex = x * M + Math.cos(r.angle) * len, ez = y * M + Math.sin(r.angle) * len;
      this.laser.position.set(sx, z * M + 1.42, sz);
      const dx = ex - sx, dz = ez - sz, dy = slope * len - 0.18, L = Math.hypot(dx, dy, dz);
      this.laser.quaternion.setFromUnitVectors(this.X ?? new THREE.Vector3(1, 0, 0), new THREE.Vector3(dx / L, dy / L, dz / L));
      this.laser.scale.set(L, w, w);
      this.laser.material.opacity = locked ? blink : 0.55;
    }
  }

  // ---------- Bild im Kampf ----------

  render(round, alpha, dt, look) {
    this.time += dt;
    const p = round.player, r = round.robot;
    const px = lerp(p.px, p.x, alpha), py = lerp(p.py, p.y, alpha), pz = lerp(p.pz, p.z, alpha);
    const rx = lerp(r.px, r.x, alpha), ry = lerp(r.py, r.y, alpha), rz = lerp(r.pz, r.z, alpha);
    const parts = this.robotFor(r.form);
    for (const o of this.robots.values()) o.root.visible = o === parts && !r.dead;
    parts.root.position.set(rx * M, rz * M, ry * M);
    parts.root.rotation.y = -r.angle;
    this.ice.visible = false;
    if (!r.dead) this.poseRobot(parts, r, dt * r.slow);

    round.covers.forEach((c) => {
      const m = this.covers[c.id];
      if (!m) return;
      m.visible = c.alive;
      if (c.solid) return;
      const f = 0.45 + 0.55 * (c.hp / c.maxHp);
      m.material.color.setScalar(c.hurtT > 0 ? 1.5 : f);
    });
    this.drawWarnings(round, rx, ry, rz);
    this.drawThrowAim(p, px, py, pz);
    this.drawBeams(round, p, px, py, pz, look);
    this.drawSmoke(round);
    this.drawShots(round, alpha);
    this.updateBits(dt);
    this.zoom(p, dt);
    this.placeCamera(round, p, px, py, pz, dt, look);
    this.gl.setClearColor('#cfe0ef', 1);
    this.gl.clear();
    this.gl.render(this.scene, this.camera);
    if (!p.dead && round.phase !== 'over' && !this.revealing) {
      this.poseHands(p, dt, look);
      this.gl.clearDepth();
      this.gl.render(this.hands, this.handCamera);
    }
  }

  // 1 = normal, kleiner = näher dran
  get zoomLevel() { return Math.tan((this.camera.fov * Math.PI) / 360) / Math.tan((PLAYER.view * Math.PI) / 360); }
  // Ab diesem Winkel (Rad) ist KOBOLT seitlich nicht mehr zu sehen.
  get sideView() { return Math.atan(0.714 * this.zoomLevel); }

  zoom(p, dt) {
    const def = p.weapons[p.slot].def, want = p.dead ? PLAYER.view : p.scoped ? def.scope : def.zoom && p.draw > 0 ? def.zoom : PLAYER.view;
    if (Math.abs(this.camera.fov - want) < 0.05) return;
    this.camera.fov += (want - this.camera.fov) * (1 - Math.exp(-12 * dt));
    this.camera.updateProjectionMatrix();
  }

  // Strahl von der Waffe (rechts unten im Bild) zu dem Punkt, auf den gezielt wird.
  rod(mesh, px, py, pz, angle, slope, length, width) {
    const side = angle + HALF, sx = px + Math.cos(side) * 11 + Math.cos(angle) * 48, sy = py + Math.sin(side) * 11 + Math.sin(angle) * 48, sz = pz + PLAYER.eye - 12;
    const dx = px + Math.cos(angle) * length - sx, dy = py + Math.sin(angle) * length - sy, dz = pz + PLAYER.eye + slope * length - sz, L = Math.hypot(dx, dy, dz) || 1;
    mesh.visible = length > 60;
    mesh.position.set(sx * M, sz * M, sy * M);
    mesh.quaternion.setFromUnitVectors(this.X ??= new THREE.Vector3(1, 0, 0), new THREE.Vector3(dx / L, dz / L, dy / L));
    mesh.scale.set(L * M, width, width);
    return { x: sx + dx, y: sy + dy, z: sz + dz };
  }

  drawBeams(round, p, px, py, pz, look) {
    const def = p.weapons[p.slot].def;
    for (const m of [this.sight, this.beam, this.beamGlow]) m.visible = false;
    if (p.dead || round.phase !== 'fight') return;
    if (def.laser && p.draw > 0 && !p.scoped) {
      const slope = Math.tan(look.pitch), r = round.robot, d = Math.hypot(r.x - p.x, r.y - p.y);
      const wall = round.rayLength(p.x, p.y, p.z + PLAYER.eye, look.yaw, slope, def.range);
      this.rod(this.sight, px, py, pz, look.yaw, slope, look.onTarget ? Math.min(d, wall) : wall, 0.004 + 0.006 * p.draw);
      this.sight.material.color.set(p.draw >= 1 ? '#ffffff' : COLOR.cyan);
    }
    if (p.beam) {
      const { angle, slope, length } = p.beam, jitter = 1 + Math.sin(this.time * 60) * 0.2;
      const end = this.rod(this.beam, px, py, pz, angle, slope, length, 0.035 * jitter);
      this.rod(this.beamGlow, px, py, pz, angle, slope, length, 0.1 * jitter);
      if (Math.random() < 0.6) this.burst(end.x, end.y, end.z, 1, { colors: ['#c9f7ff', '#ffffff'], speed: 2, size: 0.05, life: 0.4, lit: true });
    }
  }

  drawSmoke(round) {
    const m = (this.m ??= new THREE.Matrix4()), eye = this.camera.position;
    let n = 0;
    for (const c of round.clouds.slice(0, 2)) {
      const grow = Math.min(1, c.t / 0.5) ** 0.5 * Math.min(1, (c.life - c.t) / 0.9);
      for (let i = 0; i < PUFFS; i++) {
        const a = i * 2.4 + c.t * 0.12, d = Math.sqrt((i + 0.4) / PUFFS) * c.r * 0.72 * grow;
        const x = (c.x + Math.cos(a) * d) * M, z = (c.y + Math.sin(a) * d) * M, y = c.z * M + 0.8 + (i % 3) * 0.55 + Math.sin(c.t + i) * 0.1;
        // Direkt vor der Linse schrumpfen die Ballen, sonst sieht man selbst nichts mehr.
        const near = clamp((Math.hypot(x - eye.x, y - eye.y, z - eye.z) - 0.9) / 1.6, 0, 1), size = (1.25 + (i % 4) * 0.16) * grow * near;
        if (size > 0.02) this.puffs.setMatrixAt(n++, m.makeScale(size, size * 0.85, size).setPosition(x, y, z));
      }
    }
    this.puffs.count = n;
    if (n) this.puffs.instanceMatrix.needsUpdate = true;
  }

  placeCamera(round, p, px, py, pz, dt, look) {
    const cam = this.camera, speed = Math.hypot(p.vx, p.vy) / PLAYER.speed;
    this.shake = Math.max(0, this.shake - dt * 2.6);
    this.hurt = Math.max(0, this.hurt - dt * 2.2);
    if (p.moving && p.grounded) this.walk += dt * 11 * speed;
    const sh = this.shake * 0.035, t = this.time;
    if (p.dead) {
      // Kamera löst sich, die eigene Figur zerfällt in Lichtpunkte.
      this.deadT += dt;
      const f = 1 - Math.exp(-4 * this.deadT), back = 3.4 * f, A = this.avatar.root;
      cam.position.set(clamp(px * M - Math.cos(look.yaw) * back, 0.4, ARENA.w * M - 0.4), 1.64 + 1.5 * f + pz * M, clamp(py * M - Math.sin(look.yaw) * back, 0.4, ARENA.h * M - 0.4));
      cam.rotation.set(-0.6 * f, -look.yaw - HALF, 0);
      A.visible = this.deadT < 0.9;
      A.position.set(px * M, this.deadT * 0.5 + pz * M, py * M);
      A.rotation.y = -look.yaw;
      A.scale.setScalar(Math.max(0.01, Math.min(1, (0.9 - this.deadT) / 0.45)));
      return;
    }
    this.avatar.root.visible = false;
    // Neue Fassung: Kamera zeigt erst KOBOLT aus der Nähe und fliegt dann in die eigenen Augen.
    const left = round.phase === 'countdown' ? -round.phaseT : 0;
    this.revealing = left > 0;
    if (this.revealing) {
      const r = round.robot, e = left > 0.4 ? 0 : (1 - left / 0.4) ** 2, a = r.angle + 0.42 - left * 0.14, d = 3.5 + left * 0.25;
      cam.position.set(lerp(r.x * M + Math.cos(a) * d, px * M, e), lerp(1.15, PLAYER.eye * M, e) + Math.sin(e * Math.PI) * 1.6, lerp(r.y * M + Math.sin(a) * d, py * M, e));
      cam.lookAt(r.x * M, lerp(1.2, PLAYER.eye * M, e), r.y * M);
      return;
    }
    const bob = p.grounded ? Math.sin(this.walk * 2) * 0.028 * speed : 0;
    cam.position.set(px * M, (PLAYER.eye + pz) * M + bob, py * M);
    cam.rotation.set(look.pitch + Math.sin(t * 71) * sh + this.kick * 0.008, -look.yaw - HALF + Math.sin(t * 57) * sh, Math.sin(t * 43) * sh);
  }

  poseHands(p, dt, look) {
    const id = p.weapons[p.slot].id, { g, pose, model } = this.weapons[id];
    for (const [name, w] of Object.entries(this.weapons)) w.g.visible = name === id && !p.scoped && !(w.pose === pose && p.weapons[p.slot].def.kind === 'throw' && p.weapons[p.slot].cooldown > 0);
    this.kick = Math.max(0, this.kick - dt * 8);
    this.slash = Math.max(0, this.slash - dt);
    this.drawT = Math.min(1, this.drawT + dt * 5);
    this.flash = Math.max(0, (this.flash ?? 0) - dt);
    // Waffe schwingt der Blickbewegung leicht nach.
    this.lastYaw ??= look.yaw; this.lastPitch ??= look.pitch;
    const k = 1 - Math.exp(-10 * dt), lag = this.aimLag;
    lag.yaw += (clamp(angleDiff(this.lastYaw, look.yaw) * 2.2, -0.12, 0.12) - lag.yaw) * k;
    lag.pitch += (clamp((look.pitch - this.lastPitch) * 2.2, -0.1, 0.1) - lag.pitch) * k;
    this.lastYaw = look.yaw; this.lastPitch = look.pitch;
    const speed = Math.hypot(p.vx, p.vy) / PLAYER.speed, w = p.weapons[p.slot];
    const reload = w.reloadT > 0 ? Math.sin(Math.PI * clamp(1 - w.reloadT / w.def.reload, 0, 1)) : 0;
    const x = Math.cos(this.walk) * 0.012 * speed + lag.yaw * 0.25, y = -Math.abs(Math.sin(this.walk)) * 0.014 * speed - lag.pitch * 0.2 - (1 - this.drawT) * 0.35 - reload * 0.14 - clamp(p.vz / 9000, -0.03, 0.03);
    this.held.position.set(x, y, 0);
    this.held.rotation.set(0, 0, 0);
    g.position.set(pose.at[0], pose.at[1], pose.at[2] + this.kick * 0.055);
    g.rotation.set(pose.turn[0] + this.kick * 0.09 - reload * 0.5, pose.turn[1] + lag.yaw, pose.turn[2] + reload * 0.55);
    this.slashMesh.visible = false;
    if (id === 'scythe' && this.slash > 0) {
      // Weiter Schwung von rechts nach links
      const f = 1 - this.slash / 0.34, e = 1 - (1 - f) ** 3;
      g.position.set(lerp(0.5, -0.45, e), -0.2 + Math.sin(f * Math.PI) * 0.08, -0.62);
      g.rotation.set(-1.15, lerp(-0.9, 1.5, e), -0.2);
      this.slashMesh.visible = f > 0.08;
      this.slashMesh.rotation.z = lerp(-1.3, 1.6, e);
      this.slashMesh.material.opacity = 0.55 * (1 - f);
    }
    if (id === 'knife' && this.slash > 0) {
      // Kurzer Stich nach vorn
      const f = Math.sin((1 - this.slash / SLASH.knife) * Math.PI);
      g.position.set(pose.at[0] - 0.16 * f, pose.at[1] + 0.07 * f, pose.at[2] - 0.26 * f);
      g.rotation.set(pose.turn[0] - 0.75 * f, pose.turn[1], pose.turn[2] + 0.3 * f);
    }
    this.guardT = Math.max(0, (this.guardT ?? 0) - dt);
    if (id === 'katana') {
      if (this.slash > 0) {
        // Schräg von rechts oben nach links unten
        const f = 1 - this.slash / SLASH.katana, e = 1 - (1 - f) ** 3;
        g.position.set(lerp(0.42, -0.3, e), lerp(-0.05, -0.36, e), -0.72);
        g.rotation.set(-0.75, 0.3, lerp(-0.5, 1.9, e));
        this.slashMesh.visible = f > 0.08;
        this.slashMesh.rotation.z = lerp(-1, 1.4, e);
        this.slashMesh.material.opacity = 0.5 * (1 - f);
      }
      this.guard = (this.guard ?? 0) + ((p.guard ? 1 : 0) - (this.guard ?? 0)) * (1 - Math.exp(-18 * dt));
      if (this.guard > 0.02 && this.slash === 0) {
        const e = this.guard;
        g.position.lerp(this.v3 ??= new THREE.Vector3(0.36, -0.17, -0.8), e).x += Math.sin(this.guardT * 90) * 0.02;
        g.rotation.set(lerp(pose.turn[0], -0.15, e), lerp(pose.turn[1], 0.1, e), lerp(pose.turn[2], 1.15, e));
      }
    }
    if (id === 'chainsaw' && p.holdT > 0) { g.position.x += -0.06 + (Math.random() - 0.5) * 0.014; g.position.y += 0.05 + (Math.random() - 0.5) * 0.014; g.position.z -= 0.08; }
    if (id === 'bow') {
      const { string, arrow } = model.userData, back = 0.2 + p.draw * 0.3, ready = p.weapons[p.slot].cooldown === 0;
      string.geometry.attributes.position.setZ(1, back);
      string.geometry.attributes.position.needsUpdate = true;
      arrow.visible = ready;
      arrow.position.z = back - 0.33;
      g.position.x -= p.draw * 0.05;
      g.rotation.z += p.draw * 0.2;
    }
    if (id === 'sniper' && p.draw > 0) { g.position.y -= p.draw * 0.07; g.position.z -= p.draw * 0.05; }
    if (p.heal) { g.position.x = 0.04; g.position.y += 0.1 + Math.sin(this.time * 14) * 0.012; }
    if (p.throwAim) { g.position.y += 0.1; g.position.z += 0.12; g.rotation.x -= 0.4; }
    this.muzzle.visible = this.flash > 0 && !!pose.tip && !p.scoped;
    if (this.muzzle.visible) {
      this.muzzle.position.set(pose.at[0] - 0.02, pose.at[1] + 0.03, pose.at[2] + pose.tip);
      this.muzzle.rotation.set(Math.random() * 6, Math.random() * 6, 0);
      this.muzzle.scale.setScalar((0.8 + Math.random() * 0.7) * ((KICK[id] ?? 1) > 1.5 ? 1.8 : 1));
    }
  }

  drawThrowAim(p, px, py, pz) {
    const aim = p.throwAim;
    this.target.visible = !!aim;
    for (const d of this.arcDots) d.visible = !!aim;
    if (!aim) return;
    const def = p.weapons[p.slot].def, ready = p.weapons[p.slot].cooldown === 0;
    this.target.position.set(aim.x * M, aim.z * M, aim.y * M);
    this.target.scale.setScalar(def.blast * M);
    for (const m of this.target.children) m.material.color.set(ready ? COLOR.orange : '#7d8592');
    this.arcDots.forEach((d, i) => {
      const f = (i + 2.5) / 13.5, a = Math.atan2(aim.y - py, aim.x - px) + HALF, side = 26 * (1 - f);
      d.position.set((lerp(px, aim.x, f) + Math.cos(a) * side) * M, lerp((PLAYER.eye + pz - 26) * M, aim.z * M, f) + Math.sin(f * Math.PI) * 0.55, (lerp(py, aim.y, f) + Math.sin(a) * side) * M);
      d.scale.setScalar(0.5 + f);
    });
  }

  drawShots(round, alpha) {
    let a = 0, b = 0;
    const dir = (this.d ??= new THREE.Vector3()), X = (this.X ??= new THREE.Vector3(1, 0, 0));
    let c = 0, d = 0;
    for (const s of round.bullets) {
      const special = s.source === 'bow' ? this.arrows[c] : s.source === 'flare' ? this.flares[d] : null;
      const mine = s.owner === 'player', m = special ?? (mine ? this.myShots[a] : this.hisShots[b]);
      if (!m || s.travelled < (!mine ? 45 : s.source === 'shotgun' ? 55 : s.source === 'katana' ? 0 : 85)) continue;
      if (special) { if (s.source === 'bow') c++; else d++; } else if (mine) a++; else b++;
      // Schüsse starten optisch an der Mündung und laufen auf die echte Flugbahn zu.
      const off = Math.max(0, 1 - s.travelled / 420) * (mine ? 13 : 34), side = s.angle + HALF;
      const x = lerp(s.px, s.x, alpha) + Math.cos(side) * off, y = lerp(s.py, s.y, alpha) + Math.sin(side) * off;
      const z = lerp(s.pz, s.z, alpha) - (mine ? off * 0.9 : -off * 0.3);
      m.visible = true;
      m.position.set(x * M, z * M, y * M);
      if (s.source === 'flare') { if (Math.random() < 0.7) this.bit({ x: x * M, y: z * M, z: y * M, vy: 0.4, gravity: -0.5, size: 0.09, life: 0.5, color: '#b9a79c' }); } else if (mine) {
        const f = TRACER[s.source] ?? 1;
        dir.set(s.vx, s.vz, s.vy).normalize();
        m.quaternion.setFromUnitVectors(s.source === 'bow' ? (this.minusZ ??= new THREE.Vector3(0, 0, -1)) : X, dir);
        if (s.source !== 'bow') m.scale.set(s.source === 'sniper' ? 5 : f, f, f);
      } else m.scale.setScalar(s.r * M * 0.75 * (1 + 0.12 * Math.sin(this.time * 40)));
    }
    for (; c < this.arrows.length; c++) this.arrows[c].visible = false;
    for (; d < this.flares.length; d++) this.flares[d].visible = false;
    for (; a < this.myShots.length; a++) this.myShots[a].visible = false;
    for (; b < this.hisShots.length; b++) this.hisShots[b].visible = false;
    this.bombMeshes.forEach((m, i) => {
      const o = round.bombs[i];
      m.visible = !!o;
      if (!o) return;
      const def = WEAPONS[o.weapon], f = clamp(o.t / def.flight, 0, 1);
      m.position.set(lerp(o.x0, o.x1, f) * M, lerp(1.15 + o.z0 * M, 0.2 + o.z1 * M, f) + Math.sin(f * Math.PI) * 0.55, lerp(o.y0, o.y1, f) * M);
      m.rotation.set(o.t * 9, 0, o.t * 7);
      m.scale.setScalar(o.landed ? 2.2 + 0.5 * Math.sin(this.time * 55) : 2);
    });
  }

  // ---------- Menü und Ergebnis: KOBOLT in der Arena ----------

  // Shop: die gewählte Waffe dreht sich rechts im Bild.
  renderWeapon(id, dt) {
    this.time += dt;
    if (!this.show) {
      this.show = new THREE.Scene();
      this.lights(this.show, false);
      this.show.background = new THREE.Color('#141b27');
      this.showCam = new THREE.PerspectiveCamera(30, 1, 0.1, 30);
      this.shown = new THREE.Group();
      const disc = new THREE.Mesh(new THREE.CylinderGeometry(0.72, 0.78, 0.08, 48), new THREE.MeshStandardMaterial({ color: '#2a3446', roughness: 0.6 }));
      const ring = new THREE.Mesh(new THREE.TorusGeometry(0.735, 0.016, 8, 64), new THREE.MeshBasicMaterial({ color: COLOR.orange, toneMapped: false }));
      ring.rotation.x = HALF;
      ring.position.y = -0.81;
      disc.position.y = -0.85;
      this.show.add(this.shown, disc, ring);
    }
    if (this.shownId !== id) {
      this.shownId = id;
      const g = weaponModels[id](), holder = new THREE.Group();
      if (BLADES.includes(id) && !['medkit', 'bow'].includes(id)) g.rotation.z = -0.5;
      holder.add(g);
      const box = new THREE.Box3().setFromObject(holder), size = box.getSize(new THREE.Vector3()), k = Math.min(1.5 / Math.max(size.x, size.z), 1.4 / size.y);
      holder.children[0].position.sub(box.getCenter(new THREE.Vector3()));
      holder.scale.setScalar(k);
      this.shown.clear();
      this.shown.add(holder);
    }
    this.shown.rotation.y = this.time * 0.7 + 0.9;
    this.shown.position.y = Math.sin(this.time * 1.6) * 0.04;
    // Bildausschnitt so schieben, dass die Waffe in der rechten Spalte oben steht.
    const cam = this.showCam;
    cam.aspect = this.w / this.h;
    const small = this.h < 480;
    cam.position.set(0, 0.5, small ? 8.5 : 6.4);
    cam.lookAt(0, -0.1, 0);
    cam.setViewOffset(this.w, this.h, -this.w * 0.315, this.h * (small ? 0.27 : 0.18), this.w, this.h);
    this.gl.clear();
    this.gl.render(this.show, cam);
  }

  renderStage(kind, form, dt) {
    this.time += dt;
    if (this.camera.fov !== PLAYER.view) { this.camera.fov = PLAYER.view; this.camera.updateProjectionMatrix(); }
    this.puffs.count = 0;
    const t = this.time, parts = this.robotFor(form), A = this.avatar;
    const spot = { x: 1130, y: 590 }, cx = spot.x * M, cz = spot.y * M;
    for (const o of this.robots.values()) o.root.visible = o === parts;
    for (const m of this.covers) m.visible = true;
    for (const m of [this.lane, this.laneFill, this.fan, this.fanFill, this.laser, this.target, this.sight, this.beam, this.beamGlow, this.ice, ...this.arrows, ...this.flares, ...this.arcDots, ...this.myShots, ...this.hisShots, ...this.bombMeshes]) m.visible = false;
    MAP.covers.forEach((c, i) => { if (!c.solid) this.covers[i].material.color.setScalar(1); });

    const pose = { form, action: null, stunT: 0, dodge: null, moving: false, booting: false, shield: !!form.shield, hp: 1, maxHp: 1, x: spot.x, y: spot.y, z: 0, angle: 0, burn: null, frost: 0, slow: 1 };
    if (kind === 'win') pose.stunT = 1; // du hast gewonnen: KOBOLT ist benommen
    parts.root.position.set(cx, 0, cz);
    // Kamera schwebt leicht hin und her. KOBOLT steht rechts im Bild, im Ergebnis links.
    const right = kind === 'menu' ? 1 : -1, sway = Math.sin(t * 0.35) * 0.18;
    const camA = 2.3 + sway * 0.4, dist = 4.1;
    this.camera.position.set(cx + Math.cos(camA) * dist, 1.35, cz + Math.sin(camA) * dist);
    const look = new THREE.Vector3(cx, 1.2, cz), side = new THREE.Vector3(Math.sin(camA), 0, -Math.cos(camA));
    // In Blickrichtung (zum Roboter) zeigt `side` nach rechts.
    look.addScaledVector(side, -right * (kind === 'menu' ? 0.95 : 1.5) * Math.min(1.25, this.w / this.h / 1.4));
    this.camera.lookAt(look);
    parts.root.rotation.y = -camA + right * 0.28;
    this.poseRobot(parts, pose, dt);
    if (kind === 'lose') { parts.armL.rotation.z = 2.7 + Math.sin(t * 7) * 0.18; }
    A.root.visible = false;
    this.updateBits(dt);
    this.gl.setClearColor('#cfe0ef', 1);
    this.gl.clear();
    this.gl.render(this.scene, this.camera);
  }
}
