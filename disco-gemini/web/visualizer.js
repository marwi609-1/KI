import * as THREE from 'https://unpkg.com/three@0.160.0/build/three.module.js';

const scene = new THREE.Scene();
scene.fog = new THREE.FogExp2(0x05050a, 0.045);

const camera = new THREE.PerspectiveCamera(60, window.innerWidth / window.innerHeight, 0.1, 100);
camera.position.set(0, 3.2, 9.5);

const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(window.innerWidth, window.innerHeight);
renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
document.body.appendChild(renderer.domElement);

// Lighting
scene.add(new THREE.AmbientLight(0x222233, 0.8));

const spotA = new THREE.PointLight(0xff00aa, 18, 25);
spotA.position.set(-4, 5, 3);
scene.add(spotA);

const spotB = new THREE.PointLight(0x00e5ff, 18, 25);
spotB.position.set(4, 5, 3);
scene.add(spotB);

const spotC = new THREE.PointLight(0xffe600, 10, 20);
spotC.position.set(0, -1, 4);
scene.add(spotC);

// Disco Ball
const ballGeo = new THREE.IcosahedronGeometry(1.45, 2);
const ballMat = new THREE.MeshStandardMaterial({
  color: 0xffffff,
  metalness: 0.95,
  roughness: 0.1,
  flatShading: true,
});
const discoBall = new THREE.Mesh(ballGeo, ballMat);
discoBall.position.y = 2.6;
scene.add(discoBall);

// Reactive Floor Ring Grid
const ringGroup = new THREE.Group();
const bars = [];
const BAR_COUNT = 24;
for (let i = 0; i < BAR_COUNT; i++) {
  const angle = (i / BAR_COUNT) * Math.PI * 2;
  const geo = new THREE.BoxGeometry(0.35, 1, 0.35);
  const mat = new THREE.MeshStandardMaterial({
    color: new THREE.Color().setHSL(i / BAR_COUNT, 0.9, 0.55),
    emissive: new THREE.Color().setHSL(i / BAR_COUNT, 0.9, 0.25),
    metalness: 0.3,
    roughness: 0.4,
  });
  const bar = new THREE.Mesh(geo, mat);
  bar.position.set(Math.cos(angle) * 4.2, -1.2, Math.sin(angle) * 4.2);
  ringGroup.add(bar);
  bars.push(bar);
}
scene.add(ringGroup);

// Sparkle Particles
const starCount = 300;
const starPos = new Float32Array(starCount * 3);
for (let i = 0; i < starCount * 3; i += 3) {
  starPos[i] = (Math.random() - 0.5) * 26;
  starPos[i + 1] = Math.random() * 14 - 2;
  starPos[i + 2] = (Math.random() - 0.5) * 20;
}
const starGeo = new THREE.BufferGeometry();
starGeo.setAttribute('position', new THREE.BufferAttribute(starPos, 3));
const starMat = new THREE.PointsMaterial({ color: 0xffffff, size: 0.08, transparent: true, opacity: 0.7 });
const stars = new THREE.Points(starGeo, starMat);
scene.add(stars);

// Telemetry state
let audio = { energy: 0, low: 0, mid: 0, high: 0, beat: false };
let state = { tempo: 122, filter_cutoff: 1400, melody_mode: 'arp', root_note: 57, visual_intensity: 1.0 };
let beatPulse = 0;

const dotEl = document.getElementById('status-dot');
const statusEl = document.getElementById('status-text');
const statsEl = document.getElementById('stats');

function connectWS() {
  const ws = new WebSocket('ws://localhost:8765');
  ws.onopen = () => {
    dotEl.classList.add('ok');
    statusEl.textContent = 'Connected to Disco Engine';
  };
  ws.onmessage = (event) => {
    const msg = JSON.parse(event.data);
    if (msg.type === 'telemetry') {
      audio = msg.audio;
      state = msg.state;
      if (audio.beat) beatPulse = 1.0;
      statsEl.textContent =
        `BPM: ${Math.round(state.tempo)} | Mode: ${state.melody_mode} | Root: MIDI ${state.root_note} | Filter: ${Math.round(state.filter_cutoff)} Hz`;
    }
  };
  ws.onclose = () => {
    dotEl.classList.remove('ok');
    statusEl.textContent = 'Disconnected — retrying...';
    setTimeout(connectWS, 1500);
  };
}
connectWS();

window.addEventListener('resize', () => {
  camera.aspect = window.innerWidth / window.innerHeight;
  camera.updateProjectionMatrix();
  renderer.setSize(window.innerWidth, window.innerHeight);
});

const clock = new THREE.Clock();
function animate() {
  requestAnimationFrame(animate);
  const t = clock.getElapsedTime();
  const intensity = state.visual_intensity || 1.0;

  beatPulse *= 0.88;

  // Disco ball spin & beat scale
  discoBall.rotation.y += (0.008 + audio.energy * 0.03) * intensity;
  discoBall.rotation.x = Math.sin(t * 0.4) * 0.15;
  const ballScale = 1.0 + beatPulse * 0.14 * intensity;
  discoBall.scale.setScalar(ballScale);

  // Spotlights dance with mid/high energy
  spotA.position.x = Math.sin(t * 1.3) * 5;
  spotA.position.z = Math.cos(t * 1.1) * 4;
  spotA.intensity = (14 + audio.mid * 35 + beatPulse * 18) * intensity;

  spotB.position.x = Math.cos(t * 1.1) * 5;
  spotB.position.z = Math.sin(t * 1.4) * 4;
  spotB.intensity = (14 + audio.high * 40 + beatPulse * 18) * intensity;

  spotC.intensity = (6 + audio.low * 25) * intensity;

  // Reactive ring bars
  ringGroup.rotation.y -= 0.004 * intensity;
  bars.forEach((bar, i) => {
    const wave = Math.sin(t * 4 + i * 0.5) * 0.5 + 0.5;
    // Weich auf max. 2,3 Einheiten begrenzt: Oberkante bleibt unter der Discokugel (Unterkante y = 1,15)
    const raw = (audio.low * 1.0 + audio.mid * 1.2 * wave + beatPulse * 0.6) * intensity;
    const h = 0.3 + 2.0 * Math.tanh(raw / 2.0);
    bar.scale.y = h;
    bar.position.y = -1.8 + h * 0.5;
  });

  // Stars sparkle with highs
  stars.rotation.y += 0.0015;
  starMat.size = 0.06 + audio.high * 0.14 * intensity;

  // Subtle camera bounce on kick
  camera.position.z = 9.5 - beatPulse * 0.35 * intensity;
  camera.lookAt(0, 1.2, 0);

  renderer.render(scene, camera);
}
animate();
