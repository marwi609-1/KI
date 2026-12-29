// Blechhausen offline. VERSION ist ein Hash der Dateien, eingetragen von version.py: neuer Stand = neuer Cache.
const VERSION = 'blechhausen-8e66ad7661';
const FILES = ["./", "style.css", "manifest.webmanifest", "src/util.js", "src/audio.js", "src/cars.js", "src/city.js", "src/world.js", "src/game.js", "src/app.js", "vendor/three.min.js", "fonts/barlow-600.woff2", "fonts/barlow-800.woff2", "icons/icon-180.png", "icons/icon-192.png", "icons/icon-512.png", "icons/icon-maskable-512.png"];

// Erst wenn alle Dateien da sind, gilt die neue Fassung als installiert
self.addEventListener('install', e => e.waitUntil(
  caches.open(VERSION).then(c => c.addAll(FILES.map(f => new Request(f, { cache: 'reload' })))).then(() => self.skipWaiting())));

self.addEventListener('activate', e => e.waitUntil(
  caches.keys().then(k => Promise.all(k.filter(n => n.startsWith('blechhausen-') && n !== VERSION).map(n => caches.delete(n)))).then(() => self.clients.claim())));

// Zuerst aus dem Cache: startet sofort, auch ohne Netz. Eine neue Fassung erscheint beim nächsten Start.
self.addEventListener('fetch', e => {
  if (e.request.method !== 'GET' || !e.request.url.startsWith(self.registration.scope)) return;
  e.respondWith(caches.open(VERSION).then(c => c.match(e.request.mode === 'navigate' ? './' : e.request, { ignoreSearch: true })).then(r => r || fetch(e.request)));
});
