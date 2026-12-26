# Peer's Bike Simulator (`mtb3d/`)

Downhill im Bikepark aus der Ego-Perspektive, im Browser: Rust, kompiliert zu WebAssembly, Physik mit Rapier, Darstellung mit Bevy (WebGL2). Ziel ist ein Trail von rund 5 Minuten Fahrzeit auf Zeit. Nicht zu verwechseln mit [`mtb-trail/`](../mtb-trail/).

**Stand:** Phase 0 (Gerüst und Risikoprobe). Das Bike ist noch ein Platzhalter ohne Federung und Balance, der Wald eine Grafikprobe zum Messen. Nächste Schritte in [`PLAN.md`](PLAN.md).

## Aufbau

| Pfad | Zweck |
|---|---|
| `crates/track` | Traildaten: Schema und Validierung (ohne Bevy) |
| `crates/sim` | Simulation mit Rapier (ohne Bevy, läuft headless) |
| `crates/game` | Bevy-App: Ego-Kamera, Eingabe, HUD, Grafikprobe; Entwicklerwerkzeuge hinter Feature `dev` |
| `content/` | Texturen, Himmel, Schrift; Quellen und Lizenzen in [`content/LICENSES.md`](content/LICENSES.md) |
| `tools/env/` | Umrechnung eines HDRI in Himmel und Umgebungslicht |
| `web/`, `e2e/` | Einstiegsseite, Browser-Smoke-Test, Größenprüfung |

## Bauen und starten

Voraussetzungen: [rustup](https://rustup.rs) (Toolchain 1.97.1 kommt über `rust-toolchain.toml`) und [Trunk](https://trunkrs.dev).

```bash
cd mtb3d
trunk serve --features dev                 # http://127.0.0.1:8081
trunk build --release                      # Veröffentlichungs-Build nach dist/
cargo test --release                       # Simulation und Traildaten, headless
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
| Lenken | A, D | linker Stick waagerecht |
| Gewicht vor, zurück (wirkt ab Phase 1) | Pfeil hoch, runter | linker Stick senkrecht |
| Treten | W | rechter Trigger |
| Bremsen | S | linker Trigger |
| Springen (halten, loslassen) | Leertaste | A (Süd) |
| Zurücksetzen | R | Y (Nord) |
| Kamera einstellen (nur `dev`) | F2 | – |
| Messfahrt, ca. 1 Minute (nur `dev`) | F6 | – |
| Grafikvariante wechseln (nur `dev`) | F7 | – |
