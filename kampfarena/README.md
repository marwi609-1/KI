# Peer's Kampfarena

3D-Arena-Shooter aus der Ego-Sicht fürs Tablet (Querformat, Safari und Chrome), ab etwa 12 Jahren. Klare Block-Figuren in einer hellen Arena. Du kämpfst gegen den Roboter KOBOLT. Wer den anderen zuerst 5-mal eliminiert, gewinnt die Runde. Nach jeder Niederlage bekommt KOBOLT ein Update und kämpft anders.

**Stand:** Stufe 1 (Arena, KOBOLT, Startwaffen, Einstieg, drei Schwierigkeitsgrade) und Stufe 2 (Aufgaben, Schlüssel, Shop, alle 16 Waffen, Speichern) sind fertig. Auf einem echten Tablet und mit Kindern ist noch nicht getestet.

## Starten

```sh
npm start            # http://127.0.0.1:8090, Zugriff von außen per SSH-Tunnel
npm run release      # baut die App für die Webseite: dist/ und dist-webseite.tar.gz
```

Kein Build-Schritt, nichts zu installieren: Three.js 0.187.0 (MIT) liegt unverändert in `vendor/`.

Zum Ausprobieren an die Adresse anhängen: `#kampf3` startet bei KOBOLT 3.0, `#fps` zeigt die Bildrate (beides zusammen: `#kampf3-fps`).

## Als App (PWA)

Auf den Server gehört der **Inhalt** von `dist/` (oder `dist-webseite.tar.gz`), in eine eigene Subdomain oder einen Unterordner. Es sind nur statische Dateien.

- **HTTPS** ist Pflicht, sonst gibt es keinen Offline-Speicher.
- `index.html`, `sw.js` und `manifest.webmanifest` am besten mit `Cache-Control: no-cache` ausliefern, `.js` und `.css` mit gzip oder Brotli.
- Bei einem Update alles ersetzen. `sw.js` kennt die Prüfsumme jeder Datei: Einzeln geänderte Dateien nimmt die App nicht an, bis `npm run release` erneut gelaufen ist. Der Server darf die Dateien deshalb auch nicht umschreiben (z. B. HTML verkleinern).

**iPad:** in Safari öffnen, „Teilen“, „Zum Home-Bildschirm“, dann über das Symbol starten. Der Knopf „Als App installieren“ im Menü zeigt diese Schritte. **Android und Rechner (Chrome):** derselbe Knopf öffnet den Installier-Dialog.

Steht im Menü „Offline spielbar“, sind alle Dateien auf dem Gerät. Eine neue Version lädt im Hintergrund und startet erst mit dem Knopf „Neue Version laden“ oder beim nächsten vollständigen Neustart, der Spielstand bleibt. Auf dem iPad hat die App einen eigenen Spielstand, getrennt von Safari.

## Steuerung

| | Tablet | Rechner (zum Testen) |
|---|---|---|
| Laufen | linker Daumen, Stick | WASD oder Pfeile |
| Umschauen | rechts wischen | Maus (Klick fängt sie ein, Esc gibt sie frei) |
| Angreifen | Feuer-Stick halten, dabei ziehen zielt | Maustaste halten |
| Springen | Pfeilknopf | Leertaste |
| Zielfernrohr | Fadenkreuz-Knopf, antippen schaltet an und aus | rechte Maustaste oder F |
| Auf Container | Rampe hinauflaufen, von der Kante springt man herunter | ebenso |
| Waffe wechseln | Knöpfe am rechten Rand | 1 bis 4 |
| Bombe | halten zeigt den Einschlag, loslassen wirft, andere Waffe antippen bricht ab | ebenso mit der Maus |

Weggesteckte Waffen laden von selbst nach. Nach dem Bombenwurf hat man wieder die vorige Waffe in der Hand. „Blick“ im Menü und in der Pause stellt das Umschau-Tempo ein.

Das Zielfernrohr gibt es an allen Schusswaffen und am Bogen, je nach Waffe zoomt es verschieden stark (`scope` in `src/balance.js`). Es bündelt die Schüsse (Schrot ausgenommen) und macht den Blick feinfühliger, dafür läuft man halb so schnell und sieht den Rand kaum. Waffenwechsel und jeder neue Kampf schalten es aus. Laut Testspieler ist es kein Muss: Es hilft vor allem dem Scharfschützengewehr, aus der Nähe schadet es eher.

Zielhilfe, auf allen Stufen gleich: Schüsse knapp daneben (etwa 2,6 Grad) treffen noch. Bei Touch wird der Blick über KOBOLT langsamer und folgt ihm beim Feuern sanft.

## Waffen und Aufgaben

Du trägst immer vier Waffen, eine je Kategorie. Gekauftes bleibt und lässt sich im Bildschirm „Waffen“ vor jeder Runde tauschen (Antippen legt an).

| Kategorie | Start | Im Shop (Schlüssel) |
|---|---|---|
| Primär | Gewehr | Bogen 5 (spannen, lautlos), Schrotflinte 8 (nah stark), Scharfschützengewehr 15 (Zoom, Ziellinie) |
| Sekundär | Pistole | Leuchtpistole 5 (setzt in Brand), Maschinenpistole 6 (schnell, streut), Revolver 8 (5 starke Schüsse) |
| Nahkampf | Sense | Messer 5 (fast dreifach von hinten), Katana 9 (halten wirft Schüsse zurück), Kettensäge 10 (Dauerschaden, macht langsam) |
| Hilfsmittel | Bombe | Rauchgranate 5 (KOBOLT sieht dich nicht), Medkit 8 (+50, kurz wehrlos), Froststrahl 10 (bremst ihn) |

Aufgaben, beginnen nach dem Abschluss von vorn und zählen auf allen Stufen gleich: 15 Eliminierungen = 3 Schlüssel, 2 gewonnene Runden = 2, 5 gespielte Runden = 1. Nach drei gewonnenen Runden sind es 5 Schlüssel, genug für die erste Waffe. Eine abgebrochene Runde zählt nicht als gespielt, ihre Eliminierungen bleiben. Proberunden mit `#kampf2` bis `#kampf5` zählen nicht.

Bei jeder neuen Waffe erklärt eine kurze Zeile beim ersten Mal die Bedienung.

## KOBOLT

| Fassung | Verhalten | Schwachstelle |
|---|---|---|
| 1.0 | läuft und schießt Salven | in Bewegung bleiben |
| 2.0 | schnell, weicht aus | nach dem Ausweichen 1,5 s ohne Ausweichen, schnelle Pistolenkugeln |
| 3.0 | Frontschild, dicker Schuss mit Ziellinie | Bombe, von hinten, beim dicken Schuss ist das Schild offen |
| 4.0 | nur Nahkampf: Sturmlauf mit roter Bahn, Hieb mit rotem Halbkreis | rennt er gegen Wand oder Container, ist er 1,6 s benommen |
| 5.0 | alles zusammen, beschädigt und mit Funken | wie oben |

Die Stufen Leicht, Normal und Schwer ändern nur Reaktionszeit, Zielgenauigkeit und Schaden.

Alle fünf Container sind über Rampen begehbar, für dich und für KOBOLT. Oben sieht man über die Deckungen, steht aber selbst frei: Jede Fassung erwischt einen dort, 4.0 und 5.0 stürmen auch die Rampe hoch. Von Container zu Boden reicht kein Nahkampf.

Jede neue Fassung zeigt die Kamera vor dem ersten Kampf kurz aus der Nähe. Ein Pfeil um das Fadenkreuz zeigt zu KOBOLT, wenn er nicht im Bild ist, und wird rot, sobald er zu einem starken Angriff ausholt.

## Aufbau

| Datei | Inhalt |
|---|---|
| `src/balance.js` | **alle Werte und Preise**, Karte, Fassungen, Stufen |
| `src/sim.js`, `src/robot.js` | Kampfregeln und Verhalten von KOBOLT, ohne Grafik, mit Startwert reproduzierbar |
| `src/view3d.js` | Three.js: Arena, Kamera, Waffe in der Hand, Effekte, Vorwarnungen |
| `src/models.js` | alle Figuren, Waffen und Oberflächen als Code |
| `src/progress.js` | Spielstand: Schlüssel, Besitz, Ausrüstung, Aufgaben, Reparatur kaputter Stände |
| `src/app.js`, `tools/sw.js`, `tools/release.mjs` | App: Installieren, Updates, Offline-Speicher, Paket für die Webseite |
| `src/hud.js` | Anzeige im Kampf |
| `src/audio.js` | alle Töne und die Musik, im Code erzeugt |
| `src/input.js` | Lauf-Stick, Blick, Feuer-Stick, Tastatur, Maus |
| `src/main.js`, `src/texts.js` | Bildschirme, Shop, Schleife, Einstieg, Sprüche und Tipps |

Die Regeln rechnen auf einer Karte von oben (50 Einheiten = 1 m) mit Höhe für Rampen, Container, Sprünge und Schüsse. Container und Rampen müssen im 50er-Raster liegen, damit KOBOLTs Wegsuche passt. So bleiben sie ohne Browser prüfbar.

Gespeichert werden Einstellungen, Schlüssel, Waffen, Aufgabenstand und die Zahl der Niederlagen in Folge, nur im `localStorage` des Geräts. Wer die Browserdaten löscht, fängt neu an. Das Spiel sendet nichts.

## Prüfen

```sh
npm test             # Regeln, jede Waffe, Spielstand, alle 256 Ausrüstungen, Balance-Ziele
npm run balance      # Tabelle: Siegquote je Stufe, Waffe und Kampf
node tools/balance.mjs waffen   # jede der 16 Waffen einzeln getauscht
node tools/balance.mjs kombis   # alle 256 Ausrüstungen durch alle fünf Kämpfe
NODE_PATH=/pfad/zu/node_modules npm run e2e           # Chromium mit echten Touch-Ereignissen (Playwright)
NODE_PATH=/pfad/zu/node_modules node e2e/pwa.mjs      # App: installierbar, ohne Netz, Update (läuft bei e2e mit, Zusatz „webkit“)
NODE_PATH=/pfad/zu/node_modules node e2e/safari.mjs   # WebKit, die Technik hinter Safari
NODE_PATH=/pfad/zu/node_modules node e2e/speed.mjs    # Bildrate bei iPad-Auflösung (Zusatz „4 rauch“: mit zwei Rauchwolken)
```

Die Balance misst ein künstlicher Testspieler (`tools/bot.mjs`) mit menschlicher Reaktionszeit und Zielfehlern. Seine Siegquoten sind gut zum Vergleichen, ersetzen aber keine echten Spieler.

## Vorlagen auf GitHub (Stand Dezember 2026)

| Projekt | Engine | Touch | Gegner-KI | Lizenz |
|---|---|---|---|---|
| [survev](https://github.com/leia-uwu/survev) (surviv.io-Nachbau) | PixiJS, mit Spielserver | ja | nur Test-Bots | GPL-3.0 |
| [The 11th Forest](https://github.com/FireTable/the-11th-forest) | Phaser 4 + React | Stick und Feuerknopf | Monsterwellen | MIT |
| [BUGSTORM](https://github.com/jlassiyoussef900/bugstorm) | keine (Canvas 2D + WebGL2) | nein | Wellen und Bosse | MIT |
| [arena5](https://github.com/kevinroast/arena5) | keine (Canvas 2D) | nein | einfache Gegnertypen | MIT |
| [phaser3-twin-stick-shooting](https://github.com/allardvanderouw/phaser3-twin-stick-shooting) | Phaser 3 | zwei Sticks | keine | MIT |
| [Scrim](https://github.com/catinrage/scrim) | eigene | nicht geprüft | Bots | alle Rechte vorbehalten |
| [Shooter-2D](https://github.com/faresdief/Shooter-2D) | keine (Canvas) | ja | nicht geprüft | proprietär |

**Wahl:** eigenes Spiel, gezeichnet mit [Three.js](https://github.com/mrdoob/three.js) (MIT). Kein Projekt bringt ein Duell gegen einen wandelbaren Roboter mit, und das ähnlichste (survev) hätte das ganze Spiel unter die GPL gestellt. Die Tabelle stammt vom ersten Entwurf mit Sicht von oben. Für die Ego-Sicht kam nur eine reine 3D-Bibliothek dazu, die Kampflogik blieb eigenständig und lässt sich ohne Browser tausendfach durchspielen. Übernommen sind bewährte Ideen, kein Spielcode: schwebender Stick mit eigener Fingerverfolgung (wie The 11th Forest und nipplejs), Auflösung automatisch senken, wenn es ruckelt (wie BUGSTORM).

## Fremde Bestandteile

Three.js (MIT, `vendor/three-LICENSE.txt`) und die Schrift Barlow Semi Condensed (SIL Open Font License, `fonts/`). In `vendor/RoundedBoxGeometry.js` ist nur der Importpfad angepasst. Figuren, Waffen, Symbole und Töne sind eigene Entwürfe.
