// Blubberriff offline. VERSION ist ein Hash der Dateien: neuer Build = neuer Cache.
const VERSION='blubberriff-4f6c12677c';
const FILES=["./", "baloo2-600.woff2", "baloo2-800.woff2", "icon-180.png", "icon-192.png", "icon-512.png", "manifest.json"];
self.addEventListener('install',e=>e.waitUntil(caches.open(VERSION).then(c=>c.addAll(FILES.map(f=>new Request(f,{cache:'reload'})))).then(()=>self.skipWaiting())));
self.addEventListener('activate',e=>e.waitUntil(caches.keys().then(k=>Promise.all(k.filter(n=>n.startsWith('blubberriff-')&&n!==VERSION).map(n=>caches.delete(n)))).then(()=>self.clients.claim())));
// Zuerst aus dem Cache: startet sofort, auch ohne Netz. Updates erscheinen beim übernächsten Start.
self.addEventListener('fetch',e=>{if(e.request.method!=='GET'||!e.request.url.startsWith(self.registration.scope))return;
  e.respondWith(caches.open(VERSION).then(c=>c.match(e.request.mode==='navigate'?'./':e.request,{ignoreSearch:true})).then(r=>r||fetch(e.request)))});
