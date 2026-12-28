# Peer's Bike Simulator (`mtb3d/`)

Downhill im Bikepark aus der Ego-Perspektive, im Browser: Rust, kompiliert zu WebAssembly, Physik mit Rapier, Darstellung mit Bevy (WebGL2). Ziel ist ein Trail von rund 5 Minuten Fahrzeit auf Zeit. Nicht zu verwechseln mit [`mtb-trail/`](../mtb-trail/).

**Stand:** Phase 4 (ganzer Trail und Zeitfahren). Sieben Trails aus Blender: der **Pumptrack** zum Aufwärmen (600 m, Wellen und Steilkurven), Abschnitt 1 (650 m), Flowtrail (1,3 km, leicht), Steilhang (1,2 km, anspruchsvoller), die **Luftlinie** (2,5 km, sehr schwer, große Schanzen), der **Talschuss** (1,5 km, schwer, schnelle Rennabfahrt) und die **Große Abfahrt** (3,6 km, rund fünf Minuten, fünf Teile von der Gipfelwiese bis zum Zielhang). Gefahren wird auf Zeit mit Countdown, Zwischenzeiten und Bestzeit. Dazu gibt es den Testhang aus Phase 1. Nächste Schritte in [`PLAN.md`](PLAN.md).

## Aufbau

| Pfad | Zweck |
|---|---|
| `crates/track` | Traildaten: Dateiformat, Prüfung, Trailband, Gelände, Testhang (ohne Bevy) |
| `crates/sim` | Simulation mit Rapier: Bike, Sturz, Checkpoints, Uhr, Autopilot, Prüffahrt (ohne Bevy, läuft headless) |
| `crates/game` | Bevy-App: Ego-Kamera, Eingabe, HUD, Szene; Entwicklerwerkzeuge hinter Feature `dev` |
| `content/` | Trails (`tracks/*.json` und `.png`), Bikewerte (`bikes/*.json`), Texturen, Himmel, Schrift; Quellen und Lizenzen in [`content/LICENSES.md`](content/LICENSES.md) |
| `tools/blender/` | Blender-Add-on für Trails, Anleitung in [`tools/blender/README.md`](tools/blender/README.md) |
| `tools/cockpit/` | Baut Lenker, Bremsen, Gabel, Vorderrad, Handschuhe und Ärmel samt Texturen |
| `tools/rider/` | Baut den Fahrer und das Heck des Bikes für die Seitenansicht am Ziel, samt Texturen |
| `tools/env/` | Umrechnung eines HDRI in Himmel und Umgebungslicht |
| `tools/wasm-size.sh` | Ruft Trunk nach dem Bau auf: trägt die echte Größe des WASM-Moduls für den Ladebalken ein |
| `tools/music/` | Macht aus einem Stück eine nahtlose Schleife für einen Trail. Musik, Töne und Titelbild liegen nicht im Repo (siehe `PLAN.md`). Ohne sie läuft das Spiel ohne Musik, Landungs-, Sturz-, Jubel- und Waldgeräusche und zeigt den Namen als Text |
| `tools/sounds/` | Schneidet die Töne für Landung, Sturz, Jubel und Wald zu und gleicht ihre Lautstärke an |
| `tools/signs/` | Zeichnet Zielbanner, Banden und Flaggen mit dem Spielnamen |
| `tools/nature/` | Baut Bäume, Felsen, Gras und Farn samt Texturen aus Poly-Haven-Modellen |
| `tools/start/` | Zeichnet Holz und Startschild der Starthütte |
| `tools/textures/` | Baut die Bodentexturen aus vier Poly-Haven-Texturen |
| `tools/pwa/`, `tools/webseite.sh` | Offline-Speicher und Paket für die Webseite |
| `tools/icon/` | Zeichnet das App-Symbol |
| `web/`, `e2e/` | Einstiegsseite, Browser-Tests, Größenprüfung |

## Bauen und starten

Voraussetzungen: [rustup](https://rustup.rs) (Toolchain 1.97.1 kommt über `rust-toolchain.toml`) und [Trunk](https://trunkrs.dev).

```bash
cd mtb3d
trunk serve --features dev                 # http://127.0.0.1:8081
trunk build --release                      # Veröffentlichungs-Build nach dist/
cargo test --release -p sim -p track       # Simulation und Traildaten, headless
```

Schneller Bau zum Ausprobieren (nach dem ersten Mal unter einer halben Minute, dafür groß und langsamer, nicht für Messungen):

```bash
trunk build --cargo-profile quick --features dev --dist dist-quick --public-url ./
```

Prüfen (Playwright muss über `NODE_PATH` auffindbar sein):

```bash
node e2e/smoke.mjs                         # lädt dist/, fährt, meldet Konsolenfehler
node e2e/size-check.mjs                    # Größenbudgets aus PLAN.md
node e2e/race.mjs dist-test 1              # Autopilot fährt Trail 1 auf Zeit: Pause, Ergebnis, Bestzeit (5 = Große Abfahrt, 5 Minuten; 6 = Luftlinie, 3 Minuten; 7 = Talschuss, 2 Minuten)
node e2e/ipad.mjs dist-test                # stellt das iPad mit Controller nach: Tippen, Ton, Auswahl, Pause
```

Test-Link (Release-Optimierung mit Entwicklerwerkzeugen, relative Pfade):

```bash
trunk build --release --features dev --dist dist-test --public-url ./
node e2e/size-check.mjs dist-test --artifact
node e2e/smoke.mjs dist-test --dev --gpu --bench
```

`--gpu` nutzt die echte Grafikkarte bei 1920 × 1080. Ohne den Schalter rechnet der Browser in Software, die Bildraten sind dann wertlos.

Der Inhalt von `dist-test/` lässt sich als statische Seite hosten, z. B. als privates Artifact auf claude.ai.

## Auf die Webseite

```bash
sh tools/webseite.sh                       # Bau ohne Entwicklerwerkzeuge, als PWA nach dist/
node e2e/pwa.mjs                           # Offline-Speicher, Start ohne Netz, Update
```

Auf den Server gehört der **Inhalt** von `dist/` (oder `dist-webseite.tar.gz`), in eine eigene Subdomain oder einen Unterordner. Es sind nur statische Dateien.

- **HTTPS** ist Pflicht, sonst gibt es weder Offline-Speicher noch Controller.
- `.wasm` als `application/wasm` ausliefern und `.wasm`, `.js`, `.json` mit gzip oder Brotli komprimieren.
- `index.html`, `sw.js`, `manifest.json` und `assets/` mit `Cache-Control: no-cache`, `game-*` darf lange liegen bleiben.
- Bei einem Update alles ersetzen. `sw.js` kennt die Prüfsumme jeder Datei: Einzeln geänderte Dateien nimmt das Spiel nicht an, bis `tools/pwa/pack.mjs` erneut gelaufen ist.
- Musik, Töne und Titelbild liegen nicht im Repo, deshalb auf einem Rechner bauen, der sie hat.

Am iPad in Safari öffnen, „Teilen“, „Zum Home-Bildschirm“ und das Spiel von dort starten. In Safari selbst nimmt das iPad der Seite den Controller weg.

## Steuerung

| Aktion | Tastatur | Gamepad |
|---|---|---|
| Lenken, in der Luft drehen | A, D | linker Stick waagerecht |
| Gewicht vor, zurück, in der Luft nicken | Pfeil hoch, runter | linker Stick senkrecht |
| Treten | W | rechter Trigger |
| Bremsen | S | linker Trigger |
| Tief gehen (halten), springen oder pumpen (loslassen) | Leertaste | unterer Knopf: A, auf Joy-Con B (Süd) |
| Backflip, nur in der Luft, braucht einen großen Sprung | E | rechter Knopf: B, auf Joy-Con A (Ost) |
| Doppelter Backflip, nur an sehr großen Schanzen, am besten mit Absprung | E in der ersten Drehung noch einmal drücken und halten | ebenso mit dem rechten Knopf |
| No-Hander, nur im Backflip (halten) | Y | unterer Knopf (Süd), oder den rechten ein zweites Mal drücken |
| Letzter Checkpoint | R | Y (Nord) |
| Neustart | Enter | – |
| Pause, von dort weiter, neu starten oder zur Trailauswahl | Esc oder P | Start oder Select |
| In der Trailauswahl | Pfeiltasten und Enter, 1 bis 7 oder Mausklick | Stick oder Steuerkreuz, jede andere Taste außer Select startet |
| Ton aus und an | M | – |
| Knöpfe neu belegen | – | im Titelbild auf „Controller einrichten“ tippen oder klicken |
| Zu einem Checkpoint springen (nur `dev`) | 1 bis 8, F4 zum nächsten, 0 kurz vor das Ziel | – |
| Nächste Strecke (nur `dev`): Pumptrack, Abschnitt 1, Flowtrail, Steilhang, Große Abfahrt, Luftlinie, Talschuss, Testhang | 9 | – |
| Trail aus Blender laden (nur `dev`) | JSON und PNG ins Fenster ziehen | – |
| Regler für Bike und Kamera (nur `dev`) | F2 | – |
| Messfahrt, ca. 1 Minute (nur `dev`) | F6 | – |
| Grafikvariante wechseln (nur `dev`) | F7 | – |
| Autopilot fährt (nur `dev`), W übernimmt wieder | F8 | – |

## Zeitfahren

- Die Uhr startet nach dem Countdown. Nach einem Sturz oder mit R geht es am letzten Checkpoint weiter, die Uhr läuft durch. Verloren ist nur die Zeit.
- Zwischenzeiten gibt es am Ende jedes Trailteils, im Ziel eine Tabelle mit dem Abstand zur Bestzeit.
- Die Bestzeit liegt im Browser (`localStorage`), je Trail eine. Ändern sich Trail oder Bikewerte, zählt eine neue.
- Wer sich mit den Entwicklertasten versetzt, fährt ohne Wertung.
- Verliert das Fenster den Fokus, hält das Spiel an.
