# Blubberriff

Unterwasser-Jump'n'Run für Kinder: Eine Schildkröte sucht im Riff drei verschwommene Schildkrötenbabys und bringt sie zum Korallentor. Eine HTML-Datei (HTML, CSS, JavaScript, Canvas 2D) ohne externe Bibliotheken, als PWA installierbar und offline spielbar. Grafik und Ton entstehen im Code, nur Schrift und App-Symbole sind eigene Dateien.

## Starten

```bash
cd blubberriff && python3 -m http.server 8000 --bind 127.0.0.1
```

Dann `http://127.0.0.1:8000` öffnen. `index.html` lässt sich auch direkt öffnen, dann aber ohne Installation und Offline-Betrieb.

## Steuerung

| Aktion | Tastatur | Touch | Gamepad |
|---|---|---|---|
| Laufen | Pfeiltasten, A/D | Pfeile links unten | Stick, Steuerkreuz |
| Hüpfen, im Wasser nochmal zum Schwimmen | Leertaste, Pfeil hoch, W | großer Knopf | A / ✕ |
| Panzerwirbel | Umschalttaste, X, J | Panzer-Knopf | X / □ |
| Pause | Esc, P | Pause | Start |
| Ton an/aus | M | Ton | – |

## Spiel

- Ein Level mit Fahnen als Zwischenstationen. In jedem der drei Abschnitte ist ein Baby versteckt, das Versteck wechselt von Spiel zu Spiel.
- Drei Herzen, höchstens fünf. 20 Perlen geben ein Extra-Herz, manche Muscheln auch. Ohne Herzen geht es ab der letzten Fahne weiter, ein Game Over gibt es nicht.
- Der Panzerwirbel zerbricht Kisten und vertreibt Krabben und Kugelfische. Quallen sind Trampoline.
- Name, Panzer, Ton und die letzten Verstecke liegen im `localStorage` (`blubber-*`). Das Spiel schickt keine Daten weg.

## Ändern und veröffentlichen

1. Nach jeder Änderung `python3 version.py` ausführen. Das Skript trägt einen neuen Hash in `sw.js` ein. Ohne ihn behalten Geräte, die das Spiel schon gespeichert haben, die alte Fassung. `python3 version.py --check` prüft nur.
2. Diese Dateien in einen Ordner auf einem HTTPS-Server kopieren, `index.html` und `sw.js` zuletzt: `baloo2-600.woff2`, `baloo2-800.woff2`, `baloo2-LICENSE.txt`, `icon-180.png`, `icon-192.png`, `icon-512.png`, `manifest.json`, `index.html`, `sw.js`.

Ein installiertes Spiel lädt das Update beim nächsten Start mit Netz im Hintergrund und zeigt es beim Start danach.

Falls der Server eine Content Security Policy setzt, braucht das Spiel `script-src` und `style-src` mit `'unsafe-inline'` sowie `'self'` für `img-src`, `font-src`, `connect-src`, `worker-src` und `manifest-src`.

## Lizenz der Schrift

Baloo 2 steht unter der SIL Open Font License, siehe [`baloo2-LICENSE.txt`](baloo2-LICENSE.txt).
