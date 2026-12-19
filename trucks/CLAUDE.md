# CLAUDE.md – Truck-Rennspiel (`trucks/`)

Arcade-Offroad-Rennspiel im Browser. Plan: [`PLAN.md`](PLAN.md), Spielkonzept: [`GDD.md`](GDD.md) (v1.0, verbindlich).
Antworten und Doku auf Deutsch, Code-Bezeichner auf Englisch, Kommentare auf Deutsch.

## Architektur (harte Regeln)

| Crate | Aufgabe | Darf abhängen von |
|---|---|---|
| `crates/track` | Streckendaten: Schema, Validierung, Geometrie als Vertex-Listen | nur Std und reine Daten-Crates (serde) |
| `crates/sim` | Simulation: Rapier-Welt, Fahrzeuge, Rennen, Recovery, KI | `track`, `rapier3d` |
| `crates/game` | Bevy-App: Darstellung, Kamera, Eingabe, Audio, UI, Dev-Werkzeuge | `sim`, `bevy` |

1. `track` und `sim` hängen **nie** von Bevy ab. Die Simulation muss headless laufen (`cargo test`).
2. Die öffentliche API von `sim` nutzt einfache Typen (`[f32; 3]`, `[f32; 4]`, eigene Structs), keine Rapier- oder Bevy-Typen.
3. Fester Takt: `sim::step` rückt immer genau `sim::DT` (1/60 s) vor. Bevy ruft es in `FixedUpdate` auf, die Darstellung interpoliert.
4. Spieler und KI steuern über dieselbe `sim::ControlInput`. Keine Sonderregeln für die KI.
5. Keine Strecken- oder Fahrzeugzahlen im Code: Fahrzeuge in `content/vehicles/*.json`. Strecken in `content/tracks/*.json`. Ausnahme: der Testkurs in `sim::scenes` bleibt als Test-Fixture im Code.
6. Strecken und Fahrzeuge haben eine stabile `id` und einen separaten `display_name`.
7. Entwicklerwerkzeuge nur hinter dem Feature `dev` der Crate `game`.

## Konventionen

- Einheiten: Meter, Sekunden, Kilogramm, Newton. Geschwindigkeiten intern in m/s, Anzeige in km/h.
- Koordinaten: Y nach oben, Norden = −Z (oben auf dem Bildschirm), Osten = +X.
- Fahrzeug-Vorwärts = lokales −Z (wie bei Bevy). Lenkung +1 = rechts = Drehung im Uhrzeigersinn von oben.
- Quaternionen in der `sim`-API als `[x, y, z, w]`.
- Farben aus GDD, Abschnitt 10, zentral in `game/src/scene.rs` (`palette`).
- Schrift: Fira Sans SemiBold (OFL), auf Latin-1 reduziert, liegt in `content/fonts/` und wird in `game/src/fonts.rs` als Standard-Schrift eingebettet. Bevys eingebaute Schrift (`default_font`) bleibt aus, sie hat keine Umlaute. Neue Sonderzeichen erfordern ein neues Subset (`pyftsubset`, Zeichenliste in der Commit-Historie bzw. `fonts.rs`).

## Versionen (gepinnt)

- Rust 1.97.1 (`rust-toolchain.toml`), Ziel `wasm32-unknown-unknown`.
- **Bevy 0.20.1**: Die API ändert sich stark zwischen Versionen. Vor dem Schreiben von Bevy-Code die Beispiele derselben Version lesen (`git clone --depth 1 --branch v0.20.1 https://github.com/bevyengine/bevy`), nicht aus dem Gedächtnis arbeiten. Es gibt ein neues Szenen-Makro (`bsn!`); wir nutzen bewusst die klassische `Commands`-API.
- Rapier 0.36.1 (Mathe über `glamx`, d. h. glam-Typen; `PhysicsWorld` als Komfort-Hülle).
- wasm-bindgen 0.2.130: `wasm-bindgen-cli` muss genau diese Version haben (`Trunk.toml`).
- Ein Upgrade ist ein eigener, geplanter Schritt mit eigenem Commit.

## Befehle (aus `trucks/`)

| Zweck | Befehl |
|---|---|
| Tests (Simulation, headless) | `cargo test --release` (Release, weil die Fahrtests viele Takte rechnen) |
| Fahrwerte messen | `cargo run -p sim --release --example fahrwerte` |
| Strecke prüfen und als SVG zeigen | `cargo run -p track --release --example vorschau -- content/tracks/<id>.json <bild.svg>` |
| Blender-Export testen (ohne Blender) | `python3 tools/blender/export_track.py --selbsttest` |
| Lint | `cargo clippy --all-targets -- -D warnings` und `cargo clippy -p game --target wasm32-unknown-unknown --features dev -- -D warnings` |
| Formatierung | `cargo fmt --all` |
| Entwicklung im Browser | `trunk serve --features dev` → <http://localhost:8080> |
| Veröffentlichungs-Build | `trunk build --release` → `dist/` |
| Browser-Smoke-Test | `trunk build --release && node e2e/smoke.mjs` (Dev-Build: `node e2e/smoke.mjs <dir> --dev`) |
| Größenbudget prüfen | `node e2e/size-check.mjs` (nach `trunk build --release`, Budget 6,0 MB Brotli) |
| Nativ starten (lokal) | `cargo run -p game --features dev` |

Hinweise:
- In der Cloud-Session fehlt `libudev` (Gamepad-Unterstützung unter Linux). Die Crate `game` dort nur für `wasm32-unknown-unknown` bauen. Auf einem Linux-Desktop werden `libudev-dev` und `libasound2-dev` gebraucht.
- Der erste Bevy-Build dauert mehr als 10 Minuten. Lange Builds im Hintergrund starten.

## Arbeitsweise

- Ein Schritt = eine prüfbare Änderung = ein Commit.
- Nach jeder Änderung: `cargo fmt`, `cargo clippy`, `cargo test`, bei sichtbaren Änderungen Smoke-Test mit Screenshot.
- Fahrgefühl beurteilt der Mensch. Die KI liefert Parameter und Regler, keine Behauptungen über „fühlt sich gut an“.
