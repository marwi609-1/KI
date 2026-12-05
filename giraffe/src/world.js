/*
 * Savanna environment: sky dome (also used as image-based lighting),
 * sun with a shadow frustum that follows the animal, procedural ground,
 * wrapping grass field and distant acacias.
 */
(function (G) {
  'use strict';

  const SUN_DIR = new THREE.Vector3(-0.62, 0.55, 0.56).normalize();

  function skyMaterial() {
    return new THREE.ShaderMaterial({
      side: THREE.BackSide,
      depthWrite: false,
      fog: false,
      uniforms: { uSun: { value: SUN_DIR.clone() } },
      vertexShader: /* glsl */`
        varying vec3 vDir;
        void main() {
          vDir = normalize(position);
          vec4 p = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
          gl_Position = p.xyww;
        }`,
      fragmentShader: /* glsl */`
        uniform vec3 uSun;
        varying vec3 vDir;
        void main() {
          vec3 d = normalize(vDir);
          float h = d.y;
          vec3 zenith = vec3(0.12, 0.29, 0.62);
          vec3 horizon = vec3(0.62, 0.70, 0.78);
          vec3 haze = vec3(0.84, 0.76, 0.62);
          vec3 col = mix(horizon, zenith, pow(clamp(h, 0.0, 1.0), 0.55));
          col = mix(haze, col, smoothstep(-0.02, 0.18, h));
          float sd = max(dot(d, uSun), 0.0);
          col += vec3(1.0, 0.85, 0.6) * (pow(sd, 8.0) * 0.25 + pow(sd, 64.0) * 0.5);
          col += vec3(1.0, 0.95, 0.85) * smoothstep(0.9993, 0.9997, sd) * 20.0;
          // below the horizon: sunlit dry ground seen through haze (for IBL bounce)
          vec3 ground = vec3(0.42, 0.33, 0.20);
          col = mix(col, mix(haze, ground, smoothstep(0.0, -0.25, h)), step(h, 0.0));
          gl_FragColor = vec4(col, 1.0);
        }`
    });
  }

  const GROUND_GLSL = /* glsl */`
    ${G.Material.NOISE_GLSL}
    float g_fbm2(vec2 p) { return g_fbm(vec3(p, 0.37)); }
    vec3 savannaGround(vec3 wp, float pix) {
      vec2 p = wp.xz;
      float big = g_fbm2(p * 0.025);
      float mid = g_fbm2(p * 0.18 + 3.0);
      float fine = g_noise(vec3(p * 2.5, 1.7));
      float blades = g_noise(vec3(p * 22.0, 4.2));
      float detailFade = 1.0 - smoothstep(0.02, 0.12, pix);
      vec3 dryGrass = vec3(0.37, 0.28, 0.15);
      vec3 greenish = vec3(0.26, 0.25, 0.12);
      vec3 dirt = vec3(0.40, 0.25, 0.15);
      vec3 col = mix(dryGrass, greenish, smoothstep(0.45, 0.7, big) * 0.6);
      float bare = smoothstep(0.52, 0.68, mid * 0.7 + big * 0.5);
      col = mix(col, dirt, bare * 0.75);
      col *= 0.85 + 0.3 * mix(0.5, fine, detailFade);
      col *= mix(1.0, 0.8 + 0.4 * blades, detailFade * (1.0 - bare * 0.6));
      return col;
    }
  `;

  function groundMaterial() {
    const mat = new THREE.MeshStandardMaterial({ color: 0xffffff, roughness: 0.95, metalness: 0 });
    mat.onBeforeCompile = (shader) => {
      shader.vertexShader = shader.vertexShader
        .replace('#include <common>', '#include <common>\nvarying vec3 vGroundW;')
        .replace('#include <worldpos_vertex>', '#include <worldpos_vertex>\nvGroundW = (modelMatrix * vec4(transformed, 1.0)).xyz;');
      shader.fragmentShader = shader.fragmentShader
        .replace('#include <common>', `#include <common>\nvarying vec3 vGroundW;\n${GROUND_GLSL}`)
        .replace('#include <color_fragment>', `#include <color_fragment>
          float pix = length(fwidth(vGroundW.xz));
          diffuseColor.rgb = savannaGround(vGroundW, pix);`);
    };
    mat.customProgramCacheKey = () => 'savanna-ground-v1';
    return mat;
  }

  /* Grass tufts: instanced blades whose positions wrap around a moving centre. */
  function createGrass(count, radius) {
    const blade = new THREE.BufferGeometry();
    // a tuft = 5 bent blades in a single geometry
    const pos = [], col = [], idx = [];
    let base = 0;
    const rnd = mulberry(7);
    for (let b = 0; b < 5; b++) {
      const ang = rnd() * Math.PI * 2, lean = 0.2 + rnd() * 0.5, hgt = 0.12 + rnd() * 0.22;
      const w = 0.008 + rnd() * 0.006;
      const ox = (rnd() - 0.5) * 0.06, oz = (rnd() - 0.5) * 0.06;
      const dx = Math.cos(ang), dz = Math.sin(ang);
      const seg = 3;
      for (let i = 0; i <= seg; i++) {
        const t = i / seg;
        const bend = lean * t * t;
        const cx = ox + dx * bend * hgt, cz = oz + dz * bend * hgt, cy = t * hgt;
        const ww = w * (1 - t * 0.9);
        pos.push(cx - dz * ww, cy, cz + dx * ww, cx + dz * ww, cy, cz - dx * ww);
        col.push(t, b / 5, t, b / 5);
      }
      for (let i = 0; i < seg; i++) {
        const a = base + i * 2;
        idx.push(a, a + 1, a + 3, a, a + 3, a + 2);
      }
      base += (seg + 1) * 2;
    }
    blade.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
    blade.setAttribute('aT', new THREE.Float32BufferAttribute(col, 2));
    blade.setIndex(idx);
    blade.computeVertexNormals();

    const offsets = new Float32Array(count * 4);
    for (let i = 0; i < count; i++) {
      offsets[i * 4] = (rnd() * 2 - 1) * radius;
      offsets[i * 4 + 1] = (rnd() * 2 - 1) * radius;
      offsets[i * 4 + 2] = rnd() * Math.PI * 2;
      offsets[i * 4 + 3] = 0.5 + rnd() * rnd() * 1.4;
    }
    const geo = new THREE.InstancedBufferGeometry();
    geo.index = blade.index;
    geo.setAttribute('position', blade.getAttribute('position'));
    geo.setAttribute('normal', blade.getAttribute('normal'));
    geo.setAttribute('aT', blade.getAttribute('aT'));
    geo.setAttribute('aOffset', new THREE.InstancedBufferAttribute(offsets, 4));
    geo.instanceCount = count;

    const uniforms = { uCenter: { value: new THREE.Vector2() }, uRadius: { value: radius }, uTime: { value: 0 } };
    const mat = new THREE.MeshStandardMaterial({ color: 0xffffff, roughness: 0.9, side: THREE.DoubleSide });
    mat.onBeforeCompile = (shader) => {
      Object.assign(shader.uniforms, uniforms);
      shader.vertexShader = shader.vertexShader
        .replace('#include <common>', `#include <common>
          attribute vec4 aOffset; attribute vec2 aT;
          uniform vec2 uCenter; uniform float uRadius; uniform float uTime;
          varying vec2 vT; varying vec3 vGW;
          ${G.Material.NOISE_GLSL}`)
        .replace('#include <beginnormal_vertex>', `#include <beginnormal_vertex>
          float cs = cos(aOffset.z), sn = sin(aOffset.z);
          objectNormal = vec3(cs * objectNormal.x - sn * objectNormal.z, objectNormal.y, sn * objectNormal.x + cs * objectNormal.z);
          objectNormal = normalize(mix(objectNormal, vec3(0.0, 1.0, 0.0), 0.6));`)
        .replace('#include <begin_vertex>', `#include <begin_vertex>
          vec2 rel = aOffset.xy - uCenter;
          rel = mod(rel + uRadius, 2.0 * uRadius) - uRadius;
          vec2 wpos = uCenter + rel;
          float s = aOffset.w;
          float fade = 1.0 - smoothstep(uRadius * 0.6, uRadius * 0.98, length(rel));
          float clump = smoothstep(0.35, 0.65, g_noise(vec3(wpos * 0.9, 5.1)));
          // thin out on bare patches
          float bare = smoothstep(0.52, 0.68, g_fbm(vec3(wpos * 0.18 + 3.0, 0.37)) * 0.7 + g_fbm(vec3(wpos * 0.025, 0.37)) * 0.5);
          s *= fade * (1.0 - bare * 0.9) * mix(0.35, 1.0, clump);
          vec3 p = transformed * s;
          p = vec3(cs * p.x - sn * p.z, p.y, sn * p.x + cs * p.z);
          float wind = sin(uTime * 1.7 + wpos.x * 0.35 + wpos.y * 0.21) * 0.5 + 0.5;
          p.x += aT.x * aT.x * 0.06 * s * wind;
          transformed = vec3(wpos.x, 0.0, wpos.y) + p;
          vT = aT; vGW = transformed;`);
      shader.fragmentShader = shader.fragmentShader
        .replace('#include <common>', `#include <common>\nvarying vec2 vT; varying vec3 vGW;\n${G.Material.NOISE_GLSL}`)
        .replace('#include <color_fragment>', `#include <color_fragment>
          float n = g_noise(vec3(vGW.xz * 0.3, vT.y * 7.0));
          vec3 baseC = mix(vec3(0.16, 0.13, 0.06), vec3(0.22, 0.21, 0.09), n);
          vec3 tipC = mix(vec3(0.62, 0.48, 0.26), vec3(0.52, 0.44, 0.24), n);
          diffuseColor.rgb = mix(baseC, tipC, smoothstep(0.0, 0.9, vT.x));`)
        .replace('#include <aomap_fragment>', `#include <aomap_fragment>
          reflectedLight.indirectDiffuse *= mix(0.35, 1.0, vT.x);`);
    };
    mat.customProgramCacheKey = () => 'grass-v1';
    const mesh = new THREE.Mesh(geo, mat);
    mesh.frustumCulled = false;
    mesh.receiveShadow = true;
    mesh.castShadow = false;
    return { mesh, uniforms };
  }

  function mulberry(a) {
    return function () {
      a |= 0; a = a + 0x6D2B79F5 | 0;
      let t = Math.imul(a ^ a >>> 15, 1 | a);
      t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t;
      return ((t ^ t >>> 14) >>> 0) / 4294967296;
    };
  }

  /* Flat-topped acacia: trunk + layered canopy of flattened blobs. */
  function createAcacia(rnd) {
    const g = new THREE.Group();
    const barkMat = new THREE.MeshStandardMaterial({ color: 0x3b2e24, roughness: 0.95 });
    const leafMat = new THREE.MeshStandardMaterial({ color: 0x4a5a2a, roughness: 0.9, flatShading: true });
    const H = 4 + rnd() * 3;
    const trunk = new THREE.Mesh(new THREE.CylinderGeometry(0.12, 0.22, H * 0.6, 7), barkMat);
    trunk.position.y = H * 0.3;
    trunk.castShadow = true;
    g.add(trunk);
    const nb = 3 + Math.floor(rnd() * 3);
    for (let i = 0; i < nb; i++) {
      const a = i / nb * Math.PI * 2 + rnd();
      const len = H * (0.35 + rnd() * 0.2);
      const br = new THREE.Mesh(new THREE.CylinderGeometry(0.05, 0.1, len, 5), barkMat);
      br.position.set(Math.cos(a) * len * 0.3, H * 0.6 + len * 0.35, Math.sin(a) * len * 0.3);
      br.rotation.set(Math.sin(a) * 0.7, 0, -Math.cos(a) * 0.7);
      br.castShadow = true;
      g.add(br);
    }
    const R = H * (0.7 + rnd() * 0.4);
    const blobGeo = new THREE.IcosahedronGeometry(1, 1);
    for (let i = 0; i < 14; i++) {
      const a = rnd() * Math.PI * 2, r = Math.sqrt(rnd()) * R * 0.85;
      const blob = new THREE.Mesh(blobGeo, leafMat);
      const s = R * (0.25 + rnd() * 0.2);
      blob.scale.set(s, s * 0.28, s);
      blob.position.set(Math.cos(a) * r, H * 0.95 + rnd() * 0.5, Math.sin(a) * r);
      blob.castShadow = true;
      g.add(blob);
    }
    return g;
  }

  /* Dust puffs kicked up where hooves land. */
  function createDust(scene, renderer) {
    const N = 320;
    const pos = new Float32Array(N * 3), life = new Float32Array(N).fill(-1), seed = new Float32Array(N);
    const vel = new Float32Array(N * 3), span = new Float32Array(N);
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(pos, 3).setUsage(THREE.DynamicDrawUsage));
    geo.setAttribute('aLife', new THREE.BufferAttribute(life, 1).setUsage(THREE.DynamicDrawUsage));
    geo.setAttribute('aSeed', new THREE.BufferAttribute(seed, 1));
    const uniforms = { uScale: { value: 400 }, uColor: { value: new THREE.Color(0.70, 0.60, 0.47) } };
    const mat = new THREE.ShaderMaterial({
      transparent: true, depthWrite: false, uniforms,
      vertexShader: /* glsl */`
        attribute float aLife; attribute float aSeed; varying float vA; varying float vSeed; uniform float uScale;
        void main() {
          vec4 mv = modelViewMatrix * vec4(position, 1.0);
          gl_Position = projectionMatrix * mv;
          float l = aLife;
          vA = l < 0.0 ? 0.0 : smoothstep(0.0, 0.08, l) * (1.0 - l) * (1.0 - l) * 0.32;
          float size = mix(0.12, 0.75, sqrt(max(l, 0.0))) * (0.7 + 0.6 * aSeed);
          gl_PointSize = l < 0.0 ? 0.0 : size * uScale / -mv.z;
          vSeed = aSeed;
        }`,
      fragmentShader: /* glsl */`
        varying float vA; varying float vSeed; uniform vec3 uColor;
        void main() {
          vec2 d = gl_PointCoord - 0.5;
          float r = length(d);
          float a = smoothstep(0.5, 0.05, r) * vA;
          if (a < 0.003) discard;
          gl_FragColor = vec4(uColor * (0.9 + 0.2 * vSeed), a);
        }`
    });
    const points = new THREE.Points(geo, mat);
    points.frustumCulled = false;
    points.renderOrder = 2;
    scene.add(points);
    let cursor = 0;
    function emit(p, strength) {
      const n = Math.round(5 + 4 * strength);
      for (let i = 0; i < n; i++) {
        const k = cursor; cursor = (cursor + 1) % N;
        const a = Math.random() * Math.PI * 2, sp = (0.25 + Math.random() * 0.45) * strength;
        pos[k * 3] = p.x + Math.cos(a) * 0.08; pos[k * 3 + 1] = 0.03; pos[k * 3 + 2] = p.z + Math.sin(a) * 0.08;
        vel[k * 3] = Math.cos(a) * sp; vel[k * 3 + 1] = 0.12 + Math.random() * 0.2; vel[k * 3 + 2] = Math.sin(a) * sp;
        life[k] = 0; span[k] = 1.2 + Math.random() * 1.0; seed[k] = Math.random();
      }
      geo.attributes.aSeed.needsUpdate = true;
    }
    function update(dt, camera) {
      for (let k = 0; k < N; k++) {
        if (life[k] < 0) continue;
        life[k] += dt / span[k];
        if (life[k] >= 1) { life[k] = -1; continue; }
        const drag = Math.exp(-dt * 2.5);
        vel[k * 3] *= drag; vel[k * 3 + 2] *= drag; vel[k * 3 + 1] *= Math.exp(-dt * 1.5);
        pos[k * 3] += vel[k * 3] * dt + 0.05 * dt; pos[k * 3 + 1] += vel[k * 3 + 1] * dt; pos[k * 3 + 2] += vel[k * 3 + 2] * dt;
      }
      geo.attributes.position.needsUpdate = true;
      geo.attributes.aLife.needsUpdate = true;
      const h = renderer.domElement.height;
      uniforms.uScale.value = h / (2 * Math.tan(camera.fov * Math.PI / 360));
    }
    return { emit, update };
  }

  function createWorld(renderer, scene) {
    const sky = new THREE.Mesh(new THREE.SphereGeometry(1, 32, 16), skyMaterial());
    sky.scale.setScalar(4000);
    sky.frustumCulled = false;
    sky.renderOrder = -1;
    scene.add(sky);

    // image-based lighting from the same sky
    const pmrem = new THREE.PMREMGenerator(renderer);
    const envScene = new THREE.Scene();
    const envSky = new THREE.Mesh(new THREE.SphereGeometry(1, 32, 16), skyMaterial());
    envSky.scale.setScalar(100);
    envScene.add(envSky);
    scene.environment = pmrem.fromScene(envScene, 0.02).texture;
    scene.environmentIntensity = 0.6;

    scene.fog = new THREE.FogExp2(0xcdbfa3, 0.0024);

    const sun = new THREE.DirectionalLight(0xffe9cf, 3.3);
    sun.castShadow = true;
    sun.shadow.mapSize.set(4096, 4096);
    const sc = sun.shadow.camera;
    sc.left = -9; sc.right = 9; sc.top = 9; sc.bottom = -9; sc.near = 1; sc.far = 60;
    sun.shadow.bias = -0.0002;
    sun.shadow.normalBias = 0.02;
    sun.shadow.radius = 3;
    scene.add(sun);
    scene.add(sun.target);

    const ground = new THREE.Mesh(new THREE.PlaneGeometry(6000, 6000, 1, 1), groundMaterial());
    ground.rotation.x = -Math.PI / 2;
    ground.receiveShadow = true;
    scene.add(ground);

    const grass = createGrass(42000, 32);
    scene.add(grass.mesh);

    // distant acacias
    const rnd = mulberry(42);
    for (let i = 0; i < 26; i++) {
      const tree = createAcacia(rnd);
      const a = rnd() * Math.PI * 2, r = 45 + rnd() * 220;
      tree.position.set(Math.cos(a) * r, 0, Math.sin(a) * r);
      tree.rotation.y = rnd() * 6.28;
      scene.add(tree);
    }

    function update(center, time) {
      sun.position.copy(center).addScaledVector(SUN_DIR, 30);
      sun.target.position.copy(center);
      grass.uniforms.uCenter.value.set(center.x, center.z);
      grass.uniforms.uTime.value = time;
    }

    const dust = createDust(scene, renderer);

    return { sun, ground, sky, grass, dust, update };
  }

  G.World = { createWorld, SUN_DIR };
})(window.GIRAFFE = window.GIRAFFE || {});
