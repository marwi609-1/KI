# Blechhausen

3D-Autospiel im Browser: frei durch eine Stadt am Meer fahren, Geld einsammeln, im Autohaus neue Autos kaufen. Für Tastatur, Gamepad und Touch (Querformat empfohlen).

## Starten

`index.html` im Browser öffnen, kein Server und kein Build nötig. Fürs Tablet den Ordner als statische Dateien ausliefern.

## Steuerung

| | Tastatur | Touch |
|---|---|---|
| Lenken, Gas, Bremse/rückwärts | WASD oder Pfeile | Regler links, Knöpfe rechts |
| Driften | Leertaste | Drift |
| Turbo | Umschalt | Turbo |
| Autohaus | E oder zum roten A fahren und anhalten | Knopf „Autohaus“ |
| Hupe (im Streifenwagen: Blaulicht) | H | Hupe |
| Kamera | C | Knopf „Kamera“ |
| Zurück auf die Straße | R | – |
| Pause | Esc oder P | Pausenknopf |

## So kommt man an Geld

- Münzen 10 €, Bündel 50 €, Säcke 250 €. Wer schnell nacheinander sammelt, bekommt bis zu ×5.
- 12 versteckte Sterne zu je 1.000 €, alle zusammen bringen 25.000 € extra.
- **F** auf der Karte: Fahrgast rechtzeitig ans Ziel bringen. **R**: Rennen durch acht Tore. Starten durch Anhalten im Licht.
- **€** auf der Karte: Geldtransporter, fünfmal rammen.
- Geldregen (☂), weite Sprünge, lange Drifts, Holzkisten.

Zwölf Autos von 0 bis 180.000 €, jedes mit eigener Besonderheit, dazu Lackfarben und Ausbau von Motor, Turbo und Geldmagnet. Der Spielstand liegt im `localStorage` des Browsers.

## Aufbau

| Datei | Inhalt |
|---|---|
| `src/util.js` | Helfer, `Batch` (viele Teile in einer Geometrie) |
| `src/cars.js` | Werte und Preise (`CARS`), Automodelle aus Seitenprofilen |
| `src/city.js` | Stadtplan (`MAP`, ein Buchstabe je Block), Bauten, Kollision und Bodenhöhe |
| `src/world.js` | Tageszeit, Partikel, Geld, Verkehr, Fußgänger, umfahrbare Gegenstände |
| `src/game.js` | Fahrphysik, Aufträge (`quest`), Autohaus, Anzeige, Eingabe |
| `src/audio.js` | Klänge per Web Audio |

Klassische Skripte statt Module, damit das Spiel auch über `file://` läuft. Three.js r187 (MIT) liegt in `vendor/`, die Schrift Barlow (OFL) in `fonts/`. `window.__spiel` ist der Zugang für automatische Tests. Bei Rucklern in der Pause „Grafik: schnell“ wählen.
