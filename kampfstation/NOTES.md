# NOTES – Kampfstation, Checkpoint 1 (Previz)

Stand: 2026-12-18, Nacht. Alle Uhrzeiten in **UTC** (nexus läuft auf UTC).
Ich habe die Abgabe „06:30“ als deutsche Zeit (MEZ = UTC+1) gelesen, also 05:30 UTC, und entsprechend geplant.

## Ergebnis auf einen Blick

| Datei | Inhalt |
|---|---|
| `checkpoints/cp1/cp1_previz.mp4` | ganze Kamerafahrt, 165 s, 24 fps, H.264, **960×540**, Temp-Ton (AAC) |
| `checkpoints/cp1/cp1_previz_1080p.mp4` | dieselbe Fahrt in 1920×1080 (Bonus; die 540p-Fassung ist daraus heruntergerechnet) |
| `checkpoints/cp1/cp1_still_*.png` | 5 Stills 1920×1080: Orbit, Oberfläche, Graben, Superlaser, Zerstörung |
| `scene/shot.txt` | Kamerapfad, Timing, Events, Kamerawackeln, Hero-Schiffe (`ship` in Stationskoordinaten, `shipcam` relativ zum Kamerabild) – editierbar ohne Neubau |

Neu bauen und rendern, jeweils ein Befehl (Details unten):

```
nice -n 10 uv run cmake -S engine -B build -G Ninja && nice -n 10 uv run cmake --build build -j 10
scripts/render_cp1.sh            # BACKEND=cpu für reinen CPU-Lauf
```

## Die Station: OSTRAKON

Frei erfundener Entwurf, 160 km Durchmesser. Gestaltungsmerkmale, bewusst weg von bekannten Filmvorbildern:

- **Sechs Meridian-Rippen** (Kühl-/Tragrippen, 2,6 km breit) laufen vom Süden bis zur Krone und gliedern die Kugel wie Segmente.
- **Breitengrad-Rillen** alle 10° bis ±50°.
- **Krone statt Schüssel:** Die Waffe ist kein Hohlspiegel. Sechs geneigte Emitter-Türme (15 km hoch) stehen im Ring um eine Polbohrung. Ihre Strahlen treffen sich 32 km über dem Pol, und von dort geht der Hauptimpuls entlang der Stationsachse zum Planeten.
- **Kielnabe am Südpol:** sechseckiges Plateau mit Speichen und blau glühendem Antriebsschacht.
- **Äquatorgraben** (800 m breit, 1,2 km tief) mit Brücken, Laufstegen, Rohrsträngen, Lichtbändern, Lauflichtern am Boden und Schiffsverkehr in sieben Spuren.
- **Farbe des Superlasers:** violett-weiß.

Planet: eigener prozeduraler Erdtyp-Planet (Radius 2800 km, 12 000 km entfernt), mit Kontinenten, Wolken, Atmosphärensaum und Stadtlichtern auf der Nachtseite.

## Wo hinschauen (Timecodes)

| Zeit | Akt | Worauf achten |
|---|---|---|
| 0–24 s | Orbit | Silhouette, Kielnabe, Rippen, Stadtlichter auf der Nachtseite, Orbitverkehr (Lichtpunkte), ein 5-km-Träger mit zwei Begleitern fliegt vor der Kamera her zur Station und schrumpft dabei zum Punkt (Maßstab) |
| 24–54 s | Abstieg | exponentieller Anflug 450 km → ~600 m, Detail wächst kontinuierlich aus der Fläche (kein Umspringen) |
| 54–62 s | Oberfläche | Blockstädte, Rohrbündel, Graben taucht als Schlucht auf |
| 62–89 s | Graben | Tempo, Brücken, Lichtbänder, Gegenverkehr, Kamerawackeln |
| 89–112 s | Enthüllung | Steigflug aus dem Graben, Station füllt wieder das Bild, Krone taucht über dem Horizont auf |
| 112–129 s | Superlaser | Laden (Türme leuchten auf), 121 s Konvergenz, 126,5 s Feuer, 129 s Einschlag |
| 129–165 s | Zerstörung | Risse glühen, ab 130,6 s brechen Krustenschollen weg, Feuerkern, Staubwolke, Trümmerpartikel; Schlussbild: Türme als Silhouette vor dem Trümmerfeld |

## Bekannte Lücken (Checkpoint 1)

- **Zerstörung:** Die Schollen entstehen aus 56 Voronoi-Kegelzellen und fliegen rein radial auseinander. Aus der Achsensicht wirkt das blütenförmig und zu regelmäßig. Es fehlen kleinere Brocken in der Geometrie (bisher nur als Lichtpunkte), Staub, Gasschweife und ein volumetrischer Feuerball.
- **Ein Sample pro Pixel bei 1080p** (außer bei schneller Bewegung): Die 540p-Fassung ist dadurch effektiv vierfach überabgetastet, die 1080p-Fassung flimmert in ruhigen Passagen an feinen Greebles. Bewegungsunschärfe gibt es nur adaptiv, dort wo sich das Bild schnell bewegt: Abstieg, Graben, Steigflug.
- **Graben:** Die Schatten sind hart, und die Wand auf der Schattenseite ist dunkel. Lichter werfen kein echtes Licht, nur eine Näherung über die Höhe der Lichtbänder. Die Verkehrsschiffe sind einfache SDF-Körper ohne eigene Details.
- **Oberfläche:** Alle Greebles sind quaderförmig (plus Rohre). Es fehlen Kuppeln, Antennen, Hangars, Fenstertexturen in der Nähe und Leitungsnetze. Die Bezirke variieren nur in der Dichte.
- **Planet:** Wolken und Kontinente sind Rauschfelder ohne Höhenrelief, die Atmosphäre ist stilisiert (kein physikalisches Streumodell).
- **Kamera:** Die Bodenfreiheit-Automatik hebt die Kamera kurz vor dem Graben (58,5–61,5 s) um bis zu 450 m über hohe Blockstapel am Grabenrand. Das wirkt wie ein Hüpfer über ein Hindernis, war aber so nicht geplant. In CP2 sollte der Pfad dort direkt mit genug Abstand geschrieben werden.
- **Ton:** reine Synthese, ohne Musik. Die Vorbeiflug-Akzente sitzen exakt auf den Brückendurchflügen und nahen Schiffspassagen (aus dem Kamera-CSV), sind aber klanglich noch einfach (gefiltertes Rauschen).
- **Orbit-Komposition:** Planet und Station stehen recht mittig übereinander, der Bildaufbau ist noch nicht final.

## Entscheidungen und Begründungen

1. **Eigene SDF-Raymarching-Engine statt Rasterisierung oder Pfadtracer.** Nur ein SDF erlaubt *kontinuierliches* LOD ohne Mesh-Wechsel. Jede Detailoktave der Greebles wird abhängig vom Pixel-Footprint (`fp = Distanz × Pixelwinkel`) eingeblendet: Ihre Höhe wächst stufenlos von 0 auf den vollen Wert, zwischen etwa 2,5 und 8 Pixeln Größe. Ein Umspringen von Geometrie gibt es deshalb nicht, und die Bild-zu-Bild-Differenz des Entwurfslaufs zeigt auch keine Sprünge. Texturterme (Paneelfugen, Fenster, Beacons, Stadtglühen) werden ebenfalls nach Footprint gefiltert und gehen in der Ferne in ihren Mittelwert über.
2. **Ein Kernel für CPU und GPU.** `engine/shaders/kernel.glsl` ist in einer gemeinsamen Teilmenge von GLSL und C++ geschrieben. Für C++ stellt `engine/src/glsl.h` die GLSL-Typen und -Funktionen bereit, für die iGPU kompiliert `glslangValidator` denselben Code zu SPIR-V. So sind CPU und iGPU direkt vergleichbar und liefern dasselbe Bild (gemessen: mittlere Abweichung 0,0–2,8 von 255).
3. **Präzision:** float reicht. Bei 80 km Radius sind das etwa 5 mm Auflösung, für Paneele im Meterbereich genügt das.
4. **Maßstab und Lesbarkeit:** Schiffe (35–150 m im Graben, 250–350 m über der Oberfläche, Träger 5 km und Begleiter 0,9 km im Orbit), Fensterraster (4,2 × 3,6 m), Lichtbänder, Brücken und der Planet dienen als Größenreferenzen. Die Kamerahöhe wird logarithmisch interpoliert, die Annäherung wirkt deshalb gleichmäßig über fünf Größenordnungen („die ganze Distanz zurücklegen“).
5. **Kamerapfad als Datendatei** (`scene/shot.txt`): Keys mit Breite, Länge, Höhe, Ziel, Bildwinkel, Roll und Up-Modus. Die Interpolation ist eine Hermite-Spline mit nicht-uniformen Zeiten und begrenztem Überschwingen. Die Events (charge, converge, fire, impact, breakup) und das Kamerawackeln stehen in derselben Datei.
6. **Automatische Bodenfreiheit:** Vor dem Rendern wertet der Host den SDF entlang des Pfads auf der CPU aus und hebt die Kamera bei Bedarf radial an. Die Anhebung wird über ±0,5 s geglättet, die Kamera fliegt also nie in Geometrie.
7. **Rendern in 1080p, Abgabe in 540p.** Die iGPU war schnell genug, um intern 1920×1080 zu rendern. Die 540p-Fassung ist das herunterskalierte Ergebnis (Lanczos), also vierfach überabgetastet und deutlich ruhiger als ein natives 540p.
8. **Postprocessing auf der CPU,** parallel zur GPU (Pipelining, 4 Threads): Lichtpunkte mit Bewegungsstreifen und Tiefentest (Orbitverkehr, Trümmer), mehrstufiger Bloom, ACES-Tonemapping, leichte Farbkorrektur, Vignette und Korn.
9. **Ton vollständig synthetisiert** (`scripts/audio.py`, numpy). Es gibt deshalb keine Lizenzfragen. Der Whoosh folgt der „gefühlten Geschwindigkeit“ (Geschwindigkeit / Höhe) aus dem Kamera-CSV, Riser, Konvergenz-Schläge, Entladung und Einschlag hängen an den Events aus `shot.txt`.
10. **Werkzeuge nur im User-Space:** cmake, ninja, ffmpeg (über `imageio-ffmpeg`) und numpy kommen per `uv add` ins uv-Projekt. Es gab kein `sudo` und keine Systemänderungen. Alle Jobs liefen mit `nice -n 10` und höchstens 10 Threads, die Dienste auf nexus blieben unberührt.
11. **Adaptive Bewegungsunschärfe** (Durchgang 2): Pro Frame wird die Bildbewegung in Pixeln geschätzt, aus Kamerageschwindigkeit relativ zur Höhe plus Drehung. Daraus ergeben sich 1–4 Teilbilder über einen 180°-Verschluss. Ruhige Passagen kosten so nichts extra, der Graben wird glatter und liest sich schneller.
12. **Zwei Durchgänge:** Durchgang 1 (1 Sample, um 01:03 fertig) war die Sicherung. Durchgang 2 (01:06–02:29) bringt Bewegungsunschärfe, Träger und Begleiter im Opening, Staubwolke und Trümmerpartikel in der Zerstörung sowie synchronen Ton. Nach der Sichtung (Kontaktabzug im Vergleich, Bilddifferenz ohne Sprünge außer dem gewollten Feuerblitz bei 126,5 s) ist Durchgang 2 die Abgabe. Durchgang 1 liegt als Rückfall unter `work/cp1/pass1_out/`. Die Tonspur von Durchgang 2 wurde nachträglich ersetzt, denn der Lauf hatte noch ein Binary ohne Brücken-Spalte im Kamera-CSV benutzt. Das Video habe ich dafür nur kopiert, nicht neu encodiert.

## Recherche (≈ 20 min): Vergleich der Ansätze

| Ansatz | Beispiele | Für uns |
|---|---|---|
| **A: CPU-SDF-Raymarcher** (std::thread/OpenMP, optional SIMD) | [cppraymarch](https://awesome.ecosyste.ms/projects/github.com%2Fcschladetsch%2Fcppraymarch), [depthop](https://www.github.com/disconcision/depthop), [CPU-RTRM](https://github.com/MadEqua/CPU-RTRM) | Ein einfaches Modell, unbegrenzte Detailtiefe und kontinuierliches LOD sind leicht machbar. Nachteil: Auf 6 Kernen ist das langsam (gemessen 2–4 s pro Frame im Graben bei 540p). |
| **B: SDF-Raymarching auf der GPU** (Shadertoy-Stil, Domain Repetition) | [Inigo Quilez: Domain Repetition](https://iquilezles.org/articles/sdfrepetition), [Raymarching SDFs](https://iquilezles.org/articles/raymarchingdf), [ProcSDF](https://github.com/angad-k/ProcSDF) | Gleiches Modell wie A, aber parallel auf der iGPU. Greebles entstehen über per Zelle variierte Domain Repetition. |
| **C: Mesh-basiert** (Voronoi-Fraktur und Rigid Bodies mit Bullet, vorberechnete Atmosphäre nach Bruneton) | [Bruneton, precomputed atmospheric scattering](https://ebruneton.github.io/precomputed_atmospheric_scattering), [Voronoi (Fortune)](https://github.com/Wollnashorn/Voronoi), [TSBK03: Voronoi-Fraktur + Bullet](https://iriskotsinas.github.io/static/TSBK03_projektrapport-247b063190c96a39460fe3d939976d2e.pdf) | Physikalisch die beste Qualität. Allerdings braucht dieser Weg einen Mesh-LOD-Wechsel (sichtbares Umspringen), viel Speicher und deutlich mehr Bauzeit. Für eine Nacht zu riskant. |

**Wahl: A+B als ein Kernel.** Das Modell aus A ist für kontinuierliches LOD und eine eigene Station am besten geeignet. B bringt die Geschwindigkeit. Mit einem gemeinsamen Kernel bleibt die CPU als Rückfallebene erhalten. Aus C stammen nur Ideen: Die Fraktur ist eine Voronoi-Zerlegung, aber direkt im SDF (Kegelzellen, radial versetzt, mit Taumeln). Die Atmosphäre ist ein stilisierter Saum statt Bruneton-LUTs. Externe Bibliotheken nutzt die Engine nicht: nur Vulkan-Loader und die Standardbibliothek.

## iGPU

**Erreichbarkeit:** ja. `/dev/dri/renderD128` (Gruppe `render`) ist vorhanden, `vulkaninfo --summary` meldet *AMD Radeon Graphics (RADV RENOIR)*, Mesa 26.2.4, Vulkan 1.4, Treiber radv. Meine Shell kannte die neue Gruppe noch nicht, deshalb laufen alle GPU-Befehle über `sg render -c "…"`. Fehler gab es keine, und ich habe nichts am System geändert.

**Messung bei gleicher Auflösung**, nur Raymarching (Postprocessing läuft in beiden Fällen auf der CPU). Es ist derselbe Kernel mit identischem Bild: Die mittlere Abweichung zwischen CPU- und GPU-Bild liegt bei 0,0–2,8 von 255, die Unterschiede sitzen nur an einzelnen Greeble-Kanten (float-Rundung von sin/atan).

| Stelle | 540p CPU (10 Thr.) | 540p iGPU | Faktor | 1080p CPU (10 Thr.) | 1080p iGPU | Faktor |
|---|---|---|---|---|---|---|
| Orbit (t=8 s) | 0,059 s | 0,010 s | 5,9× | 0,255 s | 0,030 s | 8,5× |
| Graben (t=74 s) | 3,90 s | 0,244 s | 16× | 18,5 s | 1,03 s | 18× |
| Zerstörung (t=140 s) | 0,301 s | 0,036 s | 8,4× | 1,37 s | 0,104 s | 13× |

**Entscheidung: Renderlauf auf der iGPU.** Sie ist 6–18× schneller als die CPU, also deutlich mehr als die geschätzten 2–4×. Gerade die teuren Stellen (Graben, Oberfläche) profitieren am stärksten. Ein Grund für den großen Abstand: Der CPU-Pfad rechnet skalar ohne SIMD. Mit gezielter AVX2-Vektorisierung ließe sich der Abstand vermutlich auf 4–8× verkleinern, die iGPU bliebe trotzdem vorn. Durch den Vorsprung konnte ich intern in 1080p statt 540p rendern und die 540p-Abgabe daraus herunterrechnen.

Belastung: Die GPU rechnet, die CPU macht parallel nur das Postprocessing (Bloom, Lichtpunkte, PNG/PPM, maximal 4 Threads). Beide sind also nie gleichzeitig voll ausgelastet. Die iGPU-Frames werden in Streifen von 48 Zeilen abgeschickt, damit keine einzelne Submission in den GPU-Watchdog läuft. Die CPU bleibt als Rückfall nutzbar (`BACKEND=cpu scripts/render_cp1.sh`).

**Hochrechnung finales Rendern:** siehe den nächsten Abschnitt. Kurz: In CP1-Qualität dauert 1080p auf der iGPU etwa eine halbe Stunde, auf der CPU fast 7 Stunden.

## Gemessene Sekunden pro Frame

Einzelmessungen siehe die Tabelle im Abschnitt iGPU (540p und 1080p, CPU und iGPU).

Ganzer Film, Durchgang 1 (1080p, iGPU, 1 Sample pro Pixel), gemessen aus `work/cp1/render.log`:

| Akt | Frames | mittlere s/Frame (GPU-Raymarch) | Summe |
|---|---|---|---|
| Orbit 0–24 s | 576 | 0,038 | 0,4 min |
| Abstieg 24–54 s | 720 | 0,191 | 2,3 min |
| Oberfläche 54–62 s | 192 | 0,995 | 3,2 min |
| Graben 62–89 s | 648 | 1,214 | 13,1 min |
| Enthüllung 89–112 s | 552 | 0,225 | 2,1 min |
| Superlaser 112–129 s | 408 | 0,069 | 0,5 min |
| Zerstörung 129–165 s | 864 | 0,139 | 2,0 min |
| **gesamt** | **3960** | **0,356** | **23,5 min** (Wanduhr inkl. Postprocessing und Schreiben: 31 min) |

Ganzer Film, **Durchgang 2 = abgegebene Fassung** (1080p, iGPU, adaptive Bewegungsunschärfe mit 1–4 Teilbildern), gemessen aus `work/cp1_pass2.log`:

| Akt | mittlere Teilbilder | mittlere s/Frame (GPU-Raymarch) | Summe |
|---|---|---|---|
| Orbit 0–24 s | 1,00 | 0,052 | 0,5 min |
| Abstieg 24–54 s | 1,88 | 0,453 | 5,4 min |
| Oberfläche 54–62 s | 3,58 | 3,58 | 11,5 min |
| Graben 62–89 s | 3,98 | 4,81 | 51,9 min |
| Enthüllung 89–112 s | 1,90 | 0,531 | 4,9 min |
| Superlaser 112–129 s | 1,53 | 0,103 | 0,7 min |
| Zerstörung 129–165 s | 1,00 | 0,133 | 1,9 min |
| **gesamt** | 1,85 (2223× 1, 569× 2, 298× 3, 870× 4) | **1,16** | **76,8 min** (Wanduhr Frames 79 min, mit Ton, Encode und Stills 83 min) |

Ein Teilbild im Graben kostet bei Durchgang 2 etwa 1,2 s, genauso viel wie ein Frame in Durchgang 1. Die Bewegungsunschärfe skaliert also linear mit der Zahl der Teilbilder.

## Hochrechnung finales Rendern auf nexus

Grundlage sind die gemessenen GPU-Zeiten für 1080p (Durchgang 1: 23,5 min, Durchgang 2: 76,8 min) und die gemessenen CPU/GPU-Faktoren pro Akt. 4K rechne ich mit dem 4-fachen der Pixel. Für die finale Qualität nehme ich etwa 8× die Kosten pro Frame von CP1 an: 4 Samples pro Pixel bzw. Teilbilder für AA und Bewegungsunschärfe, dazu reichere Beleuchtung, also weiche Schatten, Lichtwurf der Arbeitsleuchten und volumetrische Explosion (etwa 2×).

| Variante | iGPU | CPU (10 Threads) |
|---|---|---|
| CP1 Durchgang 1 (1 Sample), 1080p | **≈ 0,5 h** (gemessen 31 min) | ≈ 6,7 h |
| CP1 Durchgang 2 (adaptive Bewegungsunschärfe), 1080p | **≈ 1,4 h** (gemessen 83 min) | ≈ 20 h |
| CP1 Durchgang 1, 4K | ≈ 2 h | ≈ 27 h |
| CP1 Durchgang 2, 4K | ≈ 5,5 h | ≈ 3,5 Tage |
| Final (≈ 8× CP1), 1080p | **≈ 4 h** | ≈ 54 h |
| Final (≈ 8× CP1), 4K | **≈ 16 h** | ≈ 9 Tage |

Folgerung: Ein finales 1080p passt auf der iGPU in eine Nacht. 4K braucht etwa zwei Nächte, aufgeteilt über `--start/--end`; die Frames lassen sich dank Wiederaufnahme beliebig stückeln. Den Graben (55 % der Zeit) lohnt es sich vorher zu optimieren, etwa mit Cone-Marching oder vereinfachter Fernsicht auf die Wände.

## Temp-Ton und Lizenzen

Alle Klänge sind in `scripts/audio.py` aus Sinus und Rauschen synthetisiert. **Es wurden keine Samples verwendet**, also gibt es keine Drittlizenzen. Werkzeuge: numpy (BSD-3-Clause), ffmpeg über imageio-ffmpeg (die mitgelieferte ffmpeg-Binary steht unter GPL, wird aber nur als Werkzeug zum Encodieren aufgerufen und nicht mitverteilt).

## Vorschlag für Checkpoint 2

Priorität nach Wirkung auf den Gesamteindruck:

1. **Zerstörung neu aufbauen** (größte Lücke): Fraktur in zwei Ebenen, also große Krustenschollen plus kleinere Brocken als SDF-Instanzen in einer expandierenden Kugelschale. Dazu ein volumetrischer Feuerball und Staub über ein Raymarching-Medium mit Rauschdichte, Gasschweife, Lichtwurf des Feuerballs auf die Station und eine Kamera, die schräg statt axial auf die Explosion schaut.
2. **Lichttransport:** weiche Schatten für Flächenlichter im Graben, Lichtwurf der Lichtbänder und Schiffstriebwerke auf die Wände (Many-Light-Sampling), Ambient Occlusion über mehrere Skalen, Reflexionen auf Metallflächen.
3. **Mehr Greeble-Vokabular:** Kuppeln, Antennen, Hangaröffnungen mit Innenlicht, Kühlrippenfelder, Leitungsnetze entlang der Bezirksgrenzen, Fensterbänder als echte Geometrie in der Nähe. Bezirke mit eigenem Charakter (Industrie, Wohnen, Waffen), damit die Fläche nah nicht gleichförmig wirkt.
4. **Schiffe:** zwei bis drei detaillierte Hero-Designs mit Triebwerksfahnen, Formationsflüge im Graben, Gegenverkehr, der knapp an der Kamera vorbeizieht.
5. **Bildqualität:** 2–4 Samples pro Pixel mit Blue-Noise-Jitter für 1080p, temporales Filtern, Bewegungsunschärfe überall (in CP1 adaptiv nur bei schneller Bewegung), Linsenreflexe beim Feuern.
6. **Planet:** Höhenrelief, physikalischere Atmosphäre (Rayleigh/Mie-Single-Scattering mit wenigen Samples), Wolkenschatten.
7. **Ton:** Musik-Layer (eigene Komposition), Foley pro Brücke und Schiff aus dem Kamera-CSV, räumliche Panoramen.
8. **Schnittfreiheit absichern:** Kamerapfad-Editor (Vorschau-Kontaktabzug mit `scripts/sheet.sh` ist da). Im nächsten Schritt kommt ein interaktiver Low-Res-Viewer auf der iGPU (heute ~25–60 fps bei 480×270 möglich).

## Reproduzieren

```
# einmalig: Abhängigkeiten (User-Space, uv-Projekt)
uv sync
# Build (C++20, Vulkan-Header/Loader und glslangValidator sind auf nexus vorhanden)
nice -n 10 uv run cmake -S engine -B build -G Ninja -DCMAKE_BUILD_TYPE=Release
nice -n 10 uv run cmake --build build -j 10
# kompletter Checkpoint (Frames → Ton → Encode → Stills), ≈ 85 min auf nexus; bricht er ab, einfach neu starten
scripts/render_cp1.sh            # MBLUR=1 für Fassung ohne Bewegungsunschärfe (≈ 35 min)
# Einzelbild / Messung / Kontaktabzug
sg render -c "./build/ksr still --backend gpu --t 74 --w 1920 --h 1080 --out x.ppm"
sg render -c "./build/ksr bench --backend both --times 8,74,140 --w 960 --h 540"
scripts/sheet.sh /tmp/sheet.png "0,30,60,90,120,150"
```

GPU-Befehle laufen über `sg render -c "…"`, solange die Shell die neue Gruppe `render` nicht kennt. Nach einem Neu-Login ist das nicht mehr nötig.
