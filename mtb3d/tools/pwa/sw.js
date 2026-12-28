// Offline-Speicher der PWA. `tools/pwa/pack.mjs` setzt die Dateiliste ein und legt die Datei neben
// die Startseite.
//
// Jede Datei liegt unter ihrer Prüfsumme im Speicher. Ein Update lädt deshalb nur, was sich
// geändert hat, und alte und neue Dateien geraten nie durcheinander: Die alte Fassung läuft
// weiter, bis die neue vollständig und geprüft da ist.

const FILES = {}; // Pfad → [Prüfsumme, Größe, Typ]
const CACHE = "mtb3d-files";
const scope = new URL(self.registration.scope);
const keyOf = (hash) => new URL(`__mtb3d/${hash}`, scope).href;

const hashOf = async (data) =>
  [...new Uint8Array(await crypto.subtle.digest("SHA-256", data))].map((b) => b.toString(16).padStart(2, "0")).join("");

async function tell(message) {
  for (const client of await self.clients.matchAll({ includeUncontrolled: true })) client.postMessage(message);
}

async function load(path, hash) {
  // Erst nachfragen, ob die Kopie des Browsers noch stimmt, sonst am Speicher vorbei neu laden.
  for (const cache of ["no-cache", "reload"]) {
    const response = await fetch(new URL(path, scope), { cache });
    if (!response.ok) throw new Error(`${path}: ${response.status}`);
    const data = await response.arrayBuffer();
    if ((await hashOf(data)) === hash) return data;
  }
  throw new Error(`${path}: Inhalt passt nicht zu dieser Version`);
}

async function store() {
  const cache = await caches.open(CACHE);
  const total = Object.values(FILES).reduce((sum, [, size]) => sum + size, 0);
  let done = 0;
  const queue = Object.entries(FILES);
  const work = async () => {
    for (let next = queue.shift(); next; next = queue.shift()) {
      const [path, [hash, size, type]] = next;
      if (!(await cache.match(keyOf(hash)))) {
        const data = await load(path, hash);
        await cache.put(keyOf(hash), new Response(data, { headers: { "content-type": type, "content-length": size } }));
      }
      done += size;
      await tell({ stored: done / total });
    }
  };
  await Promise.all([work(), work(), work()]);
}

async function tidy() {
  const cache = await caches.open(CACHE);
  const wanted = new Set(Object.values(FILES).map(([hash]) => keyOf(hash)));
  for (const request of await cache.keys()) if (!wanted.has(request.url)) await cache.delete(request);
  await self.clients.claim();
}

self.addEventListener("install", (e) => e.waitUntil(store()));
self.addEventListener("activate", (e) => e.waitUntil(tidy()));
self.addEventListener("message", (e) => e.data === "update" && self.skipWaiting());

self.addEventListener("fetch", (e) => {
  const url = new URL(e.request.url);
  if (e.request.method !== "GET" || url.origin !== scope.origin || !url.pathname.startsWith(scope.pathname)) return;
  const path = decodeURIComponent(url.pathname.slice(scope.pathname.length)) || "index.html";
  // Alles andere in diesem Ordner geht am Speicher vorbei ins Netz.
  if (!Object.hasOwn(FILES, path)) return;
  e.respondWith((async () => {
    const cache = await caches.open(CACHE);
    return (await cache.match(keyOf(FILES[path][0]))) ?? fetch(e.request);
  })());
});
