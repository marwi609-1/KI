// Das Spiel als App: Offline-Speicher, Updates nur auf Knopfdruck, Hilfe beim Installieren.
const $ = (id) => document.getElementById(id);
const framed = window.top !== window; // z. B. in einer Vorschau: dort lässt sich nichts installieren
const asApp = navigator.standalone === true || matchMedia('(display-mode: standalone), (display-mode: fullscreen)').matches;

export function setupApp() {
  offline();
  if (framed || asApp) return;
  // iPad und iPhone kennen keinen Installier-Dialog, dort hilft eine kurze Anleitung.
  if (navigator.standalone === false) {
    $('install').hidden = false;
    $('install').addEventListener('click', () => { $('installHelp').hidden = false; });
    $('installClose').addEventListener('click', () => { $('installHelp').hidden = true; });
    return;
  }
  // Android und Rechner: Der Browser meldet, wenn er installieren kann.
  let dialog = null;
  addEventListener('beforeinstallprompt', (e) => { e.preventDefault(); dialog = e; $('install').hidden = false; });
  addEventListener('appinstalled', () => { $('install').hidden = true; });
  $('install').addEventListener('click', async () => {
    $('install').hidden = true; // jeder Dialog gilt nur einmal, danach meldet sich der Browser neu
    await dialog?.prompt();
    dialog = null;
  });
}

async function offline() {
  // Beim Entwickeln auf dem eigenen Rechner stört der Speicher, außer man will ihn prüfen (?offline).
  const local = /^(localhost|127\.)/.test(location.hostname) && !location.search.includes('offline');
  if (framed || local || !('serviceWorker' in navigator)) return;
  const workers = navigator.serviceWorker;
  let reg, wanted = false;
  try { reg = await workers.register('sw.js', { updateViaCache: 'none' }); } catch { return; } // geht auch ohne
  const watch = () => {
    // Ein Update ist es nur, wenn schon eine Fassung läuft. Beim ersten Besuch gibt es nichts zu wechseln.
    const worker = reg.installing, isUpdate = !!workers.controller;
    worker?.addEventListener('statechange', () => {
      if (worker.state === 'installed' && isUpdate) $('update').hidden = false;
      if (worker.state === 'activated') $('update').hidden = true;
    });
  };
  if (reg.waiting && workers.controller) $('update').hidden = false;
  watch();
  reg.addEventListener('updatefound', watch);
  workers.ready.then(() => { $('offline').hidden = false; });
  $('update').addEventListener('click', () => { wanted = true; reg.waiting?.postMessage('update'); });
  workers.addEventListener('controllerchange', () => wanted && location.reload());
  document.addEventListener('visibilitychange', () => { if (!document.hidden) reg.update().catch(() => {}); });
  // Bittet den Browser, Spielstand und Dateien bei Platzmangel nicht wegzuräumen.
  navigator.storage?.persist?.().catch(() => {});
}
