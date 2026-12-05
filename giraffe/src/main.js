/*
 * Boot: renderer, camera, UI and the frame loop.
 */
(function (G) {
  'use strict';
  const params = new URLSearchParams(location.search);
  const quality = params.get('q') || 'medium';
  const resolution = { low: 0.022, medium: 0.017, high: 0.013 }[quality] || 0.017;

  const container = document.getElementById('app');
  const renderer = new THREE.WebGLRenderer({ antialias: true, powerPreference: 'high-performance' });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  renderer.setSize(window.innerWidth, window.innerHeight);
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 0.9;
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFShadowMap;
  container.appendChild(renderer.domElement);

  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(38, window.innerWidth / window.innerHeight, 0.1, 5000);
  camera.position.set(4.5, 3.2, 9.5);
  const controls = new THREE.OrbitControls(camera, renderer.domElement);
  controls.enableDamping = true;
  controls.dampingFactor = 0.08;
  controls.target.set(0, 2.6, 0);
  controls.maxPolarAngle = Math.PI * 0.495;
  controls.minDistance = 2.5;
  controls.maxDistance = 60;

  const world = G.World.createWorld(renderer, scene);

  const status = document.getElementById('status');
  const state = { paused: false, follow: true, timeScale: 1, giraffe: null, loco: null };

  function build() {
    const giraffe = G.createGiraffe({ resolution });
    scene.add(giraffe.root);
    scene.add(giraffe.mesh);
    const loco = new G.Locomotion(giraffe);
    loco.onFootfall = (p, fore) => world.dust.emit(p, Math.min(1.5, loco.speed / 1.25) * (fore ? 1 : 0.8));
    state.giraffe = giraffe;
    state.loco = loco;
    loco.update(0.0001);
    const s = giraffe.stats;
    document.getElementById('stats').textContent =
      `${(s.tris / 1000).toFixed(0)}k tris · sculpt ${s.meshMs.toFixed(0)} ms · skin ${s.bindMs.toFixed(0)} ms`;
    document.getElementById('loading').classList.add('done');
    if (params.get('pose') === 'rest') state.paused = true;
    setupUI();
    applyCamPreset(params.get('cam') || 'three-quarter', true);
  }

  /* ---------- camera ---------- */
  const lastCenter = new THREE.Vector3();
  function bodyCenter(out) {
    const g = state.giraffe;
    return g.bones.chest.getWorldPosition(out).add(new THREE.Vector3(0, 0.3, 0));
  }
  function applyCamPreset(name, instant) {
    const loco = state.loco;
    const c = bodyCenter(new THREE.Vector3());
    const fwd = new THREE.Vector3(Math.cos(loco.heading), 0, -Math.sin(loco.heading));
    const right = new THREE.Vector3(Math.sin(loco.heading), 0, Math.cos(loco.heading));
    const presets = {
      'side': [right.clone().multiplyScalar(10.5).add(fwd.clone().multiplyScalar(0.4)), 0.2, 0],
      'three-quarter': [right.clone().multiplyScalar(7.5).add(fwd.clone().multiplyScalar(6)), 1.0, 0],
      'front': [fwd.clone().multiplyScalar(10), 0.5, 0],
      'rear': [fwd.clone().multiplyScalar(-9).add(right.clone().multiplyScalar(2.5)), 0.6, 0],
      'low': [right.clone().multiplyScalar(5.5).add(fwd.clone().multiplyScalar(3.2)), -1.9, 0],
      'legs': [right.clone().multiplyScalar(4.8).add(fwd.clone().multiplyScalar(0.8)), -1.6, -1.4],
      'head': [right.clone().multiplyScalar(2.1).add(fwd.clone().multiplyScalar(1.5)), 0.2, 0]
    };
    const p = presets[name] || presets['three-quarter'];
    const target = c.clone().add(new THREE.Vector3(0, p[2], 0));
    if (name === 'head') {
      const hd = state.giraffe.anatomy.head.dir;
      state.giraffe.bones.head.localToWorld(target.set(hd[0] * 0.3, hd[1] * 0.3, 0));
    }
    controls.target.copy(target);
    camera.position.copy(target).add(p[0]).add(new THREE.Vector3(0, p[1], 0));
    lastCenter.copy(c);
    controls.update();
  }

  /* ---------- UI ---------- */
  function setupUI() {
    const speed = document.getElementById('speed');
    const speedVal = document.getElementById('speedVal');
    speed.addEventListener('input', () => {
      state.loco.targetSpeed = parseFloat(speed.value);
      speedVal.textContent = parseFloat(speed.value).toFixed(2) + ' m/s';
    });
    const ts = document.getElementById('timescale');
    const tsVal = document.getElementById('tsVal');
    ts.addEventListener('input', () => {
      state.timeScale = parseFloat(ts.value);
      tsVal.textContent = state.timeScale.toFixed(2) + '×';
    });
    const pauseBtn = document.getElementById('pause');
    pauseBtn.addEventListener('click', () => {
      state.paused = !state.paused;
      pauseBtn.textContent = state.paused ? 'Play' : 'Pause';
    });
    const followBtn = document.getElementById('follow');
    followBtn.addEventListener('click', () => {
      state.follow = !state.follow;
      followBtn.classList.toggle('on', state.follow);
    });
    document.querySelectorAll('[data-cam]').forEach(b =>
      b.addEventListener('click', () => applyCamPreset(b.dataset.cam)));
    window.addEventListener('keydown', e => {
      if (e.code === 'Space') { pauseBtn.click(); e.preventDefault(); }
      if (e.key === 'f') followBtn.click();
      const n = parseInt(e.key, 10);
      const names = ['three-quarter', 'side', 'front', 'rear', 'low', 'legs', 'head'];
      if (n >= 1 && n <= names.length) applyCamPreset(names[n - 1]);
    });
  }

  window.addEventListener('resize', () => {
    camera.aspect = window.innerWidth / window.innerHeight;
    camera.updateProjectionMatrix();
    renderer.setSize(window.innerWidth, window.innerHeight);
  });

  /* ---------- loop ---------- */
  const timer = new THREE.Timer();
  let simTime = 0;
  const tmpC = new THREE.Vector3();
  function step(dt) {
    if (state.loco && !state.paused) {
      const sdt = dt * state.timeScale;
      // fixed sub-steps keep the foot planner stable at low frame rates
      const n = Math.max(1, Math.ceil(sdt / (1 / 60)));
      for (let i = 0; i < n; i++) state.loco.update(sdt / n);
      simTime += sdt;
    }
    if (state.giraffe) {
      bodyCenter(tmpC);
      if (state.follow) {
        const delta = tmpC.clone().sub(lastCenter);
        delta.y *= 0.3;
        camera.position.add(delta);
        controls.target.add(delta);
      }
      lastCenter.copy(tmpC);
      world.update(state.loco.pos, simTime);
      if (!state.paused) world.dust.update(dt * state.timeScale, camera);
    }
  }
  function frame(ts) {
    timer.update(ts);
    const dt = Math.min(timer.getDelta(), 0.1);
    step(dt);
    controls.update();
    renderer.render(scene, camera);
    requestAnimationFrame(frame);
  }

  // let the loading screen paint before the (synchronous) sculpting pass
  requestAnimationFrame(() => setTimeout(() => {
    try { build(); } catch (e) {
      status.textContent = 'Error: ' + e.message;
      console.error(e);
      return;
    }
    requestAnimationFrame(frame);
  }, 30));

  // hooks for automated checks
  window.__giraffe = {
    state, camera, controls, renderer, scene,
    advance(seconds, fps, noRender) {
      fps = fps || 60;
      const n = Math.round(seconds * fps);
      for (let i = 0; i < n; i++) step(1 / fps);
      if (noRender) return;
      controls.update();
      renderer.render(scene, camera);
    },
    cam: applyCamPreset
  };
})(window.GIRAFFE = window.GIRAFFE || {});
