# Peer's Bike Simulator (`mtb3d/`)

Downhill im Bikepark aus der Ego-Perspektive, im Browser: Rust, kompiliert zu WebAssembly, Physik mit Rapier, Darstellung mit Bevy (WebGL2). Ziel ist ein Trail von rund 5 Minuten Fahrzeit auf Zeit. Nicht zu verwechseln mit [`mtb-trail/`](../mtb-trail/).

**Stand:** Phase 3 (Grafik). Das Bike fährt mit Federung, Schräglage, Pumpen, Sprüngen und Stürzen über drei Trails aus Blender: Abschnitt 1 (650 m), Flowtrail (1,3 km, leicht) und Steilhang (1,2 km, anspruchsvoller). Dazu gibt es den Testhang aus Phase 1. Boden, Licht, Himmel, Bäume, Felsen, Gras, Lenker und Arme sind gestaltet. Vor der Fahrt zeigt ein Titelbild mit Musik die drei Trails zur Auswahl. Nächste Schritte in [`PLAN.md`](PLAN.md).

## Aufbau

| Pfad | Zweck |
|---|---|
| `crates/track` | Traildaten: Dateiformat, Prüfung, Trailband, Gelände, Testhang (ohne Bevy) |
| `crates/sim` | Simulation mit Rapier: Bike, Sturz, Checkpoints, Autopilot, Prüffahrt (ohne Bevy, läuft headless) |
| `crates/game` | Bevy-App: Ego-Kamera, Eingabe, HUD, Szene; Entwicklerwerkzeuge hinter Feature `dev` |
| `content/` | Trails (`tracks/*.json` und `.png`), Bikewerte (`bikes/*.json`), Texturen, Himmel, Schrift; Quellen und Lizenzen in [`content/LICENSES.md`](content/LICENSES.md) |
| `tools/blender/` | Blender-Add-on für Trails, Anleitung in [`tools/blender/README.md`](tools/blender/README.md) |
| `tools/cockpit/` | Baut Lenker, Bremsen, Gabel, Vorderrad, Handschuhe und Ärmel samt Texturen |
| `tools/env/` | Umrechnung eines HDRI in Himmel und Umgebungslicht |
| `tools/music/` | Macht aus einem Stück eine nahtlose Schleife für einen Trail. Musik und Titelbild liegen nicht im Repo (siehe `PLAN.md`), ohne sie läuft das Spiel ohne Musik und zeigt den Namen als Text |
| `tools/signs/` | Zeichnet Zielbanner, Banden und Flaggen mit dem Spielnamen |
| `tools/nature/` | Baut Bäume, Felsen, Gras und Farn samt Texturen aus Poly-Haven-Modellen |
| `tools/textures/` | Baut die Bodentexturen aus vier Poly-Haven-Texturen |
| `web/`, `e2e/` | Einstiegsseite, Browser-Smoke-Test, Größenprüfung |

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
```

Test-Link (Release-Optimierung mit Entwicklerwerkzeugen, relative Pfade):

```bash
trunk build --release --features dev --dist dist-test --public-url ./
node e2e/size-check.mjs dist-test --artifact
node e2e/smoke.mjs dist-test --dev --gpu --bench
```

`--gpu` nutzt die echte Grafikkarte bei 1920 × 1080. Ohne den Schalter rechnet der Browser in Software, die Bildraten sind dann wertlos.

Der Inhalt von `dist-test/` lässt sich als statische Seite hosten, z. B. als privates Artifact auf claude.ai.

## Steuerung

| Aktion | Tastatur | Gamepad |
|---|---|---|
| Lenken, in der Luft drehen | A, D | linker Stick waagerecht |
| Gewicht vor, zurück, in der Luft nicken | Pfeil hoch, runter | linker Stick senkrecht |
| Treten | W | rechter Trigger |
| Bremsen | S | linker Trigger |
| Tief gehen (halten), springen oder pumpen (loslassen) | Leertaste | A (Süd) |
| Letzter Checkpoint | R | Y (Nord) |
| Neustart | Enter | – |
| Zurück zur Trailauswahl | Esc | Select |
| In der Trailauswahl | Pfeiltasten und Enter, 1 bis 3 oder Mausklick | Stick oder Steuerkreuz, jede andere Taste außer Select startet |
| Ton aus und an | M | – |
| Zu einem Checkpoint springen (nur `dev`) | 1 bis 8, F4 zum nächsten, 0 kurz vor das Ziel | – |
| Nächste Strecke (nur `dev`): Abschnitt 1, Flowtrail, Steilhang, Testhang | 9 | – |
| Trail aus Blender laden (nur `dev`) | JSON und PNG ins Fenster ziehen | – |
| Regler für Bike und Kamera (nur `dev`) | F2 | – |
| Messfahrt, ca. 1 Minute (nur `dev`) | F6 | – |
| Grafikvariante wechseln (nur `dev`) | F7 | – |
