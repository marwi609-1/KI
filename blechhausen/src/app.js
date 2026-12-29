// Installieren als App und Offline-Betrieb. Fehlt eins davon, läuft das Spiel normal weiter.
'use strict';
{
  const asApp = navigator.standalone === true || matchMedia('(display-mode: standalone), (display-mode: fullscreen)').matches;
  const framed = (() => { try { return self !== top; } catch (e) { return true; } })();
  const buttons = [$('install'), $('install2')], show = v => buttons.forEach(b => { b.hidden = !v; });
  let dialog = null;
  if (!asApp && !framed && location.protocol !== 'file:') {
    if (navigator.standalone === false) show(true); // iPhone und iPad: kein Dialog, nur Anleitung
    addEventListener('beforeinstallprompt', e => { e.preventDefault(); dialog = e; show(true); });
    addEventListener('appinstalled', () => show(false));
  }
  for (const b of buttons) b.addEventListener('click', async () => {
    if (!dialog) { $('howto').hidden = false; $('howtoOk').focus(); return; }
    const d = dialog; dialog = null; show(false); d.prompt(); await d.userChoice.catch(() => {});
  });
  $('howtoOk').addEventListener('click', () => { $('howto').hidden = true; });

  if (!framed && 'serviceWorker' in navigator && location.protocol !== 'file:') {
    navigator.serviceWorker.register('sw.js', { updateViaCache: 'none' }).then(r => {
      // Installierte Apps bleiben oft tagelang offen: auch beim Zurückkehren nach einer neuen Fassung sehen
      document.addEventListener('visibilitychange', () => { if (!document.hidden) r.update().catch(() => {}); });
      return r.update().catch(() => {}); // sofort nachsehen, der Browser selbst wartet damit teils lange; ohne Netz egal
    }).catch(e => console.warn('Offline-Modus nicht verfügbar:', e));
    navigator.serviceWorker.ready.then(() => { $('offline').hidden = false; });
    if (asApp) navigator.storage?.persist?.().catch(() => {}); // Spielstand nicht automatisch löschen
  }
}
