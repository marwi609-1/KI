# Plan: Arcade-Truck-Rennspiel im Browser (Rust + WebAssembly + Rapier)

Vorbild: <https://supertruckrally.com/building-super-truck-rally>. Ziel ist ein **eigenes** Spiel im selben Genre: Arcade-Offroad-Rennen mit Kamera von schräg oben, KI-Gegnern und Bestenlisten. Name, Strecken und Look des Originals werden nicht nachgebaut.

Status: Phase 0 abgeschlossen ([`GDD.md`](GDD.md) v1.0). Phase 1 abgeschlossen (16.12.2026). Phase 2 technisch umgesetzt (17.12.2026), Abnahme des Fahrgefühls offen.

**Getroffene Entscheidungen**

| Thema | Entscheidung |
|---|---|
| Stack | Rust, kompiliert zu WebAssembly, Physik mit Rapier |
| Ablage | Eigener Ordner `trucks/` in diesem Repo |
| Darstellung | Bevy |
| Grafik-API | WebGL2 |
| Kamera | Draufsicht |
| Plattform | Desktop-Browser (Tastatur und Gamepad). Nativer Build nur als Entwicklungswerkzeug, kein Mobil |
| Bestenliste | Nur lokal im Browser, kein Backend |

---

## 1. Was der Artikel über das Original sagt

| Bereich | Original |
|---|---|
| Sprache / Laufzeit | Rust, kompiliert zu WebAssembly, läuft im Browser |
| Rendering | WebGPU, Modelle als glTF |
| Physik | Rapier (Rigid Bodies), dazu eigene Federung und eigene Arcade-Lenkung und -Beschleunigung |
| Assets | Blender für Trucks, Requisiten und Flaggen; Gelände und Straßen werden zum Teil zur Laufzeit erzeugt |
| Tools | Eigener Level-Editor, „Sound Audition Lab“ zum Probehören, Figma |
| Audio | Musik mit Suno erzeugt (sehr viele Kandidaten, wenige behalten); Soundeffekte als gekauftes Paket |
| Online | Nur Bestenlisten (versioniert, je Fahrmodus, Initialen-Eingabe), kein Multiplayer |
| Hosting | Produktion und Staging mit eigenen Domains; vermutlich Cloudflare Workers (nicht ausdrücklich genannt) |
| Vorgehen | Erste Version aus einem einzigen KI-Prompt, danach rund 104 dokumentierte Iterationen („hundreds of shots“) |

---

## 2. Die Fehler des Originals und was der Plan daraus macht

| # | Fehler oder Problem im Original | Konsequenz für den Plan |
|---|---|---|
| 1 | Die Version aus einem Prompt war spielbar, aber weit vom Ziel entfernt. | Kein „Baue mir das Spiel“-Prompt. Stattdessen kleine, prüfbare Schritte mit Abnahmekriterien. |
| 2 | Die KI vermischte Engine, Leveldesign und Assets. Spätere Änderungen wurden dadurch langsam, mehrfaches Refactoring war nötig. | Trennung wird vom Compiler erzwungen: eigene Crates für Streckendaten, Simulation und Darstellung (Abschnitt 4). Dazu Regeln in einer `CLAUDE.md`. |
| 3 | Die KI konnte Streckendaten (Breite, Randradien, Höhe) nicht konsistent halten. Der Level-Editor kam erst nachträglich. | Strecken sind von Anfang an reine Daten mit Validierung. Der Editor kommt früh (Phase 3), nicht erst bei Strecke 5. |
| 4 | Das Fahrgefühl war am schwersten. Wer einen Abschnitt verbessert, verschlechtert einen anderen. | Physik zuerst und isoliert entwickeln. Testkurs mit allen Problemfällen, Tuning-Panel mit Live-Reglern, Parameter-Presets versioniert. |
| 5 | Landungen scheitern aus vielen Gründen, Trucks springen aus der Strecke. | Sprung- und Landehilfen (Luftsteuerung, Ausrichtung zur Landung, unsichtbare Begrenzungswände) einplanen. Debug-Visualisierung der Kollisionsgeometrie. |
| 6 | Trucks kippen um, Gegner hängen in einer Reset-Schleife fest. | Recovery-System (Erkennung von Umkippen, Feststecken oder Verlassen der Strecke, dann Reset am letzten Checkpoint) als eigene Komponente mit Tests. |
| 7 | Checkpoints, Abkürzungen und Reset-Positionen waren Designfragen, die nur Playtesting klären konnte. | Ein Debug-Overlay zeigt Checkpoints, Reset-Punkte und Fortschritt. Playtests sind fester Teil jeder Phase. |
| 8 | Wiederholte Streckenabfragen kosteten Leistung. | Fortschrittsberechnung nur lokal (Suche nur um das letzte Segment), Geometrie cachen. |
| 9 | Prozedural erzeugte Sounds waren „pretty awful“, KI-Soundeffekte unbrauchbar. | Soundeffekte von Anfang an kaufen oder aus CC0-Quellen nehmen. Nur der Motorsound wird zur Laufzeit moduliert (Pitch/Mix). |
| 10 | UI-Varianten von der KI coden zu lassen war langsam. | Zuerst ein Bild mit mehreren Varianten nebeneinander (ein Mockup), danach eine Variante umsetzen. Design-Tokens zentral halten. |
| 11 | Mobil „not great“: präzise Steuerung passt nicht zur Draufsicht. | Entschieden: nur Desktop-Browser mit Tastatur und Gamepad, kein Mobil. |
| 12 | Grafik-Qualitätsschalter wieder entfernt, Beta-Fahrmodus verworfen, viele Umbenennungen. | Wenige Optionen. Interne IDs von Anzeigenamen trennen, dann kosten Umbenennungen nichts. |
| 13 | Bestenlisten-Versionierung musste nachträglich an Rundenzahl und Layout gekoppelt werden. | Bestenlisten-Schlüssel = Hash aus Streckendaten, Rundenzahl und Fahrmodus. |
| 14 | Unfertige Inhalte wurden versteckt statt gelöscht. | Feature-Flags von Anfang an, je Strecke ein `status: draft/hidden/live`. |

---

## 3. Technik-Stack

### 3.1 Festgelegt

- **Sprache:** Rust (stable), Ziel `wasm32-unknown-unknown`
- **Physik:** `rapier3d` direkt (nicht über einen Engine-Wrapper), damit die Simulation unabhängig von der Darstellung bleibt. Basis für das Fahrzeug ist `rapier3d::control::DynamicRayCastVehicleController`, das Arcade-Verhalten kommt aus eigenen Zusatzkräften.
- **Mathe:** `glam` bzw. `nalgebra` (Rapier nutzt nalgebra; an der Crate-Grenze sauber konvertieren)

### 3.2 Darstellung: Bevy (entschieden)

Rust plus WASM legt den Renderer noch nicht fest. Die Wahl hat großen Einfluss auf den Aufwand:

| Option | Vorteile | Nachteile | Urteil |
|---|---|---|---|
| **Bevy** (ECS-Engine, rendert über wgpu) | glTF-Loader, PBR, Schatten, Input inkl. Gamepad, Audio, UI, Gizmos, Asset-System fertig. Läuft nativ **und** im Browser (WebGL2 oder WebGPU). Plugin-System erzwingt Struktur. | Größere WASM-Datei, lange Compile-Zeiten, die API ändert sich zwischen Versionen (KI kennt oft ältere APIs) | **Gewählt** |
| Eigener Renderer auf `wgpu` (wie das Original) | Volle Kontrolle, kleinere Binärdatei | Loader, Materialien, Schatten, Text, UI, Input, Audio selbst bauen: Wochen an Infrastruktur, bevor ein Truck fährt | Nur wenn Grafikprogrammierung ein Lernziel ist |
| `three-d` / `macroquad` | Schlanker | Deutlich kleineres Ökosystem, weniger glTF- und Editor-Werkzeuge | Nicht empfohlen |

Großer Vorteil von Bevy: **Entwicklung nativ auf dem Desktop** (schneller Start, echte Debugger), Auslieferung als WASM. Beides nutzt denselben Code.

### 3.3 Weitere Bausteine

| Zweck | Crate / Werkzeug |
|---|---|
| WASM-Build und Dev-Server | `trunk` (inkl. `wasm-bindgen`, `wasm-opt`) |
| Tuning-Panel, Level-Editor, Inspektor | `bevy_egui`, `bevy-inspector-egui` (nur im Feature `dev`) |
| Audio mit Pitch-Steuerung | `bevy_kira_audio` (Wiedergabegeschwindigkeit und Crossfade für Motorsound) |
| Daten (Strecken, Fahrzeuge) | `serde` + JSON, eigene `validate()`-Funktionen |
| Logik-Tests | `cargo test` (Simulation headless) |
| Browser-Smoke-Test | Playwright mit Headless-Chromium (WebGL2) |
| Lokale Speicherung (Bestzeiten, Einstellungen) | `bevy_pkv` (im Browser `localStorage`, nativ Datei) oder eigener kleiner Wrapper über `web-sys` |
| Optional: Determinismus | Rapier-Feature `enhanced-determinism` (gleiche Ergebnisse auf allen Plattformen; nützlich für Ghost-Replays und reproduzierbare Tests) |
| Blender | Trucks, Requisiten, Gelände-Details; Export als glTF/GLB |

**Ziel-Grafik-API:** WebGL2 (läuft praktisch überall). Das Original setzte nur auf WebGPU, was je nach Browser Nutzer ausschließt. Folge für die Grafik: keine Compute-Shader, Bevy-Features, die WebGPU voraussetzen, bleiben aus. Für einen stilisierten Low-Poly-Look ist das keine Einschränkung.

---

## 4. Architektur: Cargo-Workspace (Trennung durch den Compiler)

```
trucks/
  Cargo.toml              ← Workspace, Versionen zentral gepinnt
  CLAUDE.md               ← Architekturregeln, Konventionen, gepinnte Bevy-Version
  PLAN.md
  crates/
    track/                ← reine Daten: Spline, Streckenschema, Validierung,
                            Mesh-Erzeugung als Vertex-Listen (ohne Bevy, ohne Rapier)
    sim/                  ← Simulation: Rapier-Welt, Fahrzeugphysik, Arcade-Kräfte,
                            Rennen, Runden, Checkpoints, Recovery, KI-Fahrer
                            (hängt nur von track + rapier3d ab, KEIN Bevy)
    game/                 ← Bevy-App: Rendering, Kamera, Input, Audio, HUD, Menüs;
                            synchronisiert Transformationen aus sim, interpoliert
                            Feature "dev": Editor, Tuning-Panel, Debug-Overlay
  content/
    tracks/*.json
    vehicles/*.json
    models/*.glb
    audio/...
  blender/                ← .blend-Quellen + Python-Exportskripte
  web/                    ← index.html, Trunk.toml, Lade-Bildschirm
  e2e/                    ← Playwright-Smoke-Test
```

**Harte Regeln (kommen in die `CLAUDE.md`):**

1. `track` und `sim` hängen **nicht** von Bevy ab. Ein falscher Import ist ein Compile-Fehler. Das ist die Antwort auf Fehler #2 des Originals.
2. `sim` läuft vollständig headless: `cargo test` fährt ganze Rennen ohne Fenster.
3. Fester Physik-Takt von 60 Hz (`sim::step(dt = 1/60)`), Bevy ruft ihn in `FixedUpdate` auf, die Darstellung interpoliert.
4. Keine Zahlen für Strecken im Code. Alles Streckenbezogene steht in JSON.
5. Jede Strecke und jedes Fahrzeug hat eine stabile `id` und einen separaten `display_name`.
6. Die Bevy-Version ist gepinnt und in der `CLAUDE.md` vermerkt, mit Link auf die passenden Docs. Ein Upgrade ist ein eigener, geplanter Schritt.

---

## 5. Phasenplan

### Phase 0: Konzept und Spec (kein Code)

- Ein Game-Design-Dokument von 1–2 Seiten: Rennformat (Runden, Anzahl Gegner, z. B. 3 Runden, 4 Trucks), Steuerungsbelegung für Tastatur und Gamepad, Fahrmodi, Nitro, Pickups, Hindernisse. Gesetzt: Draufsicht, Desktop-Browser, lokale Bestenliste.
- Draufsicht genauer festlegen: Kamerawinkel (senkrecht oder leicht geneigt, z. B. 60–75°), ob die Kamera mitdreht (empfohlen: nicht, Norden bleibt oben, wie bei klassischen Arcade-Racern) und ob die ganze Strecke sichtbar ist oder die Kamera folgt. Daraus ergibt sich die sinnvolle Streckengröße.
- Scope für ein MVP: **1 Truck, 1 Strecke, 3 KI-Gegner, Runden und Ergebnis, lokale Bestzeit.** Alles andere kommt danach.
- Ein Moodboard für den eigenen Look (Farbpalette, Low-Poly vs. stilisiert).
- **Abnahme:** Das Dokument ist eindeutig genug, dass jede Phase daraus prüfbare Aufgaben ableiten kann.

### Phase 1: Projekt-Skelett und Toolchain

- Workspace mit den Crates `track`, `sim`, `game` anlegen, Abhängigkeiten pinnen, `CLAUDE.md` schreiben.
- Toolchain: `rustup target add wasm32-unknown-unknown`, `trunk`, schneller Linker (`mold` bzw. `lld`) und Bevy-Feature `dynamic_linking` nur für native Dev-Builds, Profil `release` mit `opt-level = "z"`/`"s"`, `lto`, `wasm-opt`.
- Game-Loop: Bevy `FixedUpdate` mit 60 Hz ruft `sim::step` auf. Input-Abstraktion (Aktionen statt Tasten: `throttle`, `steer`, `nitro`), Gamepad.
- Debug-Overlay (FPS, Collider als Gizmos ein/aus) im Feature `dev`.
- Tests: `cargo test` für `sim`, Playwright-Smoke-Test (WASM lädt, Canvas rendert, keine Konsolenfehler, Screenshot).
- **Messen:** Größe der WASM-Datei nach `wasm-opt` und Brotli, Ladezeit. Daraus ein Budget festlegen.
- **Abnahme:** Ein Würfel fällt in `sim` auf eine Ebene, `game` zeigt ihn nativ und im Browser, die Kamera folgt, alle Tests sind grün.

**Ergebnis Phase 1 (16.12.2026)**

| Punkt | Stand |
|---|---|
| Workspace | `track`, `sim`, `game`; Rust 1.97.1, Bevy 0.20.1, Rapier 0.36.1 gepinnt |
| Simulation | Testszene mit Boden, 6 Hindernissen und Testkörper in Truck-Größe; 6 headless Tests grün (Fallen/Ruhen, Gas, Lenkrichtung, Determinismus, Reset, Körperliste) |
| Darstellung | Draufsicht-Kamera nach GDD (65°, Vorausschau, Zoom nach Tempo), interpolierte Darstellung bei festem 60-Hz-Takt, Tastatur und Gamepad, Tacho |
| Schrift | Fira Sans SemiBold (OFL), auf Latin-1 reduziert (55 KB), ersetzt Bevys Schrift ohne Umlaute |
| Dev-Werkzeuge | Feature `dev`: FPS-Anzeige, Collider-Gizmos (F1) |
| Browser-Test | `e2e/smoke.mjs`: Release-Build lädt in Headless-Chromium (WebGL2), fährt, keine Konsolenfehler |
| **Downloadgröße** | WASM 22,9 MB roh, **5,24 MB Brotli** (7,5 MB gzip), JS 0,01 MB. Größter Anteil: Code 18,2 MB, Daten 4,4 MB |
| **Budget** | **6,0 MB Brotli** für WASM + JS, geprüft mit `e2e/size-check.mjs`. Ziel nach Phase 9: unter 4 MB (Kandidaten: ungenutzte Bevy-Features wie Picking, Animation, Morph-Targets, SMAA- und Tonemapping-LUTs) |
| Offen | Nativer Start noch nicht getestet (im Cloud-Container fehlt `libudev`), auf dem eigenen Rechner mit `cargo run -p game --features dev` prüfen. Fahrverhalten und Bildrate sind im Test-Browser ohne GPU (ca. 5 FPS) nicht beurteilbar |

### Phase 2: Fahrphysik-Prototyp (größtes Risiko zuerst)

- Raycast-Fahrzeug auf Basis des Rapier-Controllers: 4 Rad-Raycasts, Federung (Federrate, Dämpfung), seitliche Reibung, Antriebskraft.
- Arcade-Schicht über der Physik:
  - Lenkung abhängig von der Geschwindigkeit, Driften durch reduzierten Seitengrip
  - Anpresskraft, Anti-Roll, Schwerpunkt tief und virtuell
  - Luftsteuerung und automatische Ausrichtung zur Landung
  - Kräfte entlang der Straßennormale statt Weltachse (Hangfahrten; im Original ein Problem)
- **Testkurs** mit allen Problemfällen: Rampe, Senke, Steilkurve, Sprung über Lücke, Wand, Hang.
- Tuning-Panel (egui) mit Live-Reglern. Presets als JSON speichern und in Git versionieren. Hot-Reload der Fahrzeug-JSON über Bevys Asset-System.
- Headless-Tests für Grenzfälle: Truck fällt bei Höchstgeschwindigkeit nicht durch Boden oder Wand (CCD in Rapier aktivieren), landet nach Standardsprung auf den Rädern.
- Kamera-Prototyp Draufsicht: feste Ausrichtung, Vorausschau in Fahrtrichtung, Auto-Zoom nach Geschwindigkeit. Bei mehreren Trucks optional „alle im Bild“ (das Original nutzte eine Auto-Fit-Kamera).
- Steuerung für die Draufsicht testen: relativ zum Truck (links/rechts dreht) als Standard. Prüfen, ob eine bildschirmbezogene Variante (Stick-Richtung = Fahrrichtung) für Gamepad besser funktioniert.
- Bei Draufsicht zählt Höhe optisch wenig: Sprünge und Rampen brauchen Schatten unter dem Truck und eine leichte Vergrößerung in der Luft, sonst sind sie nicht lesbar.
- **Abnahme:** Fühlt sich auf dem Testkurs 10 Minuten lang gut an, nativ und im Browser gleich.
- ⚠️ Diese Phase ist die längste. Im Original zog sich das Tuning durch das ganze Projekt. Lieber hier Zeit investieren als später alles neu justieren. Tuning nativ, regelmäßig im Browser gegenprüfen.

**Stand Phase 2 (17.12.2026): technisch umgesetzt, Fahrgefühl-Abnahme durch den Menschen offen**

| Punkt | Stand |
|---|---|
| Fahrzeugmodell | Eigenes Raycast-Fahrzeug statt Rapiers `DynamicRayCastVehicleController` (volle Kontrolle über die Arcade-Schicht): Feder/Dämpfer je Rad, Seitengrip mit Reibungsgrenze, Antrieb/Bremse nach Radlast verteilt, Kräfte in der Bodenebene, Lenkwinkel begrenzt über maximale Querbeschleunigung, schnelles Rückstellen, Gierstabilisierung (aus bei Handbremse), Handbremse, Anpresskraft, Anti-Roll, Luftsteuerung mit Selbstaufrichtung, Nitro (3 Ladungen, Neustart füllt auf) |
| Untergründe | Schotter, Asphalt, Schlamm, Gras mit Grip- und Tempofaktor (GDD, Abschnitt 4) |
| Parameter | `content/vehicles/pickup.json`, Panel-Export per „JSON kopieren“ |
| Testkurs | Asphalt-Gerade mit Haarnadel-Pfosten, kleine und große Rampe, Sprung über 12-m-Lücke, Steilkurven-Ring, Hang, Wände 90°/30°, Schlamm- und Grasfeld |
| Messwerte | 108 km/h, 0 auf 97 km/h (90 %) in 3,1 s, Bremsweg aus 108 km/h 23,5 m, Lenkantwort je Tempo (`cargo run -p sim --release --example fahrwerte`) |
| Tests | 18 headless Fahrtests: Ruhelage, Höchsttempo, Beschleunigung, Bremsweg, Nitro, Wendekreis, Handbremse, Lenkrichtung, kurzer Lenktipp, volle Lenkung bei Tempo ohne Dreher, Wand ohne Durchtunneln, Rampensprung, Lückensprung, Schlamm, Reset, Determinismus, Parameterwechsel |
| Darstellung | Räder mit Federweg, Lenkwinkel und Drehung, Bodenschatten, +15 % in der Luft, Nitro-Anzeige |
| Dev-Werkzeuge | F1: Collider, Rad-Strahlen, Radlasten. F2: Tuning-Panel mit Telemetrie |
| Abweichung | Kein Hot-Reload der JSON-Datei: Das Panel ersetzt ihn (Live-Regler, „Aus Datei laden“, „JSON kopieren“) |
| Erster Fahrtest (19.12.2026) | Befund „reagiert zu feinfühlig“. Gemessen: 0,1-s-Tipp änderte den Kurs um 6,5°, volle Lenkung ab 72 km/h führte zum Dreher (Heck rutschte 16 m/s). Neu: Einlenken 90 °/s, Zurückstellen 240 °/s, Lenkwinkelgrenze aus 9 m/s² Querbeschleunigung, Gierstabilisierung 6/s. Danach: Tipp 1,0–1,3°, volle Lenkung ca. 0,93 g bei 1,5 m/s Heckrutschen |
| Offen | Fahrgefühl-Abnahme (10 min Testkurs) mit der neuen Lenkung. Getestet wird über den Test-Link (siehe README), kein eigener Rechner nötig. Bildschirmbezogene Lenkung noch nicht gebaut, erst nach dem ersten Fahrtest entscheiden |

### Phase 3: Streckenformat und Level-Editor (früh, siehe Fehler #3)

- **Datenmodell (Crate `track`):** Spline-Mittellinie aus Kontrollpunkten. Je Punkt: Breite, Höhe, Querneigung, Randtyp (Wand, Reifenstapel, offen), Oberfläche (Asphalt, Dreck, Schlamm: beeinflusst den Grip).
- Daraus erzeugt `track` Vertex-Listen für Straße, Ränder und Kollision, außerdem Checkpoint-Tore, Reset-Positionen und die KI-Ideallinie. `sim` baut daraus Rapier-Collider (Trimesh/Heightfield), `game` baut Bevy-Meshes.
- Gelände: Heightmap als Rapier-`HeightField`. Die Straße wird in das Gelände eingeschnitten (Terrain an der Straße abflachen).
- **Editor im Spiel** (Feature `dev`, egui): Punkte ziehen, Breite und Höhe per Regler, Objekte platzieren, sofort testfahren, Speichern als JSON (nativ direkt ins `content/`).
- **Blender-Variante als Ergänzung:** Kurve in Blender zeichnen, ein Python-Exportskript schreibt die Kontrollpunkte in das JSON. Gut für die Grobform, Feinschliff im Spiel-Editor.
- Validierung: `track::validate()` (Breite > Mindestbreite, Checkpoints in Reihenfolge, Start/Ziel vorhanden) läuft als `cargo test` über jede Datei in `content/tracks/`.
- **Abnahme:** Eine neue Strecke entsteht in unter 30 Minuten, ohne Code anzufassen.

**Stand Phase 3 (19.12.2026): technisch umgesetzt, Abnahme (neue Strecke in < 30 min) durch den Menschen offen**

| Punkt | Stand |
|---|---|
| Format | `content/tracks/<id>.json`: Kontrollpunkte mit Breite, Höhe, Querneigung, Untergrund, Rand links/rechts; Objekte (Rampe, Block, Untergrund-Fläche, Graben) in Streckenkoordinaten (s, Versatz); Geländeparameter. Unbekannte Felder werden abgelehnt |
| Geometrie | Geschlossene Catmull-Rom-Mittellinie (zentripetal), alle 2 m abgetastet. Fahrbahn als Trimesh je Untergrund, Ränder als Quader, Gelände als Höhenraster mit eingeschnittener Straße, Schulter und Kraterrand. Tore alle ca. 40 m, Respawn-Punkte alle ca. 10 m, Startaufstellung |
| Validierung | `track::validate()`: Breite 8–30 m, Neigung ≤ 30°, Steigung ≤ 35 %, Kurvenradius ≥ halbe Breite + 1 m, Mindestabstand nicht benachbarter Abschnitte, Objekte innerhalb der Fahrbahn, Rastergröße. Test über alle Dateien in `content/tracks/` |
| Erste Strecke | „Steinbruch“ (`steinbruch`): 751 m, Start-Gerade auf Beton, Haarnadel, Steilkurve, Felsblock, Rampe über Graben, Schikane mit Reifenstapeln, Schlammfeld, Kuppe. Autopilot-Testrunde 51 s ohne Streckenverlassen |
| Simulation | Strecke als Szene: Höhenraster als Rapier-`HeightField`, Fahrbahn als Trimesh, Respawn am letzten Punkt hinter dem Truck. 4 Tests (Startaufstellung, Untergründe, Reset, Autopilot-Runde) |
| Editor (F3, `dev`) | Draufsicht, Punkte ziehen, Shift+Klick fügt ein, Entf löscht, Regler je Punkt, Objekte und Gelände, Live-Prüfung, Neuaufbau 0,35 s nach der letzten Änderung, Testfahren mit F3, JSON kopieren/einfügen, nativ „Speichern“ nach `content/tracks/` |
| Blender | `tools/blender/export_track.py`: geschlossene Kurve → JSON (Radius = Breite, Tilt = Neigung). Mangels Blender in der Cloud nur mit `--selbsttest` und einer exportierten Testkurve über `vorschau` geprüft, nicht in Blender selbst |
| Einbindung | `crates/track/build.rs` bindet jede Datei aus `content/tracks/` ein, F4 schaltet reihum durch alle Strecken und den Testkurs |
| Vorschau | `cargo run -p track --release --example vorschau -- <datei> <bild.svg>`: Bericht und Draufsicht als SVG |
| Abweichung | KI-Ideallinie noch nicht erzeugt (kommt mit Phase 5). Keine Checkpoint-Reihenfolge-Prüfung im Validator nötig: Tore entstehen automatisch in Reihenfolge entlang der Mittellinie. Im Browser speichert der Editor nicht in Dateien: JSON kopieren und als Datei ablegen |
| Größe | 5,28 MB Brotli von 6,0 MB Budget (Phase 2: 5,26 MB) |
| Offen | Abnahme durch den Menschen: neue Strecke in < 30 min. Fahrgefühl auf dem Steinbruch |

### Phase 4: Rennlogik (Crate `sim`)

- Fortschritt = Projektion auf die Spline, Suche nur um das letzte bekannte Segment (Performance-Lehre #8).
- Runden nur über Checkpoints in Reihenfolge (gegen Abkürzungs-Exploits). Erlaubte Abkürzungen ausdrücklich als Alternativ-Pfad modellieren.
- Recovery-System: Umkippen (Up-Vektor zu lange < Schwelle), Feststecken (Geschwindigkeit ≈ 0 bei Gas), außerhalb der Strecke, unter Wasser. Dann Reset auf den nächsten gültigen Spline-Punkt mit Ausrichtung, kurze Kollisionsimmunität, alte Kollisionsereignisse verwerfen (Lehre #6).
- Start-Countdown, Platzierung, Zielflagge, Ergebnis. Fertige Fahrzeuge fahren weiter, bis alle durch sind.
- **Abnahme:** 50 automatisierte Headless-Rennen (`cargo test --release`) mit KI-Fahrern ohne Reset-Schleifen.

### Phase 5: KI-Gegner (Crate `sim`)

- Folgen der Ideallinie (Pure-Pursuit-Lenkung auf einen Punkt voraus, Zielgeschwindigkeit aus Krümmung).
- Überholen: seitlicher Versatz der Linie, wenn ein Fahrzeug voraus ist. Nitro auf Geraden.
- Rubber-Banding moderat und parametrierbar. Schwierigkeitsstufen über Parameter.
- Gegner erzeugen dieselben Eingaben (`throttle`, `steer`, `nitro`) wie der Spieler und nutzen dieselbe Physik und dasselbe Recovery: keine Sonderregeln, die später auseinanderlaufen.
- **Abnahme:** KI-Rundenzeiten liegen in einem definierten Band um die eigene Bestzeit.

### Phase 6: Assets mit Blender

**Pipeline-Konventionen (früh festlegen, das spart viel Ärger):**

- Maßstab 1 Blender-Einheit = 1 m, Export-Einstellung „+Y Up“ (passt zu Bevy), Transformationen vor dem Export anwenden (Apply All Transforms).
- **Truck:** Karosserie und 4 Räder als separate Objekte, Rad-Ursprung exakt im Radmittelpunkt, Benennung `wheel_FL/FR/RL/RR`. `game` findet die Räder über die Node-Namen im glTF.
- Kollision **nicht** aus dem Render-Mesh: vereinfachte Collider (Box/Konvex) als eigene Objekte mit Suffix `_col`. Werden beim Laden als Rapier-Collider gelesen und nicht gerendert.
- Low-Poly-Budget: Truck 5.000–15.000 Dreiecke, Requisiten < 2.000. Ein Textur-Atlas oder Vertex Colors statt vieler Materialien.
- Lackierungen über Material-Farbparameter oder eine austauschbare Textur, nicht über mehrere Modelle.
- Texturen als KTX2 (von Bevy unterstützt). Mesh-Kompression nur, wenn der Bevy-Loader sie kann, sonst Brotli auf dem Server.
- Ein Export-Skript (`blender -b file.blend -P export.py`) sorgt für reproduzierbare Exporte, kein manuelles Klicken.
- **Reihenfolge:** zuerst Platzhalter-Boxen, echte Modelle erst, wenn das Fahrgefühl steht. Modelle beeinflussen die Physik nicht, die Collider schon.

### Phase 7: Audio

- Motorsound: 2–3 Loops (Leerlauf, mittel, hoch) mit Crossfade und Pitch nach Drehzahl über `bevy_kira_audio`. Das ist die einzige „prozedurale“ Komponente.
- Kollisionssound in der Lautstärke an die Aufprallstärke gekoppelt (Kontaktkräfte aus Rapier, hat im Original funktioniert).
- Soundeffekte: kaufen (z. B. Sonniss GDC-Bundles, kostenlos) oder CC0 (Freesound, Kenney). **Nicht** erzeugen (Lehre #9).
- Musik: lizenzfreie Bibliotheken oder KI-Musik. Die Lizenzbedingungen des jeweiligen Dienstes für eine kommerzielle Nutzung prüfen.
- Browser: Audio startet erst nach der ersten Nutzereingabe (Autoplay-Sperre), deshalb ein „Klick zum Start“-Bildschirm.
- Ein kleines „Sound-Labor“ im Feature `dev` zum Probehören und Pegeln (gab es im Original, war offenbar nützlich).

### Phase 8: UI und UX

- Ablauf: Titel → Streckenwahl → Truckwahl → Rennen → Ergebnis → Bestenliste.
- Umsetzung mit `bevy_ui`, damit es nativ und im Browser gleich aussieht. egui bleibt den Entwickler-Tools vorbehalten.
- Designprozess nach Lehre #10: zuerst Mockup-Bilder mit mehreren Varianten nebeneinander, dann eine umsetzen. Design-Tokens (Farben, Schriften, Abstände) zentral als Konstanten bzw. Ressource.
- HUD: Platz, Runde, Zeit, Nitro, Minimap (aus der Spline generiert, gratis).
- Kein Mobil-Support. Auf Touch-Geräten einen Hinweis „Bitte am Desktop mit Tastatur oder Gamepad spielen“ zeigen, statt ein halb funktionierendes Spiel.

### Phase 9: Performance und Ladezeit

- Budget: 60 FPS auf einem mittleren Laptop mit integrierter GPU im Browser. Download-Budget aus der Messung in Phase 1.
- WASM-Größe: nur benötigte Bevy-Features aktivieren (`default-features = false`), `opt-level = "z"`, `lto`, `codegen-units = 1`, `wasm-opt -Oz`, Brotli. Regelmäßig messen, als CI-Prüfung mit Grenzwert.
- Rendering: Instancing bzw. automatisches Batching für Bäume und Felsen, zusammengeführte statische Geometrie, Frustum-Culling, Szenerie pro Strecke bei Bedarf laden, feste Renderauflösung statt Qualitätsschalter.
- Simulation: Rapier-Profiling, Broadphase klein halten, Gelände als HeightField statt Trimesh.
- Lade-Bildschirm in `web/index.html` mit Fortschritt, solange WASM und Assets laden.

### Phase 10: Lokale Bestenliste

- Speicherung im Browser (`localStorage` über `bevy_pkv`), nativ als Datei. Kein Server, keine Kosten, kein Datenschutzaufwand für Spielerdaten.
- Je Strecke und Modus die Top 10 mit Initialen (Arcade-Stil), Datum, Gesamt- und beste Rundenzeit.
- Schlüssel = `boardKey` = Hash(Streckendaten + Runden + Modus) (Lehre #13). Wird die Strecke geändert, beginnt automatisch eine neue Liste, alte Zeiten bleiben unter dem alten Schlüssel erhalten.
- Gespeichertes Format mit Versionsnummer und Migration, damit ein Update keine Bestzeiten löscht.
- Optional: Ghost der eigenen Bestrunde (Eingabesequenz speichern und abspielen). Setzt deterministische Simulation voraus und ist mit `sim` ohne Grafik gut machbar.
- Hinweis im Spiel: Bestzeiten liegen nur in diesem Browser. Optional Export/Import als Datei.
- Online-Bestenliste ist bewusst gestrichen. Falls später gewünscht: `boardKey` und Datenformat sind schon so angelegt, dass ein Server sie übernehmen kann.

### Phase 11: Deployment und Playtesting

- Rein statisches Hosting reicht, da es kein Backend gibt (z. B. GitHub Pages, Cloudflare Pages oder Netlify). Staging und Produktion als zwei Ziele.
- GitHub Actions: `cargo test`, `trunk build --release`, Größenprüfung, Playwright, Deploy.
- Richtige MIME-Typen (`application/wasm`) und Kompression auf dem Server prüfen. Security-Header (CSP inkl. `wasm-unsafe-eval`).
- Impressum, falls die Seite öffentlich in Deutschland betrieben wird.
- SEO- und Social-Metadaten (Vorschaubild).
- Playtests mit 3–5 Personen: Beobachten statt Fragen. Wo sterben sie, wo verfahren sie sich, wo springen sie aus der Strecke?

### Phase 12: Content-Ausbau

- Weitere Strecken nur noch über Editor und Blender. Wenn eine neue Strecke Code-Änderungen braucht, ist das ein Warnsignal für die Architektur.
- Neue Mechaniken (bewegliche Hindernisse, Ölflecken, Wasser, Sprungschanzen) als wiederverwendbare „Streckenobjekte“ mit Parametern in `track` und Verhalten in `sim`.
- Meisterschaftsmodus erst ganz am Ende. Im Original wurde er wieder standardmäßig deaktiviert.

---

## 6. Arbeitsweise mit Claude

| Regel | Warum |
|---|---|
| Ein Schritt = eine überprüfbare Änderung mit eigenem Commit | Rückrollen möglich, die KI verliert nicht den Kontext |
| Vor jeder Phase einen Plan im Plan-Modus, dann umsetzen | Verhindert „vibe-coded architecture“ (Lehre #2) |
| `CLAUDE.md` mit Architekturregeln, Crate-Zuständigkeiten, Konventionen und gepinnter Bevy-Version pflegen | Die KI findet den richtigen Kontext schneller und nutzt keine veralteten APIs |
| Nach jedem Schritt: `cargo clippy`, `cargo test`, Playwright-Screenshot | Fehler und visuelle Regressionen früh sehen |
| Fahrgefühl beurteilt der Mensch, nicht die KI | Feel ist nicht automatisierbar. Die KI liefert Regler, der Mensch justiert. |
| Native Builds lokal zum Fahren, Browser-Build regelmäßig gegenprüfen | In der Cloud-Session gibt es kein Fenster, dort laufen nur Tests und der Browser-Smoke-Test |
| Refactoring ist ein geplanter Schritt alle 3–4 Features | Statt nachträglicher Großumbauten |

---

## 7. Typische Fallen (Checkliste)

- ❌ Physik an die Framerate koppeln, dadurch unterschiedliches Fahrverhalten je nach PC
- ❌ Render-Mesh als Kollisions-Mesh: langsam, Trucks bleiben an Details hängen
- ❌ Streckenwerte im Code verstreut
- ❌ Echte Modelle vor fertigem Fahrgefühl
- ❌ Viele Grafik- und Fahrmodus-Optionen. Jede Option verdoppelt den Test- und Tuning-Aufwand.
- ❌ Bestenliste ohne Versionierung
- ❌ Mobil doch „nebenbei“ mitmachen wollen (ist ausdrücklich gestrichen)
- ❌ Bevy-Version „nebenbei“ hochziehen: jedes Upgrade bricht APIs
- ❌ Alle Bevy-Default-Features aktiv lassen: unnötig große WASM-Datei
- ❌ Nur nativ testen: WASM hat andere Grenzen (Single-Thread, Audio-Autoplay, Speicher, Grafik-API)
- ❌ Gleitkomma-Determinismus voraussetzen, ohne ihn zu testen (wichtig für Ghost-Replays)

---

## 8. Entscheidungen

Alle Grundsatzentscheidungen sind getroffen (Tabelle oben). Die Details der Draufsicht (Winkel, mitdrehende Kamera ja/nein) und das Rennformat werden in Phase 0 festgelegt.
