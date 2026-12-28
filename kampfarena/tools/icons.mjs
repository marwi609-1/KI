// Rendert die App-Symbole aus dem 3D-Modell von KOBOLT. Nur nötig, wenn er sich ändert.
import { writeFile } from 'node:fs/promises';
import { GPU, chromium, root, serve } from '../e2e/helpers.mjs';

const server = await serve(), browser = await chromium.launch(GPU);
const page = await browser.newPage();
await page.goto(`${server.url}index.html`);
await page.waitForFunction(() => window.kampfarena);
for (const size of [180, 192, 512]) {
  const data = await page.evaluate(async (px) => {
    const { THREE, buildRobot } = await import('/src/models.js');
    const { FORMS } = await import('/src/balance.js');
    const gl = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true });
    gl.setSize(px, px);
    const scene = new THREE.Scene(), r = buildRobot(FORMS[0]);
    scene.background = new THREE.Color('#ff7a1c');
    scene.add(r.root, new THREE.HemisphereLight('#ffffff', '#c98a5c', 2.4));
    const sun = new THREE.DirectionalLight('#ffffff', 3);
    sun.position.set(4, 5, 3);
    scene.add(sun);
    for (const [mood, mesh] of Object.entries(r.eyes)) mesh.visible = mood === 'normal';
    r.armR.rotation.z = 1.45;
    const cam = new THREE.PerspectiveCamera(30, 1, 0.1, 20);
    cam.position.set(3.2, 1.95, 1.5);
    cam.lookAt(0, 1.62, 0.05);
    gl.render(scene, cam);
    return gl.domElement.toDataURL('image/png').split(',')[1];
  }, size);
  await writeFile(`${root}icons/icon-${size}.png`, Buffer.from(data, 'base64'));
}
await browser.close();
server.close();
