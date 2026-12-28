# CLAUDE.md – Peer's Bike Simulator (`mtb3d/`)

MTB-Downhill im Browser, Ego-Perspektive. Plan mit Phasen und Budgets: [`PLAN.md`](PLAN.md).
Antworten und Doku auf Deutsch, Code-Bezeichner auf Englisch, Kommentare auf Deutsch.

## Architektur (harte Regeln)

| Crate | Aufgabe | Darf abhängen von |
|---|---|---|
| `crates/track` | Traildaten: Schema, Validierung, Geometrie als Vertex-Listen | nur Std und reine Daten-Crates (serde) |
| `crates/sim` | Simulation: Rapier-Welt, Bike, Sturz, Checkpoints, Zeit | `track`, `rapier3d` |
| `crates/game` | Bevy-App: Darstellung, Kamera, Eingabe, Ton, HUD, Dev-Werkzeuge | `sim`, `bevy` |

1. `track` und `sim` hängen **nie** von Bevy ab. Die Simulation läuft headless (`cargo test`).
2. Die öffentliche API von `sim` nutzt einfache Typen (`[f32; 3]`, `[f32; 4]`, eigene Structs), keine Rapier- oder Bevy-Typen.
3. Fester Takt: `sim::step` rückt immer genau `sim::DT` (1/60 s) vor. Bevy ruft es in `FixedUpdate` auf, die Darstellung interpoliert.
4. Keine Strecken- oder Bikewerte im Code, sondern unter `content/`. Ausnahmen: der Testhang als Test-Fixture (`track/src/testhang.rs`) sowie Starthütte und Zielbereich, die jeder Trail automatisch bekommt (`track/src/start.rs`, `track/src/finish.rs`).
5. Entwicklerwerkzeuge nur hinter dem Feature `dev` der Crate `game`.
6. Code aus `trucks/` wird kopiert, nie importiert.
7. Flächen in der Welt nutzen `TrailMaterial`, der Boden `GroundMaterial` (beide `game/src/look.rs`), nie `StandardMaterial` allein. Jede weitere Materialart kostet unter Windows Sekunden beim Laden. Bäume, Felsen, Gras, Start und Ziel teilen sich dieselbe Shaderfassung. Einzige Ausnahme ist das kleine `DustMaterial` für Staub und Erde (`game/src/dust.rs`).
8. Jedes Objekt kostet Zeit, auch unsichtbar. Umgebung entlang des Trails entsteht deshalb nur rund ums Bike (`game/src/surroundings.rs`), nie für die ganze Strecke auf einmal.
9. Zeit zählt `sim` in Takten (`sim/src/race.rs`), nie die Darstellung.

## Konventionen

- Meter, Sekunden, Kilogramm, Newton. Tempo intern in m/s, Anzeige in km/h.
- Y nach oben, Norden = −Z, Osten = +X. Bike-Vorwärts = lokales −Z.
- Trail: `s` = waagerechter Weg vom Start, `u` = Abstand nach rechts. Blender (X Ost, Y Nord, Z oben) wird im Export umgerechnet.
- Lenkung, Lenkwinkel und Schräglage: positiv = rechts. Quaternionen als `[x, y, z, w]`.
- Anzeigename nur in `game/src/main.rs` und `web/index.html`, sonst überall `mtb3d`. Banden und Flaggen übernehmen ihn über `tools/signs/bake_signs.py`.
- Schrift: Fira Sans SemiBold (OFL), auf Latin-1 reduziert. Bevys eingebaute Schrift hat keine Umlaute und bleibt aus.

## Assets

- Jede Datei aus fremder Quelle steht mit Quelle, Autor, Lizenz, Datum und Änderungen in `content/LICENSES.md`. Nur CC0 oder Eigenes, Ausnahme ist die Schrift (OFL). Musik, Töne und Titelbild (ElevenLabs) liegen nur lokal in `content/music/`, `content/sounds/` und `content/title/`, von Git ausgeschlossen. Das Spiel muss auch ohne sie fehlerfrei laufen, `game/build.rs` listet beim Bauen die vorhandenen Stücke und Töne.
- Originaltexturen, HDRIs und `.blend`-Dateien bleiben lokal (`quellen/`, `blender/`, beide ignoriert).
- Dateien werden zur Laufzeit geladen, nicht eingebettet, damit das WASM unter der Artifact-Grenze bleibt.

## Versionen (gepinnt)

- Rust 1.97.1, Bevy 0.20.1, Rapier 0.36.1, bevy_egui 0.43.2, wasm-bindgen 0.2.130, wasm-opt 131.
- Bevys API ändert sich stark. Vor Bevy-Code die Beispiele derselben Version lesen (`git clone --depth 1 --branch v0.20.1 https://github.com/bevyengine/bevy`).
- Bevy-Features sind einzeln aufgezählt, die Farbtabellen für TonyMcMapface und AgX fehlen bewusst (Größe). Tonemapping daher `AcesFitted`.
- Ein Upgrade ist ein eigener, geplanter Schritt.

## Prüfen

| Zweck | Befehl |
|---|---|
| Tests | `cargo test --release` |
| Lint | `cargo clippy --all-targets -- -D warnings` und `cargo clippy -p game --target wasm32-unknown-unknown --features dev -- -D warnings` |
| Trail | `cargo run --release -p sim --example pruefen content/tracks/<id>.json` |
| Blender-Add-on | siehe `tools/blender/README.md` |
| Browser und Größe | siehe `README.md` |

- `game` nur für `wasm32-unknown-unknown` bauen, für nativ fehlen auf dem Homeserver `pkg-config` und `libudev-dev`.
- Bildraten nur mit `--gpu` messen (integrierte AMD-Grafik des Homeservers) oder mit F6 auf Marcos Laptop. Ohne `--gpu` rechnet der Testbrowser in Software.
- Windows-Browser übersetzen Shader über Direct3D 11, das dauert dort viel länger als hier. Neue Materialarten immer auch auf Marcos Laptop prüfen.
- Fahrgefühl und Look beurteilt der Mensch.
