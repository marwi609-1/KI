// Offline-Speicher der App. tools/release.mjs setzt die Dateiliste ein und legt die Datei nach dist/.
//
// Jede Datei liegt unter ihrer Prüfsumme im Speicher: Ein Update lädt nur Geändertes, und die alte
// Fassung läuft weiter, bis die neue vollständig und geprüft da ist.
const FILES = {}; // Pfad -> [Prüfsumme, Größe, Typ]
const CACHE = 'kampfarena-files';
const scope = new URL(self.registration.scope);
const keyOf = (hash) => new URL(`__files/${hash}`, scope).href;
const hashOf = async (data) => [...new Uint8Array(await crypto.subtle.digest('SHA-256', data))].map((b) => b.toString(16).padStart(2, '0')).join('');

async function load(path, hash) {
  // Erst nachfragen, ob die Kopie des Browsers noch stimmt, sonst an ihr vorbei neu laden.
  for (const cache of ['no-cache', 'reload']) {
    const res = await fetch(new URL(path, scope), { cache });
    if (!res.ok) throw new Error(`${path}: ${res.status}`);
    const data = await res.arrayBuffer();
    if ((await hashOf(data)) === hash) return data;
  }
  throw new Error(`${path}: Inhalt passt nicht zu dieser Version`);
}

async function store() {
  const cache = await caches.open(CACHE), queue = Object.entries(FILES);
  const work = async () => {
    for (let next = queue.shift(); next; next = queue.shift()) {
      const [path, [hash, size, type]] = next;
      if (await cache.match(keyOf(hash))) continue;
      await cache.put(keyOf(hash), new Response(await load(path, hash), { headers: { 'content-type': type, 'content-length': size } }));
    }
  };
  await Promise.all([work(), work(), work(), work()]);
}

async function tidy() {
  const cache = await caches.open(CACHE), wanted = new Set(Object.values(FILES).map(([hash]) => keyOf(hash)));
  for (const req of await cache.keys()) if (!wanted.has(req.url)) await cache.delete(req);
  await self.clients.claim();
}

self.addEventListener('install', (e) => e.waitUntil(store()));
self.addEventListener('activate', (e) => e.waitUntil(tidy()));
self.addEventListener('message', (e) => e.data === 'update' && self.skipWaiting());
self.addEventListener('fetch', (e) => {
  const url = new URL(e.request.url);
  if (e.request.method !== 'GET' || url.origin !== scope.origin || !url.pathname.startsWith(scope.pathname)) return;
  const path = decodeURIComponent(url.pathname.slice(scope.pathname.length)) || 'index.html';
  if (!Object.hasOwn(FILES, path)) return;
  e.respondWith(caches.open(CACHE).then((c) => c.match(keyOf(FILES[path][0]))).then((r) => r ?? fetch(e.request)));
});
