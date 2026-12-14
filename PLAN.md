# Plan: Arcade-Truck-Rennspiel im Browser

Vorbild: <https://supertruckrally.com/building-super-truck-rally>. Ziel ist ein **eigenes** Spiel im selben Genre: Arcade-Offroad-Rennen mit Kamera von schräg oben, KI-Gegnern und Bestenlisten. Name, Strecken und Look des Originals werden nicht nachgebaut.

Status: Planungsphase, noch nichts umgesetzt.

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
| 2 | Die KI vermischte Engine, Leveldesign und Assets. Spätere Änderungen wurden dadurch langsam, mehrfaches Refactoring war nötig. | Die Architektur wird vor dem ersten Feature festgelegt (Engine / Spiel-Logik / Content-Daten) und in einer `CLAUDE.md` als Regel festgeschrieben. |
| 3 | Die KI konnte Streckendaten (Breite, Randradien, Höhe) nicht konsistent halten. Der Level-Editor kam erst nachträglich. | Strecken sind von Anfang an reine Daten mit Schema-Validierung. Der Editor kommt früh (Phase 3), nicht erst bei Strecke 5. |
| 4 | Das Fahrgefühl war am schwersten. Wer einen Abschnitt verbessert, verschlechtert einen anderen. | Physik zuerst und isoliert entwickeln. Testkurs mit allen Problemfällen, Tuning-Panel mit Live-Reglern, Parameter-Presets versioniert. |
| 5 | Landungen scheitern aus vielen Gründen, Trucks springen aus der Strecke. | Sprung- und Landehilfen (Luftsteuerung, Ausrichtung zur Landung, unsichtbare Begrenzungswände) einplanen. Debug-Visualisierung der Kollisionsgeometrie. |
| 6 | Trucks kippen um, Gegner hängen in einer Reset-Schleife fest. | Recovery-System (Erkennung von Umkippen, Feststecken oder Verlassen der Strecke, dann Reset am letzten Checkpoint) als eigene Komponente mit Tests. |
| 7 | Checkpoints, Abkürzungen und Reset-Positionen waren Designfragen, die nur Playtesting klären konnte. | Ein Debug-Overlay zeigt Checkpoints, Reset-Punkte und Fortschritt. Playtests sind fester Teil jeder Phase. |
| 8 | Wiederholte Streckenabfragen kosteten Leistung. | Fortschrittsberechnung nur lokal (Suche nur um das letzte Segment), Geometrie cachen. |
| 9 | Prozedural erzeugte Sounds waren „pretty awful“, KI-Soundeffekte unbrauchbar. | Soundeffekte von Anfang an kaufen oder aus CC0-Quellen nehmen. Nur der Motorsound wird zur Laufzeit moduliert (Pitch/Mix). |
| 10 | UI-Varianten von der KI coden zu lassen war langsam. | Zuerst ein Bild mit mehreren Varianten nebeneinander (ein Mockup), danach eine Variante umsetzen. Design-Tokens zentral halten. |
| 11 | Mobil „not great“: präzise Steuerung passt nicht zur Draufsicht. | Mobil früh entscheiden: Desktop/Gamepad zuerst, mobil ausdrücklich als „Bonus“. |
| 12 | Grafik-Qualitätsschalter wieder entfernt, Beta-Fahrmodus verworfen, viele Umbenennungen. | Wenige Optionen. Interne IDs von Anzeigenamen trennen, dann kosten Umbenennungen nichts. |
| 13 | Bestenlisten-Versionierung musste nachträglich an Rundenzahl und Layout gekoppelt werden. | Bestenlisten-Schlüssel = Hash aus Streckendaten, Rundenzahl und Fahrmodus. |
| 14 | Unfertige Inhalte wurden versteckt statt gelöscht. | Feature-Flags von Anfang an, je Strecke ein `status: draft/hidden/live`. |

---

## 3. Technik-Stack: Empfehlung

| Option | Vorteile | Nachteile | Urteil |
|---|---|---|---|
| **TypeScript + Three.js + Rapier (JS/WASM) + Vite** | Riesiges Ökosystem, Claude ist darin sehr sicher, schnelle Iteration ohne Compile-Zyklus, glTF-Import fertig, Three.js-Erfahrung schon im Repo (`giraffe/`) | Etwas weniger Performance als Rust | **Empfehlung** |
| Rust + WASM + WebGPU (wie das Original) | Maximale Kontrolle und Performance | Deutlich mehr Infrastruktur (Renderer, Asset-Loader, Build); WebGPU nicht überall verfügbar; langsamere Iteration | Nur wenn Rust ausdrücklich ein Lernziel ist |
| Godot 4 (Web-Export) | Editor, Physik und Szenen fertig | Web-Export schwer (große Downloads, Threading-Probleme), weniger gut per Code und KI steuerbar | Gute Alternative, wenn ein visueller Editor gewünscht ist |

**Konkret:**

- **Rendering:** Three.js (WebGL2, optional WebGPU-Renderer später)
- **Physik:** `@dimforge/rapier3d-compat` mit eigenem Raycast-Fahrzeug (Rapier bringt mit `DynamicRayCastVehicleController` eine Basis mit). Das Arcade-Verhalten kommt aus eigenen Zusatzkräften.
- **Daten-Schema:** `zod` für Strecken und Fahrzeugdaten
- **Debug-UI:** `lil-gui` oder `tweakpane` für Live-Regler
- **Audio:** Web Audio API (Howler.js optional)
- **Backend Bestenliste:** Cloudflare Workers + D1 (SQLite) oder ein eigener kleiner Node-Dienst im vorhandenen `backend/`
- **Tests:** Vitest (Logik), Playwright (Smoke-Test plus Screenshot im Headless-Chromium)
- **Blender:** Trucks, Requisiten, Gelände-Details; Export als glTF/GLB

---

## 4. Architektur (vor dem ersten Feature festlegen)

```
/game
  /src
    /engine        ← generisch, kennt KEIN Spiel: Loop, Renderer, Input, Audio, Physik-Wrapper, Asset-Loader
    /sim           ← Spiel-Logik ohne Rendering: Fahrzeugphysik, Rennen, Runden, Checkpoints, KI, Recovery
    /view          ← Darstellung: Kamera, Partikel, Fahrzeug-Mesh-Sync, HUD
    /ui            ← Menüs, Ergebnisse, Bestenliste
    /tools         ← Level-Editor, Tuning-Panel, Debug-Overlay (nur im Dev-Build)
  /content
    /tracks/*.json      ← Streckendaten (Schema-validiert)
    /vehicles/*.json    ← Fahrzeug-Parameter
    /models/*.glb       ← aus Blender
    /audio/...
  /blender              ← .blend-Quelldateien + Export-Skripte
/backend                ← Bestenlisten-API
```

**Harte Regeln (kommen in die `CLAUDE.md`):**

1. `engine/` importiert nie aus `sim/`, `view/` oder `content/`.
2. `sim/` kennt kein Three.js. Die Simulation läuft so auch headless, also testbar und für KI-Läufe nutzbar.
3. Fester Physik-Takt von 60 Hz, Rendering interpoliert (stabiles Fahrgefühl unabhängig von FPS, Grundlage für validierbare Zeiten).
4. Keine Zahlen für Strecken im Code. Alles Streckenbezogene steht in JSON.
5. Jede Strecke und jedes Fahrzeug hat eine stabile `id` und einen separaten `displayName`.

---

## 5. Phasenplan

### Phase 0: Konzept und Spec (kein Code)

- Ein Game-Design-Dokument von 1–2 Seiten: Kamera-Perspektive (Draufsicht oder Schräg-Verfolger), Rennformat (Runden, Anzahl Gegner, z. B. 3 Runden, 4 Trucks), Steuerung (Tastatur und Gamepad, mobil ja/nein), Fahrmodi, Nitro, Pickups, Hindernisse.
- Scope für ein MVP: **1 Truck, 1 Strecke, 3 KI-Gegner, Runden und Ergebnis, lokale Bestzeit.** Alles andere kommt danach.
- Ein Moodboard für den eigenen Look (Farbpalette, Low-Poly vs. stilisiert).
- **Abnahme:** Das Dokument ist eindeutig genug, dass jede Phase daraus prüfbare Aufgaben ableiten kann.

### Phase 1: Projekt-Skelett

- Vite und TypeScript einrichten, Ordnerstruktur wie oben, `CLAUDE.md` mit den Architekturregeln.
- Game-Loop mit festem Physik-Takt, Input-Abstraktion (Aktionen statt Tasten: `throttle`, `steer`, `nitro`), Gamepad-API.
- Debug-Overlay (FPS, Physik-Wireframe ein/aus) und `?debug=1`-Flag.
- Playwright-Smoke-Test: Seite lädt ohne Konsolenfehler, Screenshot.
- **Abnahme:** Ein Würfel fällt auf eine Ebene, die Kamera folgt, Tests sind grün.

### Phase 2: Fahrphysik-Prototyp (größtes Risiko zuerst)

- Raycast-Fahrzeug: 4 Rad-Raycasts, Federung (Federrate, Dämpfung), seitliche Reibung, Antriebskraft.
- Arcade-Schicht über der Physik:
  - Lenkung abhängig von der Geschwindigkeit, Driften durch reduzierten Seitengrip
  - Anpresskraft, Anti-Roll, Schwerpunkt tief und virtuell
  - Luftsteuerung und automatische Ausrichtung zur Landung
  - Kräfte entlang der Straßennormale statt Weltachse (Hangfahrten; im Original ein Problem)
- **Testkurs** mit allen Problemfällen: Rampe, Senke, Steilkurve, Sprung über Lücke, Wand, Hang.
- Tuning-Panel mit Live-Reglern. Presets als JSON speichern und in Git versionieren.
- Kamera-Prototyp (Draufsicht mit leichter Neigung, Vorausschau in Fahrtrichtung, Auto-Zoom).
- **Abnahme:** Fühlt sich auf dem Testkurs 10 Minuten lang gut an. Kein Durchfallen durch Boden oder Wände bei Höchstgeschwindigkeit (eventuell CCD aktivieren).
- ⚠️ Diese Phase ist die längste. Im Original zog sich das Tuning durch das ganze Projekt. Lieber hier Zeit investieren als später alles neu justieren.

### Phase 3: Streckenformat und Level-Editor (früh, siehe Fehler #3)

- **Datenmodell:** Spline-Mittellinie aus Kontrollpunkten. Je Punkt: Breite, Höhe, Querneigung, Randtyp (Wand, Reifenstapel, offen), Oberfläche (Asphalt, Dreck, Schlamm: beeinflusst den Grip).
- Daraus zur Laufzeit erzeugt: Straßen-Mesh, Kollisions-Mesh, Randbegrenzungen, Checkpoint-Tore, Reset-Positionen, KI-Ideallinie.
- Gelände: Heightmap, die Straße wird in das Gelände eingeschnitten (Terrain an der Straße abflachen).
- **Editor im Spiel** (`?editor=1`): Punkte ziehen, Breite und Höhe per Regler, Objekte platzieren, sofort testfahren, Export als JSON.
- **Blender-Variante als Ergänzung:** Kurve in Blender zeichnen, ein kleines Python-Exportskript schreibt die Kontrollpunkte in das JSON. Gut für die Grobform, Feinschliff im Spiel-Editor.
- Validierung: Schema-Check (Breite > Mindestbreite, Checkpoints in Reihenfolge, Start/Ziel vorhanden) als Vitest-Test für jede Strecken-Datei.
- **Abnahme:** Eine neue Strecke entsteht in unter 30 Minuten, ohne Code anzufassen.

### Phase 4: Rennlogik

- Fortschritt = Projektion auf die Spline, Suche nur um das letzte bekannte Segment (Performance-Lehre #8).
- Runden nur über Checkpoints in Reihenfolge (gegen Abkürzungs-Exploits). Erlaubte Abkürzungen ausdrücklich als Alternativ-Pfad modellieren.
- Recovery-System: Umkippen (Up-Vektor zu lange < Schwelle), Feststecken (Geschwindigkeit ≈ 0 bei Gas), außerhalb der Strecke, unter Wasser. Dann Reset auf den nächsten gültigen Spline-Punkt mit Ausrichtung, kurze Kollisionsimmunität, alte Kollisionseffekte unterdrücken (Lehre #6).
- Start-Countdown, Platzierung, Zielflagge, Ergebnisbildschirm. Fertige Fahrzeuge fahren weiter, bis alle durch sind.
- **Abnahme:** 50 automatisierte Headless-Rennen mit KI-Fahrern ohne Reset-Schleifen.

### Phase 5: KI-Gegner

- Folgen der Ideallinie (Pure-Pursuit-Lenkung auf einen Punkt voraus, Zielgeschwindigkeit aus Krümmung).
- Überholen: seitlicher Versatz der Linie, wenn ein Fahrzeug voraus ist. Nitro auf Geraden.
- Rubber-Banding moderat und parametrierbar. Schwierigkeitsstufen über Parameter.
- Gegner nutzen dieselbe Physik und dasselbe Recovery wie der Spieler: keine Sonderregeln, die später auseinanderlaufen.
- **Abnahme:** KI-Rundenzeiten liegen in einem definierten Band um die eigene Bestzeit.

### Phase 6: Assets mit Blender

**Pipeline-Konventionen (früh festlegen, das spart viel Ärger):**

- Maßstab 1 Blender-Einheit = 1 m, Export-Einstellung „+Y Up“, Transformationen vor dem Export anwenden (Apply All Transforms).
- **Truck:** Karosserie und 4 Räder als separate Objekte, Rad-Ursprung exakt im Radmittelpunkt, Benennung `wheel_FL/FR/RL/RR`. Daran erkennt der Code die Räder.
- Kollision **nicht** aus dem Render-Mesh: vereinfachte Collider (Box/Konvex) als eigene Objekte mit Suffix `_col`. Im Export unsichtbar, vom Loader als Physik-Collider gelesen.
- Low-Poly-Budget: Truck 5.000–15.000 Dreiecke, Requisiten < 2.000. Ein Textur-Atlas oder Vertex Colors statt vieler Materialien.
- Lackierungen über Material-Farbparameter oder eine austauschbare Textur, nicht über mehrere Modelle.
- Kompression: Meshopt oder Draco plus KTX2-Texturen (glTF-Transform als Build-Schritt).
- Ein Export-Skript (Blender-Python, per Kommandozeile `blender -b file.blend -P export.py`) sorgt für reproduzierbare Exporte, kein manuelles Klicken.
- **Reihenfolge:** zuerst Platzhalter-Boxen, echte Modelle erst, wenn das Fahrgefühl steht. Modelle beeinflussen die Physik nicht, die Collider schon.

### Phase 7: Audio

- Motorsound: 2–3 Loops (Leerlauf, mittel, hoch) mit Crossfade und Pitch nach Drehzahl. Das ist die einzige „prozedurale“ Komponente.
- Kollisionssound in der Lautstärke an die Aufprallstärke gekoppelt (hat im Original funktioniert).
- Soundeffekte: kaufen (z. B. Sonniss GDC-Bundles, kostenlos) oder CC0 (Freesound, Kenney). **Nicht** erzeugen (Lehre #9).
- Musik: lizenzfreie Bibliotheken oder KI-Musik. Die Lizenzbedingungen des jeweiligen Dienstes für eine kommerzielle Nutzung prüfen.
- Ein kleines „Sound-Labor“ im Debug-Modus zum Probehören und Pegeln (gab es im Original, war offenbar nützlich).

### Phase 8: UI und UX

- Ablauf: Titel → Streckenwahl → Truckwahl → Rennen → Ergebnis → Bestenliste.
- Designprozess nach Lehre #10: zuerst Mockup-Bilder mit mehreren Varianten nebeneinander, dann eine umsetzen. Design-Tokens (Farben, Schriften, Abstände) zentral in CSS-Variablen.
- HUD: Platz, Runde, Zeit, Nitro, Minimap (aus der Spline generiert, gratis).
- Mobil: zunächst nur „läuft, aber nicht optimiert“. Touch-Steuerung erst nach Release als eigenes Experiment.

### Phase 9: Performance

- Budget: 60 FPS auf einem mittleren Laptop mit integrierter GPU, Download für die erste Strecke < 10 MB.
- Maßnahmen: Instancing für Bäume und Felsen, zusammengeführte statische Geometrie, LOD oder Ausblenden außerhalb der Kamera, Szenerie pro Strecke bei Bedarf laden, eine feste Renderauflösung (begrenztes `devicePixelRatio`, z. B. max. 1,5) statt Qualitätsschalter.
- Profiling: Chrome Performance-Tab, `renderer.info` für Draw Calls. Ziel < 200 Draw Calls.

### Phase 10: Bestenliste und Backend

- API: `POST /runs` (Strecke, Modus, Zeit, Initialen, Spielversion), `GET /leaderboard/:boardKey`.
- `boardKey` = Hash(Streckendaten + Runden + Modus) (Lehre #13). Wird die Strecke geändert, entsteht automatisch eine neue Bestenliste.
- Grundschutz gegen Cheating: Plausibilitätsprüfung (Mindestzeit je Strecke, Checkpoint-Zeitstempel mitschicken), Rate-Limit pro IP. Optional später: Eingabe-Replay senden und serverseitig headless nachsimulieren (möglich dank fester Taktung und `sim/` ohne Rendering).
- Datenschutz (DSGVO): nur Initialen, keine Konten. IPs nicht dauerhaft speichern, Impressum und Datenschutzerklärung für den Betrieb in Deutschland.
- Security-Header (CSP usw.), Fehleranzeige bei fehlender Verbindung vor dem Rennen.

### Phase 11: Deployment und Playtesting

- Staging- und Produktionsumgebung (z. B. Cloudflare Pages/Workers), Deploy über GitHub Actions.
- SEO- und Social-Metadaten (Vorschaubild).
- Playtests mit 3–5 Personen: Beobachten statt Fragen. Wo sterben sie, wo verfahren sie sich, wo springen sie aus der Strecke?

### Phase 12: Content-Ausbau

- Weitere Strecken nur noch über Editor und Blender. Wenn eine neue Strecke Code-Änderungen braucht, ist das ein Warnsignal für die Architektur.
- Neue Mechaniken (bewegliche Hindernisse, Ölflecken, Wasser, Sprungschanzen) als wiederverwendbare „Streckenobjekte“ mit Parametern.
- Meisterschaftsmodus erst ganz am Ende. Im Original wurde er wieder standardmäßig deaktiviert.

---

## 6. Arbeitsweise mit Claude

| Regel | Warum |
|---|---|
| Ein Schritt = eine überprüfbare Änderung mit eigenem Commit | Rückrollen möglich, die KI verliert nicht den Kontext |
| Vor jeder Phase einen Plan im Plan-Modus, dann umsetzen | Verhindert „vibe-coded architecture“ (Lehre #2) |
| `CLAUDE.md` mit Architekturregeln, Ordner-Zuständigkeiten und Konventionen pflegen | Die KI findet den richtigen Kontext schneller |
| Nach jedem Schritt: Tests plus Playwright-Screenshot | Visuelle Regressionen früh sehen |
| Fahrgefühl beurteilt der Mensch, nicht die KI | Feel ist nicht automatisierbar. Die KI liefert Regler, der Mensch justiert. |
| Refactoring ist ein geplanter Schritt alle 3–4 Features | Statt nachträglicher Großumbauten |

---

## 7. Typische Fallen (Checkliste)

- ❌ Physik an die Framerate koppeln, dadurch unterschiedliches Fahrverhalten je nach PC
- ❌ Render-Mesh als Kollisions-Mesh: langsam, Trucks bleiben an Details hängen
- ❌ Streckenwerte im Code verstreut
- ❌ Echte Modelle vor fertigem Fahrgefühl
- ❌ Viele Grafik- und Fahrmodus-Optionen. Jede Option verdoppelt den Test- und Tuning-Aufwand.
- ❌ Bestenliste ohne Versionierung
- ❌ Mobil „nebenbei“ mitmachen wollen

---

## 8. Offene Entscheidungen

1. **Stack:** TypeScript + Three.js (Empfehlung) oder Rust/WASM wie das Original?
2. **Kamera:** klassische Draufsicht oder schräge Verfolgerkamera? Das beeinflusst Streckendesign und Mobil-Tauglichkeit stark.
3. **Plattform:** nur Desktop/Gamepad oder mobil als echtes Ziel?
4. **Bestenliste:** online mit Backend oder zunächst nur lokal?
5. **Repo:** als neuer Ordner `trucks/` in diesem Repo (neben `giraffe/` und `backend/`) oder als eigenes Repository?
