// Visual-Engine: Neon-Tunnel + Partikel + Kern, gesteuert von den Audio-Frames.
// Kennt weder Audio noch Netzwerk – nur `update(frame, dt)` mit den Analysedaten.
//
// Frame-Felder: bands[24], bass, mid, high, rms, beat (Zähler), step, bpm,
//               intensity, cutoff (0..1), note (MIDI), hum (bool)

import * as THREE from 'three';
import { EffectComposer } from 'three/addons/postprocessing/EffectComposer.js';
import { RenderPass } from 'three/addons/postprocessing/RenderPass.js';
import { UnrealBloomPass } from 'three/addons/postprocessing/UnrealBloomPass.js';
import { OutputPass } from 'three/addons/postprocessing/OutputPass.js';

const RINGS = 36, RING_GAP = 2.2, TUNNEL_LEN = RINGS * RING_GAP;
const PARTICLES = 1800;

const SRGB = THREE.SRGBColorSpace;   // setHSL sonst im linearen Raum → ausgewaschen
const clamp01 = (v) => Math.min(1, Math.max(0, v));
const lerp = (a, b, t) => a + (b - a) * t;

/** Weicher runder Punkt als Textur (sonst sind Points eckig). */
function dotTexture() {
  const c = document.createElement('canvas');
  c.width = c.height = 64;
  const g = c.getContext('2d');
  const grad = g.createRadialGradient(32, 32, 0, 32, 32, 32);
  grad.addColorStop(0, 'rgba(255,255,255,1)');
  grad.addColorStop(0.4, 'rgba(255,255,255,0.5)');
  grad.addColorStop(1, 'rgba(255,255,255,0)');
  g.fillStyle = grad;
  g.fillRect(0, 0, 64, 64);
  return new THREE.CanvasTexture(c);
}

export class Visuals {
  constructor(canvas) {
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    this.renderer.setPixelRatio(Math.min(devicePixelRatio, 1.5));
    this.scene = new THREE.Scene();
    this.scene.fog = new THREE.FogExp2(0x05000d, 0.028);
    this.camera = new THREE.PerspectiveCamera(70, 1, 0.1, 200);

    this.smooth = { bass: 0, mid: 0, high: 0, rms: 0, intensity: 0.5, cutoff: 0.5 };
    this.bands = new Array(24).fill(0);
    this.pulse = 0;            // springt bei jedem Beat auf 1 und klingt ab
    this.lastBeat = null;
    this.hue = 0.8;            // Grundfarbe, wandert mit der Melodie
    this.t = 0;

    this.#buildTunnel();
    this.#buildParticles();
    this.#buildCore();

    // Bloom: macht aus den Linien Neon-Glühen
    this.composer = new EffectComposer(this.renderer);
    this.composer.addPass(new RenderPass(this.scene, this.camera));
    this.bloom = new UnrealBloomPass(new THREE.Vector2(1, 1), 0.6, 0.3, 0.6);
    this.composer.addPass(this.bloom);
    this.composer.addPass(new OutputPass());

    addEventListener('resize', () => this.resize());
    this.resize();
  }

  #buildTunnel() {
    // Sechseck-Ringe: Torus mit 6 Segmenten = eckiger Neonrahmen
    const geo = new THREE.TorusGeometry(4, 0.06, 6, 6);
    this.rings = [];
    for (let i = 0; i < RINGS; i++) {
      const mat = new THREE.MeshBasicMaterial({ color: 0xffffff });
      const m = new THREE.Mesh(geo, mat);
      m.position.z = -i * RING_GAP;
      m.userData.band = i % 24;
      this.scene.add(m);
      this.rings.push(m);
    }
  }

  #buildParticles() {
    const pos = new Float32Array(PARTICLES * 3);
    this.pAngle = new Float32Array(PARTICLES);
    this.pRadius = new Float32Array(PARTICLES);
    for (let i = 0; i < PARTICLES; i++) {
      this.pAngle[i] = Math.random() * Math.PI * 2;
      this.pRadius[i] = 1.5 + Math.random() * 7;
      pos[i * 3 + 2] = -Math.random() * TUNNEL_LEN;
    }
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(pos, 3));
    this.pMat = new THREE.PointsMaterial({ size: 0.12, color: 0xffffff, map: dotTexture(), transparent: true,
      opacity: 0.6, blending: THREE.AdditiveBlending, depthWrite: false });
    this.points = new THREE.Points(geo, this.pMat);
    this.scene.add(this.points);
  }

  #buildCore() {
    // Leuchtender Kern am Tunnelende – pumpt mit dem Bass
    this.core = new THREE.Mesh(
      new THREE.IcosahedronGeometry(1.4, 1),
      new THREE.MeshBasicMaterial({ color: 0xffffff, wireframe: true }),
    );
    this.core.position.z = -TUNNEL_LEN + 4;
    this.scene.add(this.core);
  }

  resize() {
    const w = innerWidth, h = innerHeight;
    this.renderer.setSize(w, h, false);
    this.composer.setSize(w, h);
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
  }

  /** @param {object|null} f  letzter Frame vom Server (null = noch keiner) */
  update(f, dt) {
    this.t += dt;
    const s = this.smooth;
    if (f) {
      // Attack schnell, Release langsam → knackig, aber ohne Flackern
      const follow = (cur, tgt) => lerp(cur, tgt, tgt > cur ? 0.6 : 0.12);
      s.bass = follow(s.bass, clamp01((f.bass - 0.25) * 1.8));
      s.mid = follow(s.mid, clamp01((f.mid - 0.2) * 1.8));
      s.high = follow(s.high, clamp01((f.high - 0.1) * 2.0));
      s.rms = follow(s.rms, clamp01(f.rms * 3));
      s.intensity = lerp(s.intensity, f.intensity, 0.1);
      s.cutoff = lerp(s.cutoff, f.cutoff, 0.1);
      f.bands.forEach((b, i) => (this.bands[i] = follow(this.bands[i], clamp01((b - 0.25) * 1.6))));

      if (this.lastBeat !== null && f.beat !== this.lastBeat) this.pulse = 1;   // Kick!
      this.lastBeat = f.beat;

      if (f.note > 0) {                       // Melodie bestimmt die Farbe (Quintenkreis-artig)
        const target = ((f.note * 7) % 12) / 12;
        const d = ((target - this.hue + 1.5) % 1) - 0.5;
        this.hue = (this.hue + d * 0.05 + 1) % 1;
      }
    }
    this.pulse *= Math.exp(-dt * 7);

    const bpmSpeed = f ? f.bpm / 120 : 1;
    const speed = (4 + 22 * s.intensity + 14 * s.bass) * bpmSpeed;
    const sat = 0.55 + 0.4 * s.cutoff;        // Filter offen = kräftigere Farben

    // Tunnel
    for (const r of this.rings) {
      r.position.z += speed * dt;
      if (r.position.z > 2) r.position.z -= TUNNEL_LEN;
      const b = this.bands[r.userData.band];
      const sc = 1 + 0.35 * this.pulse + 0.5 * b;
      r.scale.setScalar(sc);
      r.rotation.z += dt * (0.15 + s.mid * 1.2) * (r.userData.band % 2 ? 1 : -1);
      const depth = -r.position.z / TUNNEL_LEN;
      r.material.color.setHSL((this.hue + depth * 0.25 + b * 0.1) % 1, sat, 0.3 + 0.25 * b + 0.15 * this.pulse, SRGB);
    }

    // Partikel
    const pos = this.points.geometry.attributes.position;
    for (let i = 0; i < PARTICLES; i++) {
      let z = pos.array[i * 3 + 2] + speed * 1.3 * dt;
      if (z > -3) z -= TUNNEL_LEN - 3;       // früh recyceln: nahe Punkte würden riesig
      const a = this.pAngle[i] + this.t * 0.1 * (1 + s.mid);
      const r = this.pRadius[i] * (1 + 0.25 * s.bass + 0.15 * this.pulse);
      pos.array[i * 3] = Math.cos(a) * r;
      pos.array[i * 3 + 1] = Math.sin(a) * r;
      pos.array[i * 3 + 2] = z;
    }
    pos.needsUpdate = true;
    this.pMat.size = 0.18 + 0.25 * s.high + 0.15 * this.pulse;   // Textur hat weichen Rand → größer
    this.pMat.color.setHSL((this.hue + 0.5) % 1, 0.8, 0.6, SRGB);

    // Kern
    this.core.rotation.x += dt * (0.4 + s.mid);
    this.core.rotation.y += dt * (0.6 + s.high);
    this.core.scale.setScalar(1 + 1.4 * s.bass + 0.8 * this.pulse);
    this.core.material.color.setHSL((this.hue + 0.15) % 1, 0.9, 0.55, SRGB);

    // Kamera: Roll mit den Mitten, Wackeln auf dem Beat
    this.camera.rotation.z = Math.sin(this.t * 0.4) * 0.15 * (0.3 + s.mid);
    this.camera.position.x = (Math.random() - 0.5) * 0.12 * this.pulse;
    this.camera.position.y = (Math.random() - 0.5) * 0.12 * this.pulse;
    this.camera.fov = 70 + 14 * this.pulse + 10 * s.intensity;
    this.camera.updateProjectionMatrix();

    this.bloom.strength = 0.25 + 0.45 * s.intensity + 0.4 * this.pulse;
    this.bloom.radius = 0.25 + 0.25 * s.bass;
    this.scene.fog.color.setHSL(this.hue, 0.7, 0.03 + 0.05 * s.rms + 0.04 * this.pulse, SRGB);
    this.scene.background = this.scene.fog.color;

    this.composer.render();
  }
}
