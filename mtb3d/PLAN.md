# Plan: Peer's Bike Simulator (`mtb3d/`)

Downhill im Bikepark aus der Ego-Perspektive: ein Trail, Sprünge und Schanzen, Fahren auf Zeit. Rust, WebAssembly, Bevy (WebGL2), Rapier. Eigenständiges Projekt, nicht zu verwechseln mit `mtb-trail/`.

**Status (27.12.2026):** Phase 0 ist von Marco abgenommen, Ergebnisse in Abschnitt 7. Phase 1 ist gebaut und nach Marcos Test mit Joy-Con für gut befunden („alles ist ok“). Phase 2 ist gebaut: Marco findet Flowtrail und Steilhang gut und die Bildrate auf dem Laptop in Ordnung. Der Blender-Umbau durch Marco ist zurückgestellt, weil Claude die Trails erzeugt. Phase 3 ist bis auf Marcos Urteil zu Licht und Himmel abgenommen. Phase 4 ist gebaut, es fehlen Marcos Testfahrt und die Messung auf dem Laptop. Aus Phase 5 sind Backflip, Stöße, Vibration, Staub und Ladebalken gebaut, das Urteil von Marco steht aus.

**Ideengeber** ist Descenders (Nintendo Switch), und zwar nur für das Fahrgefühl: schnell, verzeihend, flüssig, große Sprünge. Nicht übernommen werden Name, Strecken, Look, Fortschrittssystem und zufällig erzeugte Strecken.

## 1. Entscheidungen

| Thema | Entscheidung |
|---|---|
| Name | **Peer's Bike Simulator**. Interne Kennung und Ordner bleiben `mtb3d` |
| Kamera | **Ego.** Sichtbar sind Lenker, Hände und Vorderrad. Verfolgerkamera nur als Dev-Ansicht |
| Plattform | Desktop-Browser. **Tastatur ist die Hauptsteuerung** (Marcos Vorgabe). Gamepad wird unterstützt, mit Joy-Con getestet. Dazu iPad mit Controller als PWA vom Home-Bildschirm (Wunsch Marco, 28.12.2026). Kein Smartphone, keine Touch-Steuerung |
| Stack | Wie `trucks`: Rust 1.97.1, Bevy 0.20.1, Rapier 0.36.1, wasm-bindgen 0.2.130, Trunk, WebGL2 |
| Umfang | **Ein Trail, typische Fahrzeit ca. 5 Minuten**, Zeitfahren, Bestzeit lokal im Browser |
| Traillänge | ca. 3 km bei rund 10 m/s im Schnitt, ca. 330 m Höhenunterschied (11 % Gefälle im Mittel). Startwerte, das echte Durchschnittstempo steht nach Phase 1 fest |
| Physik | Ein Starrkörper, Raycast-Federung vorne und hinten, aktiv geregelte Schräglage |
| Inhalte | Gelände und Trailkurve aus Blender, Werte als JSON unter `content/` |
| Vorrang bei Konflikten | Fahrgefühl vor Bildrate vor Grafik. Geringer Aufwand vor Realismus |

**Bewusst nicht enthalten:** In-Game-Editor, Gegner, Tricksystem (außer dem Backflip, siehe Phase 5), Ragdoll, mehrere Bikes, Wetter, Tageszeiten, Online-Bestenliste, Grafikmenü. Das hält den Aufwand unter dem von `trucks` (6 statt 13 Phasen). Aufwendiger als dort sind die Grafik, denn `trucks` hat bisher weder Texturen noch Modelle, und der Trailbau: 3 km müssen abwechslungsreich sein. Das ist vor allem Arbeit in Blender.

## 2. Architektur

```
mtb3d/
  crates/track/     Schema, Validierung, Trailband und Schanzen als Vertex-Listen
  crates/sim/       Rapier-Welt, Bike, Sturz, Checkpoints, Zeit
  crates/game/      Bevy: Darstellung, Kamera, Eingabe, HUD, Ton; Feature `dev`
  content/          tracks/, bikes/, models/, textures/, audio/, LICENSES.md
  tools/blender/    Exportskripte
  web/  e2e/        Einstiegsseite, Smoke-Test, Größenprüfung
```

Regeln aus `trucks/CLAUDE.md`, in eine eigene `mtb3d/CLAUDE.md` übertragen:

1. `track` und `sim` hängen nie von Bevy ab. `sim` läuft headless unter `cargo test`.
2. Die API von `sim` nutzt einfache Typen, keine Rapier- oder Bevy-Typen.
3. `sim::step` rückt immer 1/60 s vor, die Darstellung interpoliert.
4. Keine Strecken- oder Bikewerte im Code. Ausnahme ist der Testhang als Test-Fixture.
5. Dev-Werkzeuge nur hinter dem Feature `dev`.
6. Code aus `trucks` wird kopiert, nie importiert.

| Aus `trucks` | Verwendung |
|---|---|
| Workspace, Trunk, Smoke-Test, Größenprüfung | kopieren, Pfade und Budget anpassen |
| `sim_bridge`, `input`, `hud`, `fonts`, `debug` | kopieren und kürzen |
| Tuning-Panel | Aufbau kopieren, Regler neu |
| Spline, Trailgeometrie, Validierung | kopieren, von geschlossener auf offene Kurve umbauen |
| Fahrzeugphysik | nur Federung, Reifengrip und Untergründe als Vorlage. Das Fahrgefühl von `trucks` ist noch nicht abgenommen |
| Strecken-Editor | entfällt |

## 3. Bike-Physik

Zwei Raycasts in einer Linie geben seitlich keinen Halt. Balance entsteht deshalb nicht von selbst, sondern wird geregelt.

| Baustein | Modell |
|---|---|
| Körper | Rad und Fahrer zusammen ca. 95 kg, Radstand ca. 1,25 m |
| Federung | Ein Strahl je Rad, Feder und Dämpfer, langer Federweg mit Endanschlag |
| Lenkung | Die Eingabe gibt eine Querbeschleunigung vor, daraus folgen Lenkwinkel und Soll-Schräglage. Begrenzt durch den Grip |
| Schräglage | Regler dreht den Körper zur Soll-Schräglage mit begrenztem Moment. Steilkurven stützen über die Bodennormale |
| Antrieb | Treten bis ca. 30 km/h, darüber nur Gefälle und Pumpen. Tempo begrenzt der Luftwiderstand |
| Bremse | Eine Taste, Verteilung vorne/hinten als Parameter. Überschlag nach vorne ist möglich, aber gedämpft |
| Pumpen, Springen | Taste halten = tief gehen, loslassen = abdrücken. Zusätzliche Kraft nur bei Bodenkontakt, daher bringt nur richtiges Timing Tempo |
| Luft | Begrenzte Kontrolle über Nick- und Gierwinkel, einstellbare Hilfe zur Ausrichtung an der Landung |
| Sturz | Aufprallgeschwindigkeit senkrecht zum Boden, Abweichung von der Soll-Schräglage oder Nickwinkel bei der Landung über dem Grenzwert |
| Reset | Kurze Abblendung, dann letzter Checkpoint mit passender Richtung und Anfangstempo |

**Bekannte Grenze:** Bei 16 m/s legt das Bike pro Takt 27 cm zurück. Einzelne Wurzeln sind deshalb Optik plus einstellbares Rütteln und keine Kollision. Reicht ein Strahl je Rad an Kanten nicht, kommen weitere Strahlen dazu.

### Steuerung (Vorschlag)

| Aktion | Tastatur | Gamepad |
|---|---|---|
| Lenken / in der Luft drehen | A, D | linker Stick waagerecht |
| Gewicht vor, zurück / Nicken in der Luft | Pfeil hoch, runter | linker Stick senkrecht |
| Treten | W | rechter Trigger |
| Bremsen | S | linker Trigger |
| Pumpen, Springen | Leertaste | A (Süd) |
| Letzter Checkpoint | R | Y (Nord) |

Tasten kennen nur an oder aus. Lenkung, Gewicht und Bremse werden deshalb in `sim` über einstellbare Anstiegs- und Rückstellzeiten geglättet, damit kurze Tipper kleine Korrekturen ergeben. Alle Abnahmen erfolgen mit Tastatur.

### Ego-Kamera

- Sitzt auf Kopfhöhe und folgt dem Bike gedämpft, nicht starr.
- Der Horizont übernimmt nur einen Teil der Schräglage (Start 40 %). Federstöße werden gefiltert.
- Blick leicht in Richtung des Trailverlaufs, in der Luft zur Landung.
- Sichtfeld ca. 80°, mit dem Tempo leicht größer.
- Kamerawackeln und Horizontanteil sind auch im fertigen Spiel einstellbar, auf null reduzierbar.

## 4. Gelände-Pipeline

| Teil | Format | Festlegung |
|---|---|---|
| Gelände | 16-Bit-PNG, Graustufen | 1 × 1,5 km, 2 m Raster (513 × 769, 0,3 MB). Größe und Raster stehen in der JSON-Datei. Der Trail führt in Kehren hinunter. Das grobe Raster reicht, weil das Trailband ein eigenes feines Mesh hat. 8 Bit reicht nicht: bei 330 m Höhenunterschied wären die Stufen rund 1,3 m hoch |
| Trail | JSON-Kurve | Position, Höhe, Breite, Querneigung, Untergrund. Offen vom Start bis zum Ziel |
| Trailband | aus der Kurve erzeugt | Eigenes, feineres Mesh mit Steilkurvenprofil. Das Gelände wird darunter abgesenkt, die Ränder werden angeglichen. In Stücke von ca. 50 m geteilt, damit nur Sichtbares gezeichnet wird |
| Schanzen | JSON-Objekte | Table, Double, Drop, Welle mit Länge, Höhe, Breite und Absprungradius. `track` erzeugt daraus Darstellung **und** Kollision. Grund: Eine Heightmap kann keine Überhänge und kaum scharfe Kanten |
| Masken | PNG, 8 Bit | Trailnähe, Fels, Wurzeln, Baumdichte |
| Bäume, Felsen | JSON | Position, Drehung, Größe, Modell. Aus der Dichtemaske mit festem Startwert verteilt, nur Einzelstücke von Hand. Kollision als Zylinder oder Kugel, nur nahe am Trail |

- In Blender entstehen Gelände, Kurve (Radius = Breite, Tilt = Querneigung) und Platzhalterobjekte für Schanzen und Bäume. Ein Aufruf exportiert alles.
- Das Add-on hat einen Selbsttest ohne Blender und einen Test in echtem Blender, geprüft mit 4.2 und 5.3 (Python-Modul `bpy`, nicht dauerhaft installiert). Anleitung: `tools/blender/README.md`.
- `track::validate()` prüft jede Datei: Gefälle, Kurvenradius, Mindestbreite, Schanzen auf dem Trail, Trail innerhalb des Geländes.
- Eine Sprungprüfung in `sim` fährt jede Schanze mit langsamem, normalem und schnellem Tempo an und meldet, wo das Bike landet.

## 5. Grafik: was WebGL2 hergibt

Geprüft am Quellcode von Bevy 0.20.1. „Nein“ heißt: von Bevy dort abgeschaltet oder auf eine Technik angewiesen, die unter WebGL2 fehlt.

| Thema | WebGL2 | Umsetzung oder Abstrich |
|---|---|---|
| PBR-Materialien | ja | Höchstens 16 Texturen je Shader, davon belegt Bevy selbst bis zu 10. Geländetexturen daher als Textur-Arrays |
| Himmel und Umgebungslicht aus HDRI | ja, vorberechnet | Umrechnung zur Laufzeit braucht Compute-Shader. Cubemaps werden offline erzeugt |
| Reflexionssonden | nein | Eine Umgebung für die ganze Szene |
| Sonnenschatten | **nur 1 Kaskade, 1 gerichtetes Licht** | Echtzeitschatten nur bis ca. 40–50 m, dahinter in Blender gebackene Schattenkarte |
| Umgebungsverdeckung (SSAO), Kontaktschatten | nein | Verdeckung in Texturen und Vertexfarben backen, dunkler Fleck unter dem Vorderrad |
| Entfernungsnebel | ja | Trägt die Tiefenwirkung und verdeckt das Ende der Vegetation |
| Lichtstrahlen, volumetrischer Nebel | nicht eingeplant | Zu teuer für integrierte GPUs. Notfalls Billboards |
| Bloom, Tonemapping, Farbkorrektur | ja | Bloom sparsam |
| Kantenglättung | MSAA, FXAA, SMAA | TAA entfällt. Blattwerk flimmert dadurch stärker |
| Bewegungsunschärfe, Tiefenunschärfe, SSR | nein | Entfallen. Tempo entsteht über Sichtfeld, Ton, Partikel und nahe Vegetation |
| LOD mit Überblendung | ja | Bevys `VisibilityRange`, wenige gemeinsame Stufen |
| Instanzierung | **eingeschränkt** | Kein GPU-Culling. Aus Pufferlimit (4 KB) und Instanzgröße ergeben sich rechnerisch nur rund 23 Instanzen je Draw Call |

**Ehrliche Einschätzung:** Erreichbar ist ein stimmiger Wald mit glaubwürdigem Boden, gutem Licht und Dunst. Nicht erreichbar sind dichtes Gras bis zum Horizont, weiche Schatten überall und ein Bild auf dem Niveau aktueller Konsolenspiele. Am schwächsten werden voraussichtlich Blattwerk und Schattenübergänge.

### Folgerungen

- **Länge und Bildrate:** Entscheidend ist, was gleichzeitig sichtbar ist, nicht die Traillänge. Kehren, Kuppen und Wald begrenzen die Sicht, der Nebel den Rest. Offene Blicke über den ganzen Hang nur an ein bis zwei bewusst gewählten Stellen.
- **Boden zuerst:** In der Ego-Sicht füllt er das halbe Bild. Vier Schichten (Erde, Gras, Fels, Wurzeln), gemischt nach Neigung und Maske, dazu eine Detailtextur für die Nähe.
- **Mipmaps:** Bevys Lader erzeugt für JPEG und PNG keine, ohne sie flimmert der Boden. Sie müssen in KTX2-Dateien liegen oder beim Laden berechnet werden. Phase 0 entscheidet das anhand von Größe und Ladezeit.
- **Bäume:** Nah als Modell (Ziel unter 3.000 Dreiecke), mittel vereinfacht, fern als Billboard. Gemessen in Phase 0: Bremse ist das Blattwerk mit Alpha-Maske (Überzeichnung), nicht die Zahl der Draw Calls. Blöcke aus zusammengefassten Bäumen bringen nichts. Es zählt also, wie früh Bäume zum Billboard werden und wie viel Laub nah an der Kamera steht.
- **Shader:** Unter Windows übersetzt der Browser jeden neuen Shader für Direct3D 11, das kann das Bild lange anhalten (siehe Phase 0). Deshalb wenige Materialarten, alle hinter dem Ladebildschirm einmal gezeichnet, keine neuen Varianten während der Fahrt.
- **Gras:** Nur Büschel bis ca. 20 m neben dem Trail.
- **Bike:** Lenker, Vorbau, Bremsen, Gabel und Vorderrad sauber modelliert, Hände als Handschuhe mit Unterarmen. Marcos Rückmeldung aus Phase 0: Die Ego-Sicht ist gut, Lenker und Arme aus Grundkörpern wirken noch nicht realistisch. Das Blender-Modell braucht deshalb Handschuhe mit Fingern am Griff, Ärmel mit Falten, Bremshebel und Leitungen, dazu Arme, die Lenkung und Federung mitgehen. Der Rest des Bikes existiert nur vereinfacht für die Dev-Ansicht und den Schatten.

### Assets und Lizenzen

- Quellen: Poly Haven (alles CC0) oder selbst in Blender gebaut.
- `content/LICENSES.md` nennt je Datei Quelle, Autor, Lizenz, Abrufdatum und Änderungen.
- Versioniert werden nur die verkleinerten Fassungen. Originaltexturen und große `.blend`-Dateien bleiben lokal.

## 6. Budgets und Messpunkte

| Größe | Budget | Prüfung |
|---|---|---|
| WASM und JS, Brotli | 6,5 MB (`trucks`: 5,28 MB) | `e2e/size-check.mjs` |
| Texturen und Himmel | 8 MB | Summe je Ordner |
| Modelle, Gelände, Masken, Schattenkarte | 4 MB | Summe je Ordner |
| Ton | 1,5 MB | Summe je Ordner |
| **Download gesamt** | **20 MB** | Fehler bei Überschreitung |
| Test-Build, größte Datei | 30 MiB unkomprimiert | Artifact-Grenze: 32 MiB je Datei |
| Test-Build gesamt | 60 MiB | Artifact-Grenze: 64 MiB je Upload |

**Bildrate:** Das Spiel wird auf der GPU des Spielers berechnet. Ziel ist ein mittlerer Laptop mit integrierter GPU bei 1080p:

| Wert | Ziel | Eingreifen ab |
|---|---|---|
| Mittlere Bildrate | 60 FPS | unter 50 FPS |
| 95 % der Bilder schneller als | 20 ms | 28 ms |
| Ladezeit bei 50 Mbit/s | unter 8 s | 15 s |

**Messfahrt (F6, Dev-Build):** Ein Autopilot fährt immer denselben Abschnitt von ca. 60 s, ab Phase 4 auch den ganzen Trail. Danach stehen Bildrate, 95-%-Wert, Draw Calls, Auflösung und GPU-Name zum Kopieren auf dem Bildschirm. So sind Messungen vergleichbar. Gemessen wird auf zwei Geräten: auf Marcos Laptop und auf der integrierten AMD-Grafik des Homeservers (`node e2e/smoke.mjs dist-test --dev --gpu --bench`), die der Zielklasse entspricht.

**Reihenfolge der Abstriche, wenn es zu langsam ist:**

1. Gras reduzieren
2. Schattenreichweite und Schattenauflösung senken
3. Bäume früher auf Billboard schalten
4. Bloom aus, FXAA statt MSAA
5. Interne Auflösung auf 80 %

## 7. Phasen

Jede Phase endet mit einem Test-Link und einer Messung.

### Phase 0: Gerüst und schnelle Risikoprobe

- Workspace, `README.md`, `CLAUDE.md`, `.gitignore`, Tests; Zeilen in den Projekttabellen des Hauptordners.
- Rust und Trunk auf dem Homeserver einrichten (fehlen dort), erst nach Rücksprache.
- Test-Link mit Ego-Kamera über einer Platte, Tastatur und Gamepad. Ob das Artifact Gamepads durchlässt, ist offen.
- Grafikprobe, wird danach verworfen: eine Bodentextur mit Mipmaps, Schatten, Nebel, Himmel, 500 Bäume aus Grundkörpern.
- **Abnahme:** Der Link läuft auf Marcos Gerät mit Tastatur, die Ursache des Hängers ist geklärt, erste Werte für FPS und Größe liegen vor, die Budgets sind bestätigt oder angepasst.

**Stand Phase 0 (26.12.2026)**

| Punkt | Stand |
|---|---|
| Gerüst | `track`, `sim`, `game`; 8 headless Tests; Browser-Test mit echter GPU; Größenprüfung |
| Test-Link | Privates Artifact, läuft auf Marcos Gerät |
| Größe des Test-Builds | Größte Datei 26,3 MB von 31,5 MB |
| Ladezeit | 2,5 s (Server, lokal), 3,5 s (Marcos Laptop, Test-Link). Mipmaps für drei 1k-Texturen auf der CPU: 72 bzw. 142 ms. **Entscheidung:** JPEG plus Mipmaps beim Laden |
| Texturen | Ein Set (Farbe, Normalen, Rauheit) in 1k: 3,3 MB im Original, 1,0 MB verkleinert. Vier Schichten passen ins Budget |
| Ego-Sicht | Von Marco als gut bewertet |
| Downloadgröße (Release-Build) | Code 4,58 MB von 6,5 MB, Texturen und Himmel 1,54 MB von 8 MB, gesamt 6,1 MB von 20 MB. Gelände, Modelle und Ton fehlen noch |
| Hänger bei neuen Shadern | Behoben, siehe Messfahrt 4 |
| Abnahme | Durch Marco am 26.12.2026 |

Messfahrt 1, Bildrate auf 60 begrenzt:

| Variante | AMD Radeon integriert, 1920 × 1080 | GTX 1650, 3820 × 1718 |
|---|---|---|
| 500 einfache Bäume, Schatten, Bloom, MSAA | 60 FPS | 60 FPS |
| ohne Schatten / ohne Bloom | 60 / 60 | 60 / 60 |
| FXAA statt MSAA | 60 | 48 |
| 500 Bäume mit Blattwerk | 50 | kein Wert: Das erste Bild nach dem Umschalten dauerte 38 s, von Marco als stehendes Bild bestätigt, vermutlich Shader-Übersetzung |
| 2000 Bäume mit Blattwerk, einzeln / in Blöcken | 35 / 33 | 48 / 44 |

Messfahrt 2, mit Messung der Hänger. Server ohne Begrenzung der Bildrate, Laptop auf 60 begrenzt:

| Variante | AMD Radeon integriert, 1920 × 1080 | GTX 1650, 3820 × 1718 |
|---|---|---|
| 500 einfache Bäume, alles an | 77 FPS | 60 FPS |
| ohne Schatten / ohne Bloom / FXAA statt MSAA | 94 / 90 / 71 | 60 / 60 / 60 |
| 500 Blattwerk-Bäume ohne / mit Schatten | 67 / 51 | 60 / 60 |
| 2000 Blattwerk-Bäume, einzeln / in Blöcken | 36 / 33 | 58 / 39 |
| Längster Hänger beim Start | 0,95 s | **13,65 s** |
| Längster Hänger während der Messfahrt | 0,5 s | 0,69 s |

- Der Hänger von 38 s trat nicht wieder auf, seine Ursache ist damit **nicht bewiesen**. Der Start-Hänger lag nach dem Laden: Die Szene wurde erst ohne und dann mit Himmel und Nebel gezeichnet, alle Shader entstanden doppelt.
- Abhilfe: Kamera erst nach dem Laden aktiv, Lenker und Bäume nutzen denselben Shader, alles wird einmal hinter dem Ladebildschirm gezeichnet. Wirkung auf dem Laptop noch zu messen.

Messfahrt 3, Laptop (Kamera erst nach dem Laden aktiv): bereit nach 16,9 s, davon 11,1 s Shader. **Danach stand das Bild noch einmal 10,4 s.** Die erste Abhilfe hat also nur die Hälfte verschoben. 2000 Blattwerk-Bäume einzeln liefen diesmal mit 41 statt 58 FPS, die Werte des Laptops schwanken zwischen den Läufen deutlich.

Folgerungen:

- Ob das Programm flüssig läuft, sagt nichts darüber, ob die Grafikkarte fertig ist: Der Browser zeichnet in einem eigenen Prozess. Der Ladebildschirm wartet jetzt zusätzlich auf eine Markierung in der Befehlskette (`gpu_wait.rs`).
- Bevys Standard-Shader übersetzt Punkt-, Spot- und Flächenlichter mit, die das Spiel nicht hat. Alle Flächen nutzen jetzt einen schlanken eigenen Shader (`trail.wesl`): eine Sonne, eine Schattenstufe, Himmelslicht, Nebel.

Vorher und nachher auf dem Server (AMD Radeon integriert, 1920 × 1080, Shader-Zwischenspeicher des Treibers aus):

| | Bevys Shader | Eigener Shader |
|---|---|---|
| Shader übersetzen | 2,4 s | 1,2 s |
| 500 einfache Bäume, alles an | 80 FPS | 96 FPS |
| 500 Blattwerk-Bäume mit Schatten | 53 FPS | 77 FPS |
| 2000 Blattwerk-Bäume, einzeln / in Blöcken | 37 / 33 FPS | 50 / 56 FPS |

Die Bildraten der linken Spalte stammen aus einem Lauf mit Zwischenspeicher. Mit dem eigenen Shader sind Blöcke auf dem Server wieder etwas schneller als einzelne Bäume. Ob sie sich lohnen, entscheidet die Messung auf dem Laptop.

Messfahrt 4, Laptop, mit eigenem Shader und Warten auf die Grafikkarte: **bereit nach 9,7 s, davon 5,3 s Shader, längster Hänger danach 0,03 s.** Beide Zielwerte (Start unter 15 s, keine Pause über 0,25 s) sind damit erreicht. Alle Varianten bis 500 Blattwerk-Bäume mit Schatten halten 60 FPS. 2000 Blattwerk-Bäume: einzeln 57 FPS (95 %: 34,9 ms), in Blöcken 48 FPS. Bäume bleiben also einzeln, Blöcke entfallen.

### Phase 1: Bike-Physik (größtes Risiko)

- Bike-Modell aus Abschnitt 3 und ein Testhang im Code: Gefälle, Wellenbahn, Steilkurve, Table, Double, Drop, Querhang, Baum.
- Tuning-Panel (F2) mit Live-Reglern, Telemetrie und „JSON kopieren“. Kamerawerte sind ebenfalls regelbar.
- Headless Tests: rollt geradeaus ohne zu kippen; hält die Kurve; Bremsweg; Pumpen bringt auf der Wellenbahn Tempo, falsches Timing nicht; Table wird sauber gelandet; harte Landung und Schieflage führen zum Sturz; Reset; kein Durchtunneln bei Höchsttempo; gleiche Eingaben, gleiches Ergebnis.
- **Abnahme:** Tests grün. Marco fährt den Testhang 10 Minuten gern und ohne Übelkeit.
- **Stopp-Regel:** Ohne diese Abnahme beginnt Phase 3 nicht. Phase 2 darf parallel laufen.

**Stand Phase 1 (26.12.2026):** gebaut, von Marco getestet und für gut befunden.

- Testhang mit rund 690 m, der Autopilot fährt ihn in knapp einer Minute ohne Sturz. Bikewerte in `content/bikes/enduro.json`, 27 Tests grün.
- Die Tasten 1 bis 8 (Dev) springen zu den Abschnitten. Das ersetzt F4 aus Phase 2 vorerst.
- Lenken ist etwas direkter als physikalisch richtig (`directness`): Ein Teil der Kurve kommt sofort, der Rest mit der Schräglage. Grund ist die Tastatur, die nur ganz oder gar nicht kennt.
- Bei einem Sturz bleibt das Bild stehen und blendet ab, statt zu taumeln.

**Rückmeldung Marco, Runde 1:** Fahren macht Spaß, aber die Strecke ist sehr flach und wirkt dadurch langsam. Der Hang hatte im Mittel nur gut 6 % Gefälle. Runde 2:

- Im Mittel 13,5 % Gefälle, Steilhang mit 30 % nach dem Drop. Wellen, Table, Double, Kurvenradien und Slalomabstand sind für das höhere Tempo vergrößert, die Bikewerte unverändert.
- Autopilot: 43 bis 58 km/h ohne Sturz, ungebremst bis 69 km/h.
- Folge für Phase 2 und 4: Die geplanten 11 % im Mittel sind als Untergrenze zu verstehen. Länge und Höhenunterschied des ganzen Trails nach der Abnahme neu festlegen.

**Rückmeldung Marco, Runde 2:** mit Joy-Con getestet, „alles ist ok“. Damit ist auch das Gamepad am echten Gerät geprüft.

Messung Server, Runde 2: 74,4 FPS, 95 %: 27,7 ms, 99 %: 37,3 ms (alles an).

Messung Server, Runde 1 (AMD Radeon integriert, 1920 × 1080, 8 s je Einstellung ab der Steilkurve):

| Einstellung | FPS | 95 % | 99 % |
|---|---|---|---|
| alles an | 73,5 | 28,0 ms | 38,0 ms |
| ohne Schatten | 78,6 | 26,4 ms | 36,9 ms |
| ohne Bloom | 83,1 | 24,6 ms | 33,7 ms |
| einfache Bäume | 78,6 | 26,1 ms | 38,3 ms |

Im Mittel über dem Ziel, aber der 95-%-Wert liegt genau an der Eingreifgrenze von 28 ms. Die Physik braucht nur 0,2 ms je Takt, und keine der Einstellungen senkt die Spitzen deutlich. Ihre Ursache ist offen und vor Phase 3 zu klären.

### Phase 2: Gelände-Pipeline aus Blender

- Format, Validierung, Trailband, Schanzen, Export mit Selbsttest, Kollision als Höhenraster plus Meshes.
- Erster **Abschnitt von ca. 600 m** (rund 1 Minute), noch mit einfachen Farben. Er wird später Teil des ganzen Trails. Das Geländeformat hat schon die volle Größe.
- Checkpoints entstehen automatisch ca. alle 100 m entlang der Kurve. Mit F4 (Dev) springt man zu jedem davon.
- **Abnahme:** Marco ändert in Blender eine Kurve und eine Schanze und fährt das Ergebnis nach höchstens 15 Minuten ohne Codeänderung, gerechnet ohne Build. Der Autopilot kommt ohne Sturz ans Ende des Abschnitts.

**Stand Phase 2 (26.12.2026):** gebaut, Fahren und Bildrate von Marco für gut befunden. Der Abnahmepunkt „Marco ändert in Blender eine Kurve und eine Schanze“ ist auf seinen Wunsch zurückgestellt und nicht geprüft: Claude erzeugt die Trails, Marco beurteilt sie beim Fahren.

- Blender-Add-on mit Startszene, Schanzen, Prüfung und Export (0,6 s). JSON und PNG ins Spielfenster ziehen, sofort fahren, ohne Build.
- Abschnitt 1: 650 m, 105 m Höhe, 16 % Gefälle, Wellen, Table, Double, Drop, zwei Kehren, Slalom. Der Autopilot kommt mit 36 bis 61 km/h ohne Sturz an, normal nach 51 s.
- Gelände wird unter dem Band abgesenkt und am Rand angeglichen, auch zwischen zwei Kehren. Ein Test prüft, dass es nirgends durchsticht und kein Spalt offen bleibt.
- Sprungprüfung mit 29, 40 und 50 km/h. Sie prüft auch, ob der Anlauf von jedem Checkpoint reicht. So fiel auf, dass man nach einem Sturz am Double festhing: Neustart jetzt mit 25 statt 14 km/h, kürzere Lücke.
- Bäume stehen näher am Trail (ab 1,5 m neben dem Rand statt rund 7 m), damit das Tempo sichtbar wird.
- Messung Server (alles an, 1920 × 1080): 63,4 FPS, 95 %: 29,5 ms, 99 %: 39,1 ms. Der 95-%-Wert liegt damit knapp über der Eingreifgrenze von 28 ms, ohne Bloom sind es 27,0 ms. Die Ursache der Spitzen ist vor Phase 3 zu klären. Test-Build 28,7 MB, größte Datei 26,7 von 31,5 MB.
- Zwei weitere Trails auf Marcos Wunsch, als Startszenen im Add-on: **Flowtrail** (1300 m, 15 %, Kurven ab 27 m Radius, alles rollbar, Autopilot 98 s) und **Steilhang** (1220 m, 19 %, Kurven ab 11 m Radius, 3 m breit, Doubles, Drops, Slalom, Autopilot 92 s). Tests prüfen, dass der Flowtrail jedes Tempo von 22 bis 61 km/h verzeiht und der Steilhang fahrbar bleibt. Marco findet beide gut (26.12.2026). Eine richtige Trailauswahl fehlt noch, bis dahin Taste 9 im Dev-Build.
- Zweite Messung Server mit diesem Stand (Abschnitt 1, alles an): 62,5 FPS, 95 %: 21,5 ms, 99 %: 37,4 ms. Der 95-%-Wert schwankt zwischen den Läufen (vorher 29,5 ms). Einzelne Blicke auf die neuen Trails lagen bei 51 bis 64 FPS, eine eigene Messfahrt dafür fehlt noch.
- Dabei behoben: In engen, steilen Kurven stach das Gelände bis 10 cm durch das Band. Die Sprungprüfung hielt das Hinterrad auf der Kante für die Landung.
- Noch nicht enthalten: Masken für Fels, Wurzeln und Baumdichte. Sie kommen mit den Untergründen in Phase 3.

### Phase 3: Grafik-Look

- Ein 100-m-Abschnitt wird fertig ausgestaltet. Erst wenn Look und Bildrate dort stimmen, folgt der Rest des 600-m-Abschnitts.
- Reihenfolge: Boden, Licht und Himmel, Nebel, Schatten, Bäume und Felsen, Lenker und Hände, Gras. Nach jedem Schritt eine Messfahrt, der Wert kommt in diesen Plan.
- **Abnahme:** Marco gefällt der Look, ausdrücklich auch Lenker, Hände und Arme, Bildrate und Downloadgröße liegen im Budget.

**Stand Phase 3:** begonnen am 26.12.2026. Vergleich immer auf dem Server gegen den Stand davor, abwechselnd gemessen (Abschnitt 1, alles an, 1920 × 1080).

| Schritt | FPS vorher | FPS nachher | 95 % nachher | 99 % nachher |
|---|---|---|---|---|
| 1. Boden | 57,2 / 59,6 | 57,1 / 57,0 | 23,2 / 23,1 ms | 26,4 / 24,9 ms |
| 2. Licht, Himmel, Nebel | 56,3 / 57,3 | 55,5 / 57,2 | 23,3 / 22,2 ms | 24,4 / 22,9 ms |

- [x] **Boden:** vier Schichten (Erde, Steine, Laub, Moos) als Textur-Stapel. `track` liefert je Punkt die Anteile: Mitte festgefahren, zum Rand Laub, außen Waldboden, mehr Steine in engen Kurven und an steilen Stellen, Nadeln und Schatten unter Bäumen. Gilt gleich für alle Trails, weil er aus den Traildaten entsteht. Texturen 2,9 MB.
- Die dunkle Kante zwischen Trailband und Gelände ist weg: Das Band läuft außen flach aus.
- Der Boden ist eine eigene Materialart (`GroundMaterial`), weil WebGL2 keine leeren Textur-Stapel zulässt.
- Messung Marcos Laptop mit neuem Boden (26.12.2026, GTX 1650, 3820 × 1718): bereit nach 12,1 s, davon 2,0 s Shader, längster Hänger danach 0,03 s. Beide Zielwerte für das Laden sind erreicht.

| Einstellung (Laptop) | FPS | 95 % | 99 % |
|---|---|---|---|
| alles an | 55,3 | 32,3 ms | 40,8 ms |
| ohne Schatten | 59,5 | 19,0 ms | 22,1 ms |
| ohne Bloom | 54,5 | 25,8 ms | 28,5 ms |
| einfache Bäume | 56,6 | 24,5 ms | 38,7 ms |

- Der 95-%-Wert lag damit über der Eingreifgrenze von 28 ms. Abhilfe:
- [x] **Auflösung begrenzt:** höchstens so fein wie 2560 × 1440 auf dem ganzen Bildschirm, den Rest skaliert der Browser (`web/index.html`). Auf dem Laptop 2547 × 1145 statt 3820 × 1718. Auf dem Server im selben Format 46 statt 24 FPS, 95 %: 24 statt 86 ms. Wirkung auf dem Laptop noch zu messen.
- Messung Laptop danach (26.12.2026, mit Himmel, Zielbereich und Musik), Abschnitt 1, 2547 × 1145: **59,6 FPS, 95 %: 18,5 ms, 99 %: 22,9 ms** mit allem an. Ohne Schatten 60,0, ohne Bloom 59,9, einfache Bäume 60,0. Ziel erreicht.
- Flowtrail und Steilhang auf dem Laptop noch messen, dort stehen mehr Bäume.
- [x] **Zeichenweite:** Bäume und Zuschauer hinter 300 m entfallen, dort verdeckt sie der Dunst zu 98 %. Flowtrail 476 statt 1165 sichtbare Objekte, Steilhang 618 statt 1384. Auf dem Server wurde es dadurch nicht schneller, dort bremst die Grafikkarte. Die Messung nennt jetzt den Trail und trennt Download und Start vom übrigen Laden.
- Einmal war das Spiel auf dem Laptop erst nach 97,7 s bereit (davon 6,9 s Shader, 1,5 s Mipmaps), sonst nach 4 bis 12 s. Ursache offen.
- [x] **Licht, Himmel, Nebel:** tiefe Nachmittagssonne, Wolken, ferne Waldkämme. Der Dunst reichte vorher bis 30° über den Horizont, deshalb war der Himmel nur grau. Nebel und Himmel rechnen jetzt mit denselben Werten, zur Sonne hin wärmer. Urteil von Marco steht aus.
- Steile Flächen, auch die Wände der Steilkurven, zeigen Erde und Steine statt Laub.
- [x] **Zielbereich** (Wunsch Marco, 26.12.2026): Zielbogen mit „ZIEL“, Ziellinie, Banden und jubelnde Zuschauer mit Flaggen, beides mit dem Spielnamen.
  - Jeder Trail bekommt ihn von selbst, auch einer aus Blender: `track` hängt 75 m Auslauf an, breiter und flacher werdend (`track/src/finish.rs`). Die Ziellinie liegt 30 m hinter dem letzten Punkt der Datei.
  - Hinter der Linie bremst das Bike von selbst, lenken geht weiter. Nach 12 s oder mit Enter geht es zurück an den Start. Banden und Bogen sind fest. Zeit und Bestzeit folgen in Phase 4.
  - Alle Schilder stecken in einer Textur (`tools/signs/bake_signs.py`, 119 KB). Der Name kommt aus `game/src/main.rs`, nach einer Umbenennung neu ausführen.
  - Bildrate am Ziel wie im Wald (Server, 1920 × 1080, je zwei Läufe: 54,5 und 61,5 gegen 58 bis 62 FPS). Keine neue Shaderfassung. Von Marco abgenommen (26.12.2026).
- Der Release-Build nutzt seit dem 26.12.2026 `lto = "thin"`. Mit `"fat"` brauchte er über 8 GB, der Homeserver brach ihn zweimal wegen Speichermangel ab. Jetzt sind es rund 4,4 GB. Das WASM wächst dadurch von 26,8 auf 28,9 MB (Grenze 31,46 MB).
- [x] **Bäume, Felsen und ihre Schatten** (26.12.2026), Modelle von Poly Haven (CC0), umgebaut mit `tools/nature/bake_nature.py`:
  - Drei Fichten mit Ästen in Etagen, 482 bis 550 Dreiecke. Die Astbilder stammen von einer Tanne mit einzelnen Nadeln. Ab 75 m genügt ein Bild desselben Baums auf drei gekreuzten Flächen (24 Dreiecke).
  - Sieben Felsen mit je rund 260 Dreiecken. `track` legt sie neben den Trail, einzelne große mit kleinen am Fuß (`rocks_per_100m` in den Traildaten, sonst 26). Ab 70 cm Breite sind sie fest.
  - Alles teilt sich ein Material, eine Textur und die Shaderfassung des Ziels. Nadeln scheinen im Gegenlicht durch. Download: 0,83 MB.
  - Schatten werfen jetzt die Äste selbst. Reichweite weiter 45 m.
  - Release-Build auf dem Server im Laptop-Format (2547 × 1145), alles an:

  | Trail | FPS vorher | FPS nachher | 95 % nachher | sichtbare Objekte |
  |---|---|---|---|---|
  | Abschnitt 1 | 43,8 | 44,9 | 25,5 ms | 390 |
  | Flowtrail | 44,5 | 38,2 | 29,5 ms | 360 |
  | Steilhang | 44,2 | 39,9 | 28,0 ms | 451 |

  - „Vorher“ ist der Stand vor der Zeichenweite. Reserve, falls nötig: Fernbild schon ab 50 m. Aussehen von Marco abgenommen (26.12.2026).
  - Messung Laptop danach (26.12.2026, GTX 1650, 2547 × 1145), alle drei Trails nacheinander in einer Sitzung, bereit nach 4,2 s:

  | Einstellung | Abschnitt 1 | Flowtrail | Steilhang |
  |---|---|---|---|
  | alles an | 60,0 FPS, 95 %: 18,3 ms | 59,9 FPS, 95 %: 17,6 ms | **35,4 FPS, 95 %: 34,6 ms** |
  | ohne Schatten | 60,0 | 58,6 | 38,7 |
  | ohne Bloom | 60,0 | 56,9 | 37,2 |
  | einfache Bäume | 60,0 | 53,7 | 36,7 |

  - Der Steilhang liegt unter der Grenze von 50 FPS. Die Werte sinken über die Sitzung, auch bei einfacheren Einstellungen. Laut Marco hat der Laptop zurzeit Grafikprobleme, deshalb bleibt alles vorerst so (Entscheidung Marco, 26.12.2026).
  - [ ] Steilhang neu messen, wenn der Laptop wieder in Ordnung ist, direkt nach dem Start. Bleibt es unter 50 FPS, auch prüfen, ob sich beim Trailwechsel etwas ansammelt.
  - Offen vor dem Teilen des Test-Links (Phase 5): Bei einem öffentlichen Artifact-Link liefert der Server `.glb`-Dateien nicht aus, das Spiel würde nicht starten. Dann die Modelle in ein anderes Format packen oder anders hosten.
- [x] **Lenker, Hände und Arme** (26.12.2026), komplett selbst gebaut mit `tools/cockpit/bake_cockpit.py`, ohne fremde Modelle:
  - Geschwungener Lenker, Vorbau, Bremsen mit Hebeln und Leitungen, Schalthebel, Gabel, Rahmen und Stollenreifen. Handschuhe mit Fingern um den Griff, der Zeigefinger liegt am Bremshebel. Ärmel mit Falten und Streifen.
  - Lenker und Hände drehen mit der Lenkung, die Gabel federt, das Rad rollt. Die Unterarme zeigen zum Ellbogen, der beim Tiefgehen nach unten und außen wandert.
  - Rund 30.000 Dreiecke in sechs Netzen, ein Material mit Farbe, Normalen und Abschattung. Es ersetzt die frühere Shaderfassung der Platzhalter. Download: 2,7 MB. Die Ladezeit für Mipmaps steigt auf dem Server von 0,44 auf 0,68 s.
  - Bildrate auf dem Server (Release, 2547 × 1145) wie vorher: Abschnitt 1 rund 44,5 FPS (95 %: 26 bis 27 ms, alter Stand im Wechsel gemessen: 25 bis 26 ms), Flowtrail 38,4 FPS (29,5 ms), Steilhang 39,4 FPS (28,8 ms). Einzelne Läufe lagen bei 95 % bis 46 ms, auch ohne Lenker oder Rad. Vermutlich nutzte dabei etwas anderes auf dem Server die Grafikkarte mit.
  - Finger und Bremshebel bewegen sich beim Bremsen noch nicht. Von Marco als realistisch genug abgenommen (26.12.2026).
- [x] **Gras und Farn** (26.12.2026), Vorlagen von Poly Haven (CC0), umgebaut mit `tools/nature/bake_nature.py`:
  - Grünes und trockenes Gras auf je drei Flächen, dazu zwei Farne aus gebogenen Wedeln. Eigene kleine Textur, aber Material und Shaderfassung der Bäume. Download: 0,2 MB.
  - `track` lässt Gruppen bis 20 m neben der Fahrspur wachsen, nah am Trail am dichtesten: Gras auf Moos, trockenes Gras im Laub, Farn im Schatten der Bäume. Fahrspur, Schanzen und die Wände der Steilkurven bleiben frei. Menge je Trail einstellbar (`plants_per_100m`, sonst 1100). Bäume und Felsen stehen unverändert.
  - Nur Darstellung: kein Hindernis, kein eigener Schatten, bewegt sich nicht im Wind.
  - Bildrate auf dem Server (Release, 2547 × 1145), mit und ohne Gras in derselben Messfahrt. Bei Abschnitt 1 schwankte die Messung stark, auch ohne Gras:

  | Trail | FPS ohne Gras | FPS mit Gras | 95 % ohne | 95 % mit |
  |---|---|---|---|---|
  | Abschnitt 1 | 41,8 | 40,3 | 42,0 ms | 36,5 ms |
  | Flowtrail | 40,1 | 36,7 | 26,9 ms | 29,6 ms |
  | Steilhang | 39,6 | 34,5 | 27,8 ms | 34,4 ms |

  - Die erste Fassung kostete 11 bis 14 FPS. Ursache waren nicht die Pflanzen, sondern 993 einzelne Netze: Jedes kostet Zeit, auch unsichtbar. Jetzt bildet das Gras von 30 m Trail zusammen zwei Netze. Zum Prüfen, falls der Steilhang auf dem Laptop zu langsam bleibt: auch das Gelände in weniger Netze teilen.
  - Die Messfahrt (F6) hat dafür die Stufe „ohne Gras“ und dauert knapp eine Minute.
  - Messung Laptop mit Gras (26.12.2026, GTX 1650, 2547 × 1145):

  | Einstellung | Flowtrail | Steilhang |
  |---|---|---|
  | alles an | 60,0 FPS, 95 %: 18,0 ms | **54,9 FPS, 95 %: 20,2 ms** |
  | ohne Schatten | 60,0 | 56,8 |
  | ohne Bloom | 60,0 | 53,7 |
  | einfache Bäume | 58,1 | 43,1 |
  | ohne Gras | 54,3 | 34,0 |

  - Beide liegen über der Grenze von 50 FPS. Die Werte sinken aber wieder im Lauf der Messfahrt, obwohl die letzten Stufen weniger zeichnen. Auf dem Server gibt es das nicht. Wahrscheinlich drosselt der Laptop bei Wärme oder im Akkubetrieb.
  - Aussehen von Marco abgenommen (26.12.2026).
- [x] **Wartezeit bei der Trailauswahl** (26.12.2026): Bei Flowtrail und Steilhang stand das Bild 0,6 s (Server) bis 1,1 s (Laptop), weil das Spiel erst dann Strecke und Physik baute. Das geschieht jetzt für alle Trails hinter dem Ladebildschirm, die Auswahl tauscht nur noch fertige Welten (`game/src/tracks.rs`). Auf dem Server geht es nach 10 ms los, kein Hänger über 0,12 s, auch beim Zurückwechseln. Dafür ist das Spiel dort nach 5,4 statt 4,1 s bereit. Auf dem Laptop noch zu messen. Ein langer Trail verlängert das Laden entsprechend.

### Phase 4: Ganzer Trail, Zeitfahren und HUD

- Ausbau auf ca. 3 km, erst mit bestätigtem Fahrgefühl und Look. Vier bis fünf Teile mit eigenem Charakter, z. B. offener Start, Flowtrail, Wurzelwald, Sprunglinie, Zielhang. Dazwischen ruhige Stellen zum Durchatmen.
- Autopilot-Test über den ganzen Trail und Sprungprüfung für jede Schanze.
- Startcountdown, Zwischenzeit nach jedem Trailteil, Ziel, Bestzeit und Abstand dazu, Neustart per Tastendruck. Ein Reset kostet nur die verlorene Zeit.
- HUD: Zeit, Tempo, Fortschritt. Kurzer Startbildschirm, Pause.
- Der Speicherschlüssel enthält einen Hash der Strecken- und Bikedaten, damit geänderte Trails eine neue Bestzeit bekommen.
- **Abnahme:** Eine normale Fahrt von Marco dauert 4:30 bis 5:30 Minuten. Laden, fahren, Ziel, neu starten ohne Erklärung. Die Bestzeit überlebt ein Neuladen der Seite.

**Stand (26.12.2026): gebaut, Abnahme durch Marco offen.**

- **Trail „Große Abfahrt“:** 3617 m, 648 m Höhe, 17,9 % im Mittel, höchstens 35 %, engste Kurve 14 m, 1392 Bäume. Fünf Teile: Gipfelwiese, Flowkurven, Tannendickicht, Sprunglinie, Zielhang. Länger als die geplanten 3 km, weil das Bike bei diesem Gefälle schneller rollt als angenommen. Die drei alten Trails bleiben unverändert wählbar.
- **Fahrzeit mit Autopilot:** 5:49 bei höchstens 10,5 m/s, 5:09 bei 12 m/s, 4:33 bei 14 m/s, 4:07 bei 16,5 m/s, jeweils ohne Sturz. Wie lange Marco braucht, muss sich beim Fahren zeigen.
- **Tests:** Autopilot über die ganze Strecke, Weiterfahrt von jedem Checkpoint (also auch über jede Schanze), Baumdichte und Boden je Teil, Uhr und Zwischenzeiten. Im Browser fährt `e2e/race.mjs` ein ganzes Rennen samt Pause, Ergebnis und Neuladen.
- **Zeitfahren:** Countdown, Uhr in Takten der Simulation, Zwischenzeit nach jedem Teil, Ergebnistabelle mit Abstand zur Bestzeit. Trails ohne eigene Teile werden in Drittel geteilt. R kostet nur die verlorene Zeit.
- **Bestzeit:** im Browser, Schlüssel mit Hash aus Trail- und Bikedaten.
- **Pause:** Esc oder P, auch von selbst, wenn das Fenster den Fokus verliert. Zur Trailauswahl geht es jetzt über die Pause.
- **Umgebung rund ums Bike:** Boden, Bäume, Felsen und Gras entstehen erst in der Nähe und verschwinden dahinter (`game/src/surroundings.rs`). Sonst wäre der lange Trail zu langsam, weil jedes Objekt Zeit kostet, auch unsichtbar.
- **Bauzeit der Strecke** von 620 auf 290 ms halbiert (Suchraster für die nächste Trailstelle, Ergebnis unverändert).
- **Messung Server** (Release, 2547 × 1145, alles an), vorher = Stand mit Gras aus Phase 3:

  | Trail | FPS vorher | FPS nachher | 95 % vorher | 95 % nachher |
  |---|---|---|---|---|
  | Abschnitt 1 | 40,3 | 44,7 und 47,3 | 36,5 ms | 36,4 und 28,2 ms |
  | Flowtrail | 36,7 | 39,2 | 29,6 ms | 48,4 ms |
  | Steilhang | 34,5 | 42,8 und 43,6 | 34,4 ms | 43,5 und 38,6 ms |
  | Große Abfahrt | – | 47,4 und 47,3 | – | 23,4 ms |

  Der höhere 95-%-Wert kommt nicht vom Nachladen (höchstens 0,4 ms je Stück). Der Prozessor ist jetzt schneller als die Grafikkarte des Servers, die zu 99 % ausgelastet ist, und wartet deshalb stoßweise. Bei einem Viertel der Bildpunkte auf dem Flowtrail (alter Stand als Schnellbau, neuer als Release): 68,9 statt 58,2 FPS, 95 %: 19,7 statt 23,8 ms. Maßgeblich ist die Messung auf dem Laptop.
- Start auf dem Server nach 6,7 s (vorher 5,4 s mit drei Trails). Größte Datei 29,06 von 31,46 MB.
- [ ] Marco fährt die Große Abfahrt: Zeit, Reiz der fünf Teile (ist das Tannendickicht dicht genug?), Verständlichkeit von Start, Pause und Ziel.
- Messung Laptop, Große Abfahrt (27.12.2026, GTX 1650, 2547 × 1145): bereit nach 8,7 s, kein Hänger über 0,18 s, beide Zielwerte erreicht. Die Bildrate liegt unter der Grenze von 50 FPS:

| Einstellung | FPS | 95 % | 99 % |
|---|---|---|---|
| Referenz: alles an | 42,7 | 29,4 ms | 31,7 ms |
| ohne Schatten | 41,4 | 32,4 ms | 37,9 ms |
| ohne Bloom | 42,6 | 28,1 ms | 30,8 ms |
| einfache Bäume | 35,2 | 33,5 ms | 90,3 ms |
| ohne Gras | 38,5 | 31,2 ms | 32,6 ms |

  Keine Einstellung bringt etwas, Physik (0,5 ms) und Zahl der Objekte (341, Flowtrail 357 bei 60 FPS) sind unauffällig. Ob der Trail oder der Laptop bremst, zeigt erst eine Vergleichsmessung auf dem Flowtrail in derselben Sitzung.
- **Entscheidung Marco (27.12.2026):** Beim Fahren fällt es nicht auf, es bleibt vorerst so.
- [ ] Zurückgestellt, erst wenn es beim Fahren ruckelt: Vergleich auf dem Laptop (F6), frisch gestartet und am Netzteil: Flowtrail, Große Abfahrt, noch einmal Flowtrail. Steilhang neu messen.
- [ ] Eigenes Musikstück für die Große Abfahrt (Marco, ElevenLabs). Bis dahin läuft das Stück des Flowtrails.

### Phase 5: Feinschliff

- **TODO Ton** (Entscheidung Marco, 26.12.2026), ersetzt die ursprünglich geplanten CC0-Sounds:
  - [x] **Vom Spiel selbst erzeugt:** Wind (lauter und heller mit dem Tempo) und Rollen (nach Tempo, Federdruck, Rutschen und Bodenkontakt, in der Luft still, neben dem Trail dumpfer). Kostet keinen Download. `game/src/sound.rs`, Web Audio, Regler im Panel F2. Gebaut am 26.12.2026, Lautstärken von Marco im Panel eingestellt (26.12.2026): insgesamt rund ein Achtel des ersten Entwurfs, Rollen im Vordergrund, Wind kaum hörbar. Die ElevenLabs-Sounds richten sich danach. Kostet keine messbare Bildrate (Server, je drei Läufe: 56 bis 57 FPS mit und ohne Ton). Der Server lag damit an diesem Abend niedriger als bei den Messungen davor (62,5), Ursache offen. Unterschiede je Untergrund folgen mit Phase 3.
  - [x] **Countdown** (Wunsch Marco, 27.12.2026): je ein Ton zu 3, 2, 1 und ein hoher, langer zu „Los!“. Erzeugt das Spiel selbst, Lautstärke im Panel unter „Effekte“. Der Smoke-Test zählt die vier Töne.
  - [x] **Von ElevenLabs** (27.12.2026): drei Landungen, zwei Stürze und der Wald als Schleife von 30 s, je vier Fassungen für zusammen 256 Credits. Marco hat Claudes Vorschläge übernommen: weich 3, mittel 4, hart 2 gemischt mit mittel 4 (allein fehlte der Bass), Überschlag 2, Rutschen 1, Wald 2. Originale in `quellen/toene/`, Spieldateien in `content/sounds/` (mit Jubel 0,82 MB), erzeugt mit `tools/sounds/bake_sounds.py`. Klang im Spiel beurteilt Marco.
  - [x] Landung nach Aufpralltempo: ab 0,5 m/s weich, ab 2,5 mittel, ab 4,5 hart, dazu stufenlos lauter und in vier Tonhöhen. Die Grenzen folgen den Landungen des Autopiloten auf allen Trails. Beim Sturz erklingt je nach Ursache Überschlag oder Rutschen. Der Wald läuft leise hinter der Musik, auch in der Pause, nicht im Titelbild. Regler „Effekte“ und „Wald“ im Panel F2.
  - [x] **Jubel der Zuschauer** (Wunsch Marco, 27.12.2026), vier Fassungen für 33 Credits, alle verwendet: eine schwillt ab 40 m vor dem Ziel an, die übrigen drei jubeln gestaffelt ab der Ziellinie, zusammen rund 10 s. Verlässt das Bike das Ziel, blendet er aus. Lautstärke über den Regler „Effekte“. Klang beurteilt Marco.
  - [x] Die Töne bleiben wie die Musik aus dem öffentlichen Repo (`.gitignore`). Ohne sie läuft das Spiel fehlerfrei, geprüft mit einem Bau ohne den Ordner.
  - [ ] Vor einem öffentlichen Link die ElevenLabs-Bedingungen für Soundeffekte lesen. Bisher ist nur die Musik geprüft.
  - [x] Kein API-Schlüssel im Spiel oder Repo, erzeugt wurde über den ElevenLabs-Zugang von Claude. Das Spiel lädt nur fertige Dateien. Budget 1,5 MB, belegt sind 0,82 MB.
  - [x] Browser geben Ton erst nach einem Tastendruck oder Klick frei, Gamepad-Knöpfe zählen nicht überall. Taste M schaltet stumm. In einem verdeckten Tab ruht der Ton.
  - [x] **Freilauf** (27.12.2026), erzeugt das Spiel selbst: 18 Rasten je Radumdrehung, die Klickfolge folgt dem Hinterrad. Beim Treten schweigt er. Über 30 km/h klickt er auch bei gedrückter Taste, weil Treten dort nicht mehr wirkt (`pedal_top_speed`). In der Luft dreht das Rad weiter und ist am deutlichsten zu hören, Bremsen hält es an. Im Zieldrift und im Stand still. Regler „Freilauf“ im Panel F2. Gemessen an einer Aufnahme: Klickfolge auf rund 2 % genau, am Boden im hellen Bereich etwa so laut wie das Rollen. Simulation und Bestzeiten bleiben gleich. Klang beurteilt Marco.
- **Trail „Luftlinie“** (Wunsch Marco, 27.12.2026: rund 2500 m, sehr schwer, große Schanzen):
  - [x] 2549 m, 657 m Höhe, 25,8 % im Mittel, höchstens 38 %, engste Kurve 12 m, 2,8 bis 4,6 m breit. Fünf Teile: Abflug, Schlucht, Flugschneise, Steilwand, Finale.
  - [x] 17 Schanzen: sieben Lücken bis 11 m, fünf Tables, fünf Klippen bis 3 m, dazu Wellen. Der Slalom zwischen vier Bäumen ist auf Marcos Wunsch wieder entfallen (27.12.2026), auf der Fahrbahn steht kein Baum. Höchste ist der Riesentable mit 4 m, der Höchstwert des Dateiformats. Mit 50 km/h fliegt das Bike an den Lücken und Tables 12 bis 17 m weit.
  - [x] Der Autopilot kommt mit konstant 43 bis 61 km/h ohne Sturz an (3:39 bis 2:49). Mit 40 km/h ist an der ersten Lücke Schluss, mit 65 km/h überspringt er Landungen und stürzt. Von jedem Checkpoint reicht der Anlauf über die nächste Schanze. Backflips gelingen an 13 Schanzen.
  - [x] Tests in `sim/tests/trail.rs`, `start.rs` und `drift.rs`. Musik bis auf Weiteres vom Steilhang.
  - [x] Dabei gefunden: Nach großen Sprüngen ragten die offenen Ärmelenden ins Bild, weil sich die Ellbogen mit dem nach vorn gekippten Bike hoben. Jetzt bleiben sie beim Fahrer (`game/src/cockpit.rs`), das gilt auf allen Trails. Kamera unverändert.
  - [x] Schwierigkeit ist gut (Marco, 27.12.2026).
  - [ ] Marco: Name beurteilen, Bildrate auf dem Laptop.
- **Pumptrack** (Wunsch Marco, 27.12.2026: Bahn zum Aufwärmen, ganz oben in der Auswahl):
  - [x] 604 m, 27 m Höhe, 21 Wellen in fünf Gruppen, zwei kleine Tables und ein Zieltable, fünf Steilkurven im Zickzack auf offener Wiese, 4 m breit, alles rollbar. Drei Teile: Anrollen, Wellenfeld, Zielgerade.
  - [x] Nach dem Anrollen nur 2 bis 4 % Gefälle, damit Pumpen zählt. Gemessen: nur rollen 88 s, treten 75 s, gut gepumpt 68 s. Ein erster Entwurf mit 11 % rollte von allein, Pumpen brachte dort nichts.
  - [x] Kein Tempo führt zum Sturz. Tests in `sim/tests/trail.rs`, `start.rs` und `drift.rs`. Musik bis auf Weiteres von Abschnitt 1.
  - [x] In der Auswahl rücken die übrigen Trails um eine Zifferntaste weiter, Bestzeiten bleiben.
  - [ ] Marco: Fahrgefühl, Länge und Name beurteilen.
- **Trail „Talschuss“** (Wunsch Marco, 27.12.2026: noch eine Downhill-Strecke, 1500 m):
  - [x] 1500 m, 388 m Höhe, 26 % im Mittel, höchstens 41 %, engste Kurve 11 m, 2,9 bis 4,4 m breit. Vier Teile: Startschuss, Wurzelwald, Forststraße, Zielhang.
  - [x] Rennabfahrt statt Sprunglinie: drei Wurzelfelder, vier Felsstufen bis 2,4 m, zwei Lücken bis 8 m, drei Tables bis 3 m, Kuppen. Kein Baum auf der Fahrbahn.
  - [x] Der Autopilot kommt mit konstant 40 bis 65 km/h ohne Sturz an (2:21 bis 1:39), mit 36 km/h ist an der zweiten Lücke Schluss.
  - [x] **Echte Wurzeln** (Marco, 28.12.2026: „es hat keine wurzel-felder“): Vorher waren es nur flache Bodenwellen. Neue Hindernisart `roots` (Höhe, Länge, Anzahl) in Dateiformat und Add-on, Geometrie in `track/src/roots.rs`. Drei Felder mit 42, 48 und 22 m, zusammen rund 200 Stränge mit Rinde, quer über den Weg und verzweigt, bis 6,5 cm hoch. Jedes Rad spürt sie einzeln, die Stöße liegen bei 1 bis 2 g, ohne Sturz und ohne abzuheben. Zur Kollision dient ein flacher Buckel statt der runden Form. Das Rollen klingt dort dumpfer und lauter (Klang beurteilt Marco). Ein Netz je Feld, sichtbar ab 60 m.
  - [x] Tests in `sim/tests/trail.rs`, `start.rs` und `drift.rs`. Musik bis auf Weiteres vom Steilhang. Letzter Eintrag der Auswahl (Taste 7), die übrigen Tasten bleiben.
  - [x] Strecke gefällt („alles gut“, Marco, 28.12.2026).
  - [ ] Marco: Wurzelfelder beurteilen, Bildrate auf dem Laptop.
- **Harte Landungen** (Reglerwerte von Marco, 28.12.2026): Ein Sturz durch harte Landung kommt erst ab 20 statt 8,5 m/s Aufprall (`crash.landing_speed`), das entspricht einem freien Fall aus 20 m. Schräge, quere und auf der Nase stehende Landungen stürzen wie bisher. Auf den Trails überspringt man mit viel Tempo Landungen jetzt ungestraft, die „Luftlinie“ verzeiht dadurch mehr als bei ihrer Abnahme. Alle übrigen Bike-, Kamera- und Tonwerte sind bestätigt. Bestzeiten beginnen auf allen Trails neu.
- **Musik** (Wunsch Marco, 26.12.2026): Jeder Trail hat ein eigenes Stück, von Marco mit ElevenLabs gemacht. Originale in `quellen/musik/`.
  - [x] `content/music/<trail>.mp3`, erzeugt mit `tools/music/bake_music.py`: nahtlose Schleife auf ganze Takte, gleiche Lautheit, 128 kbit/s, 1,1 bis 1,5 MB je Stück. Lädt erst nach dem Start und nur für den laufenden Trail. Zählt nicht zum Tonbudget von 1,5 MB, aber zum Download von 20 MB.
  - [x] Zuordnung nach Tempo, Vorschlag Claude: Abschnitt 1 = „Instrumental bi…“ (70 BPM), Flowtrail = „Instrumental li…“ (174 BPM), Steilhang = „Instrumental pu…“ (170 BPM). Von Marco abgenommen (26.12.2026).
  - [x] Regler „Musik“ im Panel F2, Taste M schaltet sie mit stumm. Lautstärke von Marco eingestellt (26.12.2026, zweite Runde mit Musik): alles 2,5-mal so laut wie vorher, die Musik klar vor dem Rollen.
  - [x] Lizenz geklärt (26.12.2026, Musikbedingungen vom 09.10.2026, Starter-Tarif): Im Spiel erlaubt, ohne Namensnennung. „Studio Games“ sind ausgenommen, das betrifft nur Spiele mit Einnahmen ab 500.000 $. Die MP3s zum Herunterladen anzubieten gilt als „Music Library“ und ist verboten. Deshalb bleibt `content/music/` **dauerhaft** aus dem öffentlichen Repo, die Stücke kommen nur mit dem gebauten Spiel. Vor einer öffentlichen Veröffentlichung des Spiels die Bedingungen noch einmal lesen.
  - [x] Ohne diese Dateien läuft das Spiel ohne Fehlermeldung (27.12.2026): `game/build.rs` merkt sich beim Bauen, welche Stücke da sind, und fragt nur nach diesen. Der Browsertest kommt damit zurecht.
- **Backflip** (Wunsch Marco, 26.12.2026), einzige Ausnahme von „kein Tricksystem“. Gebaut am 27.12.2026, Fahrgefühl beurteilt Marco:
  - [x] Tricktaste E, am Gamepad B (Ost). Wirkt nur in der Luft, ein Druck ist genau eine Drehung.
  - [x] Drehtempo 460°/s, Wert `flip_rate_deg` in `content/bikes/enduro.json`, Regler im Panel F2. Weil sich die Bikedaten geändert haben, beginnen alle Bestzeiten neu.
  - [x] Die Landehilfe ruht während der Drehung. Wer zu früh aufkommt, stürzt („Kopfüber gelandet“).
  - [x] Der Blick dreht ganz mit. Ein Regler im Panel F2 beruhigt ihn bis auf ein Nicken.
  - [x] Tests in `sim/tests/flip.rs`, und `pruefen` nennt für jeden Trail die Sprünge, an denen der Flip bei 50 km/h gelingt: Abschnitt 1 Table und Double. Steilhang beide Doubles, Table, Zieldouble. Große Abfahrt Waldtable, Sprung 2, 3 und 6, Hangdouble, Zielsprung. Flowtrail keiner, dort klappt es nur an Table 2 mit zusätzlichem Absprung.
  - [x] **No-Hander** (Wunsch Marco, 27.12.2026, eigene Taste): Wer im Backflip Y hält, auf dem Controller A, lässt den Lenker los und streckt die Arme aus. Gemeint ist der untere Knopf oder ein zweiter Druck auf den rechten, denn „A“ steht auf Xbox-Controllern unten und auf Joy-Con rechts, und rechts startet den Backflip. Kurz vor Ende der Drehung greifen die Hände auf jeden Fall zu. Reine Darstellung (`game/src/cockpit.rs`), Fahrphysik und Bestzeiten bleiben gleich. Die Hände sind dafür eigene Netze, die offene Hand entsteht in `bake_cockpit.py` aus demselben Handschuh (Modell +200 KB, Texturen unverändert, kein weiterer Shader).
  - [x] **Doppelter Backflip** (Wunsch Marco, 27.12.2026): zweimal die Tricktaste, die zweite schon in der ersten Drehung drücken und halten. Bisher zählte eine Landung höchstens einen Flip, und eine kaum begonnene zweite Drehung löschte sogar den fertigen ersten. Jetzt zählt jede Drehung. Die Meldung „Doppel-Backflip!“ steht größer, in Orange und 2,5 s da, auch mit No-Hander und bei drei Drehungen.
  - [x] Dazu ein Jingle: 2,4 s Bläserfanfare, vom Spiel selbst erzeugt, also ohne Datei und Credits. Die Musik tritt solange zurück. Bei drei Drehungen klingt er höher. Lautstärke über den Regler „Effekte“.
  - [x] `pruefen` nennt die Sprünge, an denen der doppelte mit 50 km/h und Absprung gelingt: elf auf der Luftlinie, dazu der Table am Steilhang. Fahrphysik unverändert.
  - [ ] Marco: Jingle beurteilen (Klang, Lautstärke).
  - [ ] Marco: Übelkeit und Drehtempo beurteilen.
  - [x] No-Hander passt (Marco, 27.12.2026).
- **Vibration bei Sturz** (Wunsch Marco, 26.12.2026):
  - [x] Der Controller vibriert, Stärke nach Aufprall. Das Spiel meldet den Sturz an die Seite, `web/index.html` spricht die Gamepad-Schnittstelle des Browsers an. Bevys eigene Vibration tut im Browser nichts (`gilrs-core` 0.6.8). Geprüft bisher nur mit einem nachgebildeten Controller.
  - [x] Kommt am Controller an, war Marco aber zu schwach (27.12.2026). Jetzt laufen beide Motoren gleich stark mit 70 bis 100 % (vorher 40 bis 100 %, der schwache Motor nur 60 % davon), und der Stoß dauert 0,63 bis 0,9 s statt 0,34 bis 0,55 s. 100 % ist die Grenze der Browser-Schnittstelle.
  - [x] Stärke passt (Marco, 27.12.2026).
  - [x] Ersatz an der Tastatur: Beim Sturz wackelt das Bild.
- **Zieldrift mit Seitenansicht** (Wunsch Marco, 27.12.2026, gebaut am 27.12.2026): Nach dem Zieleinlauf stellt sich das Bike quer und rutscht aus. Die Kamera löst sich aus dem Helm, schwenkt um das Bike und zeigt es am Ende schräg von vorn, mit Zielbogen und Zuschauern dahinter.
  - [x] **Fahrer und Bike von außen:** selbst gebaut mit `tools/rider/bake_rider.py`, ohne fremde Modelle (635 KB Modell, 676 KB Texturen). Rad, Lenker, Hände und Unterarme kommen vom vorhandenen Vorderteil. Material der Welt, also kein weiterer Shader. Die Haltung entsteht in `game/src/rider.rs`: Arme und Beine beugen sich zwischen festen Punkten, der innere Fuß geht vom Pedal und setzt im Stand auf. Der Fahrer ist nur in der Seitenansicht eingeschaltet.
  - [x] **Drift:** läuft in `sim` von selbst ab der ersten Bodenberührung hinter der Linie. A oder D bestimmt die Seite, ohne Eingabe die Lage auf der Bahn. Das Bike steht nach 0,6 s um 82° quer und hält 7 bis 34 m hinter der Linie. Nach einem Sturz über die Linie gibt es keinen Drift. Staub und Erde fliegen von beiden Rädern in Fahrtrichtung (höchstens 192 Teilchen).
  - [x] **Kamera:** weicher Schwenk statt Schnitt, 0,7 s nach hinten, dann in 2 s um das Bike herum, über die Seite mit mehr Platz. Sie bleibt dabei innerhalb der Banden. Die Ergebnistabelle kommt 1,1 s nach dem Stillstand und steht links neben dem Bike.
  - [x] Die Zielzeit steht ab der Ziellinie fest. `sim/tests/drift.rs` prüft alle Trails mit 2 bis 20 m/s und beiden Lenkrichtungen: kein Sturz, höchstens 3,1 m neben der Mitte. Dazu 60 Zieleinläufe mit vollem Lenkeinschlag nach außen, auch dabei bleibt das Bike vor den Banden (Grenze `LANE_LIMIT` in `sim/src/bike.rs`).
  - Messung Server (Release, alles an, je zwei Läufe im Wechsel, 27.12.2026): Flowtrail 37,6/38,3 → 44,2/43,3 FPS, Steilhang 42,7/42,7 → 39,7/40,5 FPS. Ein Trail schneller, einer langsamer: Messungenauigkeit, siehe Starthütte. Der Fahrer ist unterwegs unsichtbar, die Zahl der Objekte gleich. Laptop noch offen. Größte Datei 29,21 MB.
  - [x] Zieldrift passt (Marco, 27.12.2026).
- **Starthütte** (Wunsch Marco, 27.12.2026, gebaut am 27.12.2026): Jeder Trail beginnt in einer überdachten Hütte auf einem Holzpodest, rund 1,6 m über dem Trail. Eine Rampe mit Banden führt bis 14,5 m auf den Trail.
  - [x] Entsteht wie der Zielbereich automatisch auf jedem Trail (`track/src/start.rs`), auch auf Trails aus Blender. Die Trail-Dateien ändern sich nicht. Darstellung in `game/src/start.rs`, zwei Netze, Holz und Startschild aus `tools/start/bake_start.py` (116 KB), kein weiterer Shader.
  - [x] `sim/tests/start.rs` prüft alle Trails: Das Bike steht im Countdown still, kommt ohne Sturz und ohne Abheben die Rampe hinunter, und die Banden halten es auch bei vollem Lenkeinschlag.
  - Der Autopilot ist dadurch 0,35 s schneller (Abschnitt 1: 54,58 → 54,23 s). Gespeicherte Bestzeiten bleiben gültig, sie sind nun etwas leichter zu schlagen.
  - Messung Server, Flowtrail, Mittel über alle fünf Varianten der Messfahrt: vorher 41,0, nachher 41,7 FPS, also kein Unterschied. Größte Datei 29,24 MB.
  - Dabei gelernt: Die Zahl einer einzelnen Variante schwankt auf dem Server je Bau zwischen 37 und 48 FPS, auch bei gleichem Bild. Sie wiederholt sich innerhalb eines Baus und sieht deshalb verlässlich aus. Künftig das Mittel aller Varianten vergleichen. Eine feste Zeichenreihenfolge der Materialien ändert daran nichts (ausprobiert).
  - [x] Starthütte passt (Marco, 27.12.2026).
- **Eröffnungsbildschirm** (Wunsch Marco, 26.12.2026, vorgezogen):
  - [x] Titelbild mit Spielname, Titelmusik und Auswahl der Trails. Es ist schon beim Laden zu sehen. Browser erlauben Ton erst nach einer Eingabe, deshalb zuerst „Klicken oder Taste drücken“, dann Musik und Auswahl. Bedienbar mit Maus, Tastatur und Gamepad. Aus der Fahrt geht es über die Pause zurück.
  - Bild und Auswahl stehen als HTML in `web/index.html`, der Zustand in `game/src/menu.rs`. Hinter dem Titelbild steht die Simulation.
  - Bild (`content/title/title.webp`, 262 KB) und Musik („Instrumental at“, Schleife von 44 s, 0,75 MB) hat Marco mit ElevenLabs gemacht. Beides bleibt lokal. Ohne Bild steht der Name als Text da. Ob das Bild ins öffentliche Repo darf, vor dem Einchecken anhand der Bedingungen prüfen.
  - [ ] Eventuell gesprochener Titel „Peer's Bike Simulator“. Der Name bleibt zunächst so (Marco, 26.12.2026), im Gespräch war auch „Peer's Bike Park“. Vor dem Erzeugen der Ansage noch einmal bestätigen lassen. Lizenz und Credits wie beim Ton, zählt zum Tonbudget von 1,5 MB.
- [x] **Staub und Erde an den Rädern, Stoß bei Landung und Sturz** (27.12.2026): `game/src/dust.rs`, höchstens 128 Teilchen in einem Netz. Dafür gibt es eine eigene kleine Materialart, also einen Shader mehr. Die Kamera federt bei der Landung ein und wackelt beim Sturz, Regler „Stöße“ im Panel F2.
  - Messung Server (Release, 2547 × 1145, alles an, je zwei Läufe im Wechsel). Kostet dort keine messbare Bildrate, der Start dauert so lange wie vorher. Laptop noch offen, wegen des zusätzlichen Shaders auch die Ladezeit:

  | Trail | FPS vorher | FPS nachher | 95 % vorher | 95 % nachher |
  |---|---|---|---|---|
  | Flowtrail | 39,1 und 39,5 | 39,2 und 40,0 | 50,5 und 50,0 ms | 49,5 und 49,2 ms |
  | Steilhang | 44,0 und 43,6 | 43,5 und 43,4 | 40,0 und 44,8 ms | 29,4 und 30,1 ms |
- [x] **Ladebalken** (27.12.2026): Download bis 60 %, Dateien und Strecken bis 85 %, danach läuft er langsam weiter, während die Grafik vorbereitet wird. Für diesen letzten Teil gibt es keinen echten Messwert. Trunk trägt die Größe des WASM-Moduls vor der Optimierung ein, `tools/wasm-size.sh` korrigiert sie nach dem Bau.
- **iPad mit Joy-Con** (Wunsch Marco, 28.12.2026, später als PWA vom eigenen Server). Gerät: iPad mit M1.
  - [x] Testfassung: Die Sperre für Touch-Geräte ist weg. Der erste Tipp gibt den Ton frei (Safari erlaubt ihn erst beim `click`), ein Tipp auf das Bild oder ein verlorener Controller hält die Fahrt an. Die Auswahl sagt, ob ein Controller verbunden ist, die Hilfe am Start nennt dessen Knöpfe. Lädt der Browser die Seite während der Fahrt neu, steht das danach im Titelbild. Der Dev-Build zeigt die gedrückten Knöpfe.
  - [x] Nachgestellt in Chromium mit Touch und simuliertem Controller (`e2e/ipad.mjs`). Safari selbst ist auf dem Homeserver nicht prüfbar.
  - **Rückmeldung Marco, Runde 1:** Bildrate ok. A meldet South, B East, X West, Y North, und ZR öffnet das Menü.
  - [x] Safari ordnet Knöpfe nach dem Buchstaben statt nach der Lage. Bei Nintendo-Controllern dreht die Seite das zurück. Warum ZR das Menü öffnet, erklärt Safaris Quelltext nicht, deshalb gibt es im Titelbild „Controller einrichten“: für jede Funktion einen Knopf drücken, die Belegung bleibt auf dem Gerät gespeichert.
  - **Runde 2:** ZR kommt richtig als 7 an, ZL als 6, B wird beim Einrichten nicht erkannt.
  - [x] Tasten, Tipper und Fokuswechsel direkt nach einem Knopfdruck zählen auf Touch-Geräten nicht, kurze Aussetzer des Controllers auch nicht. Ob das die Ursache war, zeigt erst das iPad. Funktionen lassen sich beim Einrichten überspringen.
  - **Runde 3:** Beim Druck auf ZR verliert die Seite den Fokus („Fokus weg“), und das löste die Pause aus.
  - [x] Auf Touch-Geräten hält ein Fokusverlust die Fahrt nicht mehr an, nur noch eine verdeckte Seite. Das Spiel holt den Fokus zurück.
  - **Runde 4:** In Safari bleibt der Fokus weg und das Spiel bekommt den Controller nicht zurück, unabhängig vom Code. **Vom Home-Bildschirm als Web-App gestartet, klappt es.** Der Weg am iPad ist also die PWA.
  - [x] Fehlersuche („Zuletzt: …“) wieder entfernt.
- **PWA und Webseite** (Wunsch Marco, 28.12.2026). Den Server richtet Marco selbst ein, von hier kommen nur die Dateien (`tools/webseite.sh`).
  - [x] Manifest, eigenes App-Symbol, Offline-Speicher mit Prüfsummen (`tools/pwa/`). Updates laden nur geänderte Dateien und werden erst angeboten, wenn sie vollständig da sind.
  - [x] Hinweis auf den Home-Bildschirm in Safari am iPad, Bildschirm bleibt während der Fahrt an.
  - [ ] Marco: Dateien auf den Server, dort auf dem iPad prüfen: Start vom Home-Bildschirm, Flugmodus, Controller, Ton.
  - [ ] Vor dem öffentlichen Link: ElevenLabs-Bedingungen für Töne und Titelbild, Impressum und Datenschutz.
- [ ] Letzte Optimierung.
- **Abnahme:** Alle Budgets eingehalten, drei fremde Testpersonen kommen ohne Hilfe ins Ziel.

## 8. Risiken

| Risiko | Gegenmaßnahme |
|---|---|
| Fahrgefühl überzeugt nicht | Phase 1 zuerst, Live-Regler, Stopp-Regel |
| Übelkeit in der Ego-Sicht | Beruhigter Horizont, Regler, Verfolgerkamera als Rückfalloption |
| Test-Build sprengt die 32 MiB je Datei (`trucks` liegt schon bei rund 29 MB) | Inhalte als eigene Dateien statt eingebettet, ungenutzte Bevy-Features abschalten, Größe ab Phase 0 prüfen |
| Lange Hänger durch Shader-Übersetzung unter Windows | Pausen je Variante messen (F6), Materialarten begrenzen, vorab hinter dem Ladebildschirm übersetzen. Zielwert: Start unter 15 s, keine Pause über 0,25 s während der Fahrt |
| Hochauflösende Bildschirme: Marcos Laptop zeichnet 6,6 Mio. Bildpunkte, gut dreimal so viele wie 1080p | Interne Auflösung begrenzen und hochskalieren, in Phase 3 |
| Öffentlicher Link liefert keine `.ktx2`-Dateien aus | Vor einer Veröffentlichung Dateiformat oder Hosting ändern |
| Integrierte GPU schafft den Wald nicht | Grafikprobe in Phase 0, Messfahrten, feste Abstrichliste |
| Naht zwischen Trailband und Gelände | In Phase 2 mit einfachen Farben lösen, nicht erst mit Texturen |
| Baummodelle zu schwer oder unpassend | Früh drei Kandidaten testen, sonst selbst in Blender bauen |
| 3 km werden eintönig oder der Bau dauert zu lange | Erst 600 m fertig bauen und den Aufwand messen. Schanzen als Bausteine, Bäume automatisch verteilt. Notfalls kürzerer Trail nach Entscheidung von Marco |
| 5 Minuten Ego-Sicht ermüden oder verursachen Übelkeit | Ab Phase 2 mehrere Minuten am Stück testen, nicht nur einzelne Sprünge |
| Umfang wächst | Ein Trail bis zum Ende von Phase 5, neue Ideen in eine Liste |

## 9. Offen, blockiert den Start nicht

1. Stimmung: Vorschlag ist Mischwald am späten Nachmittag mit leichtem Dunst.
