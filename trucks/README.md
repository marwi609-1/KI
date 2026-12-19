# Trucks

Arcade-Offroad-Rennspiel im Browser mit Kamera von oben: Rust, kompiliert zu WebAssembly, Physik mit Rapier, Darstellung mit Bevy (WebGL2). Eigenes Spiel im Genre, Bestenliste nur lokal im Browser.

**Stand:** Phase 3 (Streckenformat und Editor) ist technisch umgesetzt. Ein Truck fährt auf der ersten Strecke „Steinbruch“; Strecken sind JSON-Dateien und lassen sich im Spiel-Editor (F3) oder per Blender-Export bauen. Rennlogik und Gegner folgen ab Phase 4. Details und nächste Schritte in [`PLAN.md`](PLAN.md).

## Dokumente

| Datei | Inhalt |
|---|---|
| [`PLAN.md`](PLAN.md) | Technikentscheidungen, Architektur, Phasenplan mit Stand und Messwerten |
| [`GDD.md`](GDD.md) | Spielkonzept (verbindlich): Rennformat, Steuerung, Fahrzeuge, Look |
| [`CLAUDE.md`](CLAUDE.md) | Architekturregeln und Konventionen für die Arbeit am Code |

## Aufbau

| Pfad | Zweck |
|---|---|
| `crates/track` | Streckendaten: Schema, Validierung, Geometrie (ohne Bevy) |
| `crates/sim` | Simulation: Rapier-Welt, Fahrzeug, später Rennen und KI (ohne Bevy, läuft headless) |
| `crates/game` | Bevy-App: Darstellung, Kamera, Eingabe, HUD; Entwicklerwerkzeuge hinter Feature `dev` |
| `content/` | Strecken (`tracks/*.json`), Fahrzeugdaten (`vehicles/*.json`), Schrift |
| `tools/blender/` | Exportskript: Blender-Kurve → Strecken-JSON |
| `web/index.html` | Einstiegsseite für den WASM-Build (Trunk) |
| `e2e/` | Browser-Smoke-Test und Größenprüfung (Playwright, Node) |

## Bauen und starten

Voraussetzungen: [rustup](https://rustup.rs) (Toolchain 1.97.1 mit `wasm32-unknown-unknown` wird über `rust-toolchain.toml` automatisch installiert) und [Trunk](https://trunkrs.dev). Für den nativen Start unter Linux zusätzlich `libudev-dev` und `libasound2-dev`. Der erste Bevy-Build dauert mehr als 10 Minuten.

```bash
cd trucks
trunk serve                              # Browser-Version unter http://localhost:8080
trunk serve --features dev               # mit Entwicklerwerkzeugen (F1–F4)
cargo run -p game --features dev         # nativ auf dem Desktop
trunk build --release                    # Veröffentlichungs-Build nach dist/
```

Tests und Prüfungen:

```bash
cargo test --release                               # headless: 18 Fahrtests, 4 Streckentests, 12 Formattests
cargo run -p track --release --example vorschau -- content/tracks/steinbruch.json target/strecke.svg
cargo run -p sim --release --example fahrwerte     # Höchsttempo, Beschleunigung, Bremsweg
node e2e/smoke.mjs                                 # nach trunk build --release, braucht Playwright (Node)
node e2e/size-check.mjs                            # Größenbudget 6,0 MB Brotli
```

Test-Build zum Ausprobieren ohne lokale Installation (Release-Optimierung, aber mit F1–F4, relative Pfade, damit er unter einer beliebigen Adresse läuft):

```bash
trunk build --release --features dev --dist dist-test --public-url ./
node e2e/smoke.mjs dist-test --dev                 # vorher prüfen
```

Der Inhalt von `dist-test/` (rund 29 MB) lässt sich als statische Seite hosten, z. B. als privates Artifact auf claude.ai. Der Browser muss WebGL2 können; nach dem Laden einmal ins Bild klicken.

## Steuerung

| Aktion | Tastatur | Gamepad |
|---|---|---|
| Gas | W / ↑ | rechter Trigger |
| Bremse / Rückwärts | S / ↓ | linker Trigger |
| Lenken | A, D / ←, → | linker Stick |
| Nitro | Leertaste | A (Süd) |
| Handbremse | Shift | B (Ost) |
| Zurücksetzen | R | Y (Nord) |
| Collider und Rad-Strahlen (nur `dev`) | F1 | – |
| Tuning-Panel (nur `dev`) | F2 | – |
| Strecken-Editor / Testfahren (nur `dev`) | F3 | – |
| Strecken und Testkurs reihum (nur `dev`) | F4 | – |

## Neue Strecke bauen

1. Im Dev-Build F3 drücken. Punkte ziehen, mit Shift+Klick einfügen, mit Entf löschen; Breite, Höhe, Neigung, Untergrund und Ränder im Fenster einstellen; Objekte und Gelände in den aufklappbaren Bereichen. Fehler zeigt das Fenster sofort an, gültige Änderungen werden nach kurzer Pause neu aufgebaut. Mit F3 zurück ins Fahren.
2. Neue `id` und Namen eintragen. Nativ „Speichern“ schreibt `content/tracks/<id>.json`; im Browser „JSON kopieren“ und als Datei unter diesem Namen ablegen. Alternativ die Grobform in Blender zeichnen und mit `tools/blender/export_track.py` exportieren (Aufruf im Kopf des Skripts), dann im Editor per „JSON einfügen“ verfeinern.
3. `cargo test --release` prüft jede Datei in `content/tracks/`. Beim Bauen wird jede Datei dort automatisch eingebunden (`crates/track/build.rs`), im Dev-Build schaltet F4 reihum durch alle Strecken. Eine Streckenauswahl im Menü folgt in Phase 8.
