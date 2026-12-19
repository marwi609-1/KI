# PROGRESS – Kampfstation (Checkpoint 1 und 2)

Stand: 2026-12-19 – **CP2 abgeschlossen und abgenommen**. Projekt liegt jetzt im Monorepo github.com/marwi609-1/KI, Ordner `kampfstation/` (PR #3, Merge-Commit 073e293)

## Erledigt
- AUFTRAG.md abgelegt (Commit 0f01882)
- Engine `ksr` (C++20 + Vulkan compute): ein Kernel für CPU und iGPU
- Durchgang 1 (1 Sample, 1080p) fertig um 01:03 → Rückfall in `work/cp1/pass1_out/` (gelöscht, siehe unten)
- Durchgang 2 (adaptive Bewegungsunschärfe, Schiffe im Opening, Staubwolke, synchroner Ton) fertig um 02:29 → **Abgabe in `checkpoints/cp1/`**
  - `cp1_previz.mp4` 960×540, 24 fps, H.264+AAC, 165 s; `cp1_previz_1080p.mp4`; 5 Stills 1920×1080
- Messreihe CPU vs. iGPU, Hochrechnung, Notizen → NOTES.md

## CP2 (entwickelt auf Branch `cp2`, seit 2026-12-19 in `main`, Stand 26b3bf2)
- [x] 1. Zerstörung neu (Commit c97a2ed + Folgecommit):
  - 64 echte Voronoi-Zellen (12 Nachbarebenen) mit Hüllkugeln: keine abgeschnittenen Splitter mehr
  - zweistufige Fraktur (2 Krustenschollen + dicker Körper je Zelle), eigene Bewegung je Teil, seitliche Drift (keine „Blüte“ mehr in der Achsensicht)
  - volumetrischer Feuerball (Fäden) und Staubstrahlen mit Absorption, Feuerlicht auf den Brocken, glühende Bruchkanten, Magma mit erkalteter Kruste
  - stetiger Übergang beim Aufbrechen (Einschlagfleck und Atmosphäre blenden aus), weicher Stoßwellenrand
  - Schlussbild: Ziel 65 km, Bildwinkel 82° (Trümmer oben, Türme unten)
  - Messung 1080p iGPU: 0,2–0,95 s/Frame im Akt 5; 540p-Clip `work/cp2/destr540.mp4`, Bilddifferenz ohne Sprünge
  - Falle: mehr als 5 überlappende Hüllkugeln → überzählige Kandidaten werden verworfen (kein Schrittlimit, sonst Scheintreffer)
- [x] 2. Lichttransport im Graben:
  - Graben als unendlich langer Kasten im Querschnitt: exakte 2D-Sichtfaktoren für Himmel, sonnenbeschienenes Wandband und Bodenfläche (diffuse Rückstrahlung), Fensterglühen beider Wände
  - Lichtbänder als Linienlichter (8 Stück), Bodenbaken als laufende Punktlichter, Triebwerke des Grabenverkehrs als Punktlichter – alle analytisch, kein Rauschen
  - weiche Schatten dieser Flächenlichter: ein weiter Kegel-Schattenstrahl zur dominanten Lichtrichtung
  - AO über mehrere Skalen (Pixelfußabdruck + 12 m/50 m + Himmelssichtfaktor des Grabens)
  - Spiegelungen auf polierten Paneelen/Brücken: Reflexionsstrahl gegen den Grabenkasten, Rauigkeit verwischt Lichtbänder und Baken
  - Kosten: 1080p iGPU Graben 1,27–1,69 s/Frame (vorher 1,04–1,44, +20 %); 540p-Clip `work/cp2/trench540.mp4`, keine Sprünge
  - Konstanten TW_ALB, TSTRIP_K, TENGINE_K … oben in „trench light transport“ im Kernel
- [x] 3. Greeble-Vokabular:
  - Bezirke (13-km-Raster, am Äquator zentriert): gemischt, Wohnen, Industrie, Verteidigung, Docks – eigene Formen, Farbstimmung, Fensteranteil, Fern-Glühen
  - Formen: Wohnterrassen mit Fensterschlitzen (nur nah), Kühlrippenfelder, Tankpaare, verrußte Schornsteine mit glühender Mündung, Kuppeln auf Trommeln (exakte Kugelkappe), Antennenmasten mit rotem Blinklicht (nur solange breiter als ein Pixel), Hangarhallen mit beleuchtetem Inneren
  - Versorgungstrassen an allen Bezirksgrenzen: Hauptrohr + zwei Nebenrohre mit Sätteln; typspezifische Geometrie wird in der Trasse weggeschnitten → SDF bleibt stetig
  - Regie: Landezone am Graben = Industrie, Grabenausgang = Docks (`districtAt`, Zeile 0 Spalten 19/20)
  - Fehler aus CP1 behoben: Schattenstrahlen werteten Hilfsflächen als Hindernis (Deckel über der Hülle, Hüllkugel, Schranke des Grabenverkehrs, Wandrelief über der Grabenkante) → falsche Halbschatten, Bänder auf glatten Flächen, Phantomschatten auf Brücken. Hülle und Graben sind dadurch heller und sauberer
  - Kosten 1080p iGPU: Hülle 0,17–0,94 s/Frame (vorher 0,11–0,50), Graben 1,57–1,68 s/Frame; Clips `work/cp2/hull540_descent.mp4`, `work/cp2/hull540_exit.mp4` ohne Sprünge
  - bekannt: Vorschau in 480×270 zeigt die Station im Orbit gesprenkelt (gab es schon in CP1; 1080p sauber)
- [x] Fehlerbehebung „Hintergrund scheint durch“ (Hinweis Marco, Screenshot aus `hull540_exit` bei 89 s):
  - Ursache 1 (seit CP1): Strahlen liefen ins Schrittlimit (220) und wurden als Himmel gezeichnet. In CP1 bis 26 % der Strahlen bei 58–61 s (Grabeneinflug) und 56 % bei 89 s (Grabenausgang) – **das abgegebene CP1-Video zeigt dort Sterne durch Graben und Hülle**. Hauptursache (Grabenschranke über der Kante) war schon im Greeble-Commit behoben.
  - Ursache 2 (seit CP1, durch die Dock-Hallen verstärkt): Greebles stapeln spaltenweise; neben einer hohen Plattform sieht die Distanzfunktion die Aufbauten darauf nicht → Überschießen bis 40 m in feste Geometrie → Sägezähne, schwarze Keile, Schlieren.
  - Fix: Rückverfolgung (Bisektion) wenn ein Schritt tief in Geometrie landet; Sicherheitsnetz: Strahl ohne Schritte, aber nah an einer Fläche → schattieren statt Himmel; Standard-Schrittlimit 300 statt 220.
  - Scanner (alle 6 px, jede Sekunde des Films): verbleibende Himmelslöcher ~5 von 14 400 Strahlen je Bild, nur an der Horizontsilhouette
  - Entscheidung Marco (18.12.): CP1-Video wird **nicht** neu gerendert, bleibt wie abgegeben
  - verworfen: schrittbegrenzende Schranke über Plattformkanten (zu pessimistisch, bis 10 % der Strahlen im Limit)
- [x] 4. Hero-Schiffe
  - drei eigene Entwürfe im Kernel (`sdHero`, Klasse 2 Ringläufer mit Ringtriebwerk, 3 Pflugfregatte mit Hammerbug und X-Radiatoren, 4 Lastträger mit Fachwerk, Frachttrommeln, Radiatorflügeln); Detail blendet nach Pixelgröße ein
  - eigenes Shading (Lackierungen, Paneelfugen, Fenster, Positionslichter), Triebwerksfahnen als analytisches Volumen mit Schockdiamanten, Triebwerke beleuchten Hülle/Graben, Schiffe werfen Schatten
  - `scene/shot.txt`: `hero`/`hkey`/`wing` – Viererformation taucht vor der Kamera in den Graben (58–77 s), Fregatte im Gegenverkehr (79 s, ~290 m), Ringläuferpaar im Nahvorbeiflug (82,5 s, ~30 m), Lastträger mit Geleit über der Hülle (Enthüllung, ab ~92 s)
  - Ton: Triebwerk des lautesten Schiffs mit Doppler und Panorama (`scripts/audio.py`, camdump-Spalten `hero*`)
  - CPU/GPU-Abgleich: mittl. Abweichung ~1/255
- [x] 5. Bildqualität
  - `--spp N`: mindestens N Samples pro Pixel, jedes mit eigener Zeit im 180°-Verschluss (Bewegungsunschärfe überall) und eigenem Subpixelversatz (R2-Folge, pro Pixel per Interleaved-Gradient-Noise verschoben → blue-noise-artige Fehlerverteilung, keine Textur nötig); bei schneller Bewegung weiter adaptiv bis `--mblur` (Schiffe 2×)
  - `--taa` (nur `render`): vorheriges Bild über Tiefe + Kameras reprojiziert, Catmull-Rom, Varianz-Clipping in YCoCg der tonkomprimierten Farbe, Gewicht 0,25 – bei großer Bildbewegung bis 0,81 (Verschluss glättet dort schon); nach Wiederaufnahme/Lücke 4 Vorlauf-Frames
  - Linsenreflexe im Post: Schwelle HDR 10 (Hülle bleibt < ~8, Strahlen ~70) → erscheinen nur beim Laden/Feuern/Einschlag, ohne Zeitsteuerung; 6 Geisterbilder (an der Mitte gespiegelt, defokussiert, leichte Farbaufspaltung), Halo, sechsstrahliger Blendenstern
  - Messung 540p, 24 Frames, Abweichung zur Referenz mit 16 spp (8-Bit-Mittel) / Flimmern (2. zeitl. Differenz):
    - Abstieg 37 s: CP1-Modus (mblur 4) 5,20 / 25,1 · spp 4: 2,72 / 18,7 · spp 4 + TAA: 2,24 / 15,2 (Referenz 17,3)
    - Graben 70 s: 3,14 / 19,4 · 2,62 / 19,0 · 2,42 / 17,1 (Referenz 17,9)
    - Orbit 10 s: 0,90 / 4,1 · 0,46 / 3,7 · 0,63 / 3,1 – TAA hier minimal weicher als nötig (beide Werte klein)
  - Aufwand: Mittel über 20 Zeitpunkte 0,70 s/Frame bei 540p mit spp 4 → 1080p ganzer Film ≈ 3,1 h + ~10 min TAA/Post
  - CPU/GPU-Abgleich mit Jitter: mittl. Abweichung 0,75/255
  - Kontrollclips mit Ton: `work/cp2/quality/fire540.mp4` (121–132 s), `work/cp2/quality/desc540.mp4` (35–46 s); keine Sprünge außer dem Feuer-Ereignis selbst
  - Nachtrag (bei Punkt 6 bemerkt): Halo-Ring beim Feuerball war ein kräftiger roter Bogen → Stärke 0,007, Farbaufspaltung 1,2 %
- [x] 6. Planet
  - Maßstab im Film: 360–590 px Scheibe, 10–16 km/px → Relief wirkt über Schattierung, Atmosphäre ist am Rand wenige Pixel dick
  - Höhenfeld: Kontinentsockel + Faltengebirge (Ridged Noise in Gebirgsgürteln), Oktaven nach Pixelgröße, Normale aus dem Höhengradienten (Relief ×4 überhöht)
  - Biome aus Feuchte/Breite/Höhe (Wüste in den Subtropen, Steppe, Wald, Tundra, Fels, Schnee, Meereis); eigene gekippte Rotationsachse, weil die Kamera sonst auf den Südpol blickt
  - Wolkenschicht in 9 km Höhe: eigener Kugelschnitt (Parallaxe am Rand, Wolken über dem Horizont), Klimabänder, gebogene Cirrus-Streifen, Selbstverschattung, **Schatten auf dem Boden** (Sonnenstrahl bis zur Wolkenschicht, lang an der Tag-Nacht-Grenze)
  - Atmosphäre: Single Scattering Rayleigh (H 9 km) + Mie (H 1,6 km, g 0,76), 16 Samples Sicht / 6 zur Sonne, Planetenschatten, Sonnenlicht am Boden gefiltert (rötliche Tag-Nacht-Grenze), Himmelslicht; dünnt nach dem Zerbrechen aus, Hitzeglühen vom Einschlag
  - Ozean: Sonnenglanz mit Fresnel, Rauigkeit nach Wind
  - Fernkugel-Schnitt über den Punkt größter Annäherung (`raySphereFar`), weil b²−c bei 12 000 km in float am Rand ~10 km² Fehler hat
  - Übergang intakt → Bruchstücke (130,6 s) ohne Helligkeitssprung; Planetenbilder weiterhin ~0,04–0,05 s/Frame bei 1080p
  - CPU/GPU: Planet identisch (Abweichungen nur am bekannten Subpixel-Flirren der fernen Station bei 480×270)
- [x] 7. Ton (`scripts/sound.py`, CP1-Ton `scripts/audio.py` unverändert auf Abgabestand)
  - neue ksr-Daten: `ksr shipdump` (jedes hörbare Schiff pro Frame: Klasse, Länge, Abstand, Annäherung, Azimut/Elevation, Schub; Grabenverkehr als einzelne Schiffe mit stabiler id), camdump-Spalten `trench,tz,depth,latright,bridgeseed`
  - Musik, eigene Komposition in d-Moll: Motiv D–C–F–E–B–A (lang-kurz-lang, Tritonus-Fall E→B, endet auf der Dominante); bewusst ohne Quintsprung-Anfang, Halbton-Ostinato oder Dies-irae-Kontur. Akte: Orbit (Flächen, Glockenfragmente) → Abstieg (Horn stellt Motiv vor, dann einen Ton höher) → Graben (Ostinato 3+3+2 bei 120 BPM, Takte auf die Einfahrt ausgerichtet, Trommeln, Horn-Fragmente, Akzente auf den Nahvorbeiflügen 79,0/82,5 s aus dem shipdump) → Enthüllung (Motiv vergrößert mit Oktavverdopplung, Chor) → Laden (Cluster-Tremolo steigt, Herzschlag beschleunigt) → Stille ab 0,35 s vor dem Feuern bis Einschlag+3,5 s → Nachwirkung (Klage, Motiv in Umkehrung, Glocken). Instrumente additiv: Streicher (3 Stimmen, Vibrato), Hörner (Helligkeit schwillt), Chor (Formanten „a“), Spiccato-Bässe, Trommeln, Glocken; Hall 4,5 s
  - Foley: jedes Schiff einzeln – Klang je Klasse (Ringläufer heller Ringantrieb, Fregatte tiefes Pochen, Lastträger Subbass, Verkehr eigener Ton pro Schiff), Pegel (L/d)^0,9, Doppler (c = 2 km/s), Whoosh innerhalb weniger Schiffslängen, Richtung über Pegel + Laufzeit (≤ 0,5 ms) + Kopfschatten, dumpf hinter der Kamera und mit Entfernung; jede Brücke einzeln (Anflug/Abflug, Wumms, drei Metallresonanzen pro Brücke, Bild weitet sich beim Durchflug)
  - Raum: Wind stereo dekorreliert, im Graben zur näheren Wand gelehnt; Hall-Sends: Graben kurz/metallisch (frühe Reflexionen), draußen lang/dunkel; Musik duckt bis ~6 dB unter lauten Effekten
  - Messung (RMS je 5 s): Orbit −28…−23 dB, Abstieg −19, Graben −15…−12, Enthüllung −17…−18, Laden −18→−15, Einschlag −9,4 (lautester Punkt), Nachwirkung −21…−24; keine Übersteuerung. Nahvorbeiflug 82,5 s rechts −6 dB über ~−14 dB Umgebung, Fregatte 79 s rechts −8,5 dB, Seiten passen zum Bild
  - 2 min Rechenzeit, 3,8 GB RAM
  - Hörproben: `work/cp2/sound/graben_54-100s.mp4` (Hero-Clip mit neuem Ton), `work/cp2/sound/ton_komplett.m4a`, Stems `stem_musik.wav`/`stem_effekte.wav`
- [x] 8. Kamerapfad-Editor (`scripts/pathedit.py`, nur Python-Standardbibliothek)
  - Start auf nexus: `uv run python scripts/pathedit.py` → http://127.0.0.1:8765, nur an localhost gebunden; vom eigenen Rechner per `ssh -L 8765:127.0.0.1:8765 nexus`
  - Vorschau über einen dauerhaft laufenden `ksr viewer` (Zeilenprotokoll über stdin/stdout, iGPU via `sg render`): 640×360 in 0,05–0,2 s, Abspielen ~5–7 Bilder/s; Schritte ±1 Frame/±1 s, Leertaste/Pfeiltasten
  - Keys als Tabelle bearbeiten, an der aktuellen Zeit einfügen (vorbelegt mit dem interpolierten Wert), löschen; oder die ganze Datei als Text. Bearbeitet wird `work/pathedit/edit_shot.txt`; ungültige Dateien lehnt der Viewer ab; „Speichern“ schreibt `scene/shot.txt` erst nach Rückfrage und legt eine Sicherung in `work/pathedit/backup/` an. Unveränderte Key-Zeilen und alle Kommentare bleiben wörtlich erhalten
  - `ksr pathcheck --out F.csv` (auch im Editor nach jeder Änderung, 0,08 s): je Frame Geschwindigkeit, Beschleunigung, Ruck, Schwenk in px/Frame bei 1080p, Rollen, Abstand zur Hülle, automatische Anhebung, Abstand zum nächsten Schiff; Problemstellen werden als Zeitbereiche gemeldet (rot/gelb in den Kurven, Liste mit Sprung zur Stelle). Draufsicht lat/lon mit Keys
  - Shot.load sortiert Keys jetzt nach Zeit und lehnt zwei Keys zur selben Zeit ab (für den aktuellen Pfad ohne Wirkung)
  - Befund am aktuellen Pfad (nicht geändert): 57,8–61,6 s schneidet der Pfad Geometrie, die Kamera wird bis 362 m automatisch angehoben; Ruck-Spitzen an mehreren Keys (am stärksten 104 s, 12 s), weil die Tangente bei Richtungsumkehr eines Kanals auf null gesetzt wird; kurzes Stocken bei 61,7–62,8 s und 125,1–126,8 s (dort gewollt vor dem Feuern); max. Schwenk 13,4 px/Frame, nirgends > 40
- [x] Kamerapfad geglättet (auf Wunsch, nach dem Befund oben)
  - `smooth 0.5` in shot.txt: Kamerakurve mit Gauß σ = 0,5 s gefaltet (`Shot::interp`, Keys bleiben Rohwerte, `interpRaw`); Ruck an den Keys sinkt auf ~1/10 (z. B. 104 s: Ruck/Geschwindigkeit 10,6 → 0,9). Abweichung: im Orbit bis 680 m bei 360 km Höhe, im Graben ≤ 19 m
  - Grabeneinstieg: zwei neue Keys (60 s Höhe 1,42; 61 s Höhe 1,12) – die Kamera bleibt über den Dachaufbauten, bis sie über dem Graben ist, und taucht bei ~61 s ein. Automatische Anhebung jetzt 0 m im ganzen Film (vorher bis 362 m), Hüllenabstand min 50 m (vorher 36 m), Nahvorbeiflug P1 82,5 s unverändert (25 m Lücke)
  - `ksr pathcheck` danach: nur noch die gewollte Verlangsamung vor dem Feuern (125–127 s, 128,2 s)

## Laufende Jobs
- keine

## CP2-Lauf (2026-12-19, `scripts/render_cp2.sh`, Log `work/cp2/final/run.log`, EXIT 0)
- Frames 00:13–03:11 UTC (2 h 58 min, Ø 2,69 s/Frame bei 1080p SPP 4 auf der iGPU; Orbit 0,32 s, Graben/Zerstörung deutlich mehr), Ton 2,7 min, Encode 3 min, Stills 1,5 min – gesamt 3 h 05 min
- `checkpoints/cp2/cp2.mp4` 960×540 77 MB, `cp2_1080p.mp4` 1920×1080 222 MB, beide 2:45,00 min, 24 fps, AAC stereo 48 kHz; Stills `cp2_still_01…06`
- Ton: Graben 61,0–88,8 s, Akzente 79,0/82,5 s, RMS −16,8 dBFS; Kamera nirgends angehoben (max lift 0 m)
- Frames (23 GB) am 2026-12-19 auf Wunsch gelöscht; ein Neulauf rendert alles neu (~3 h). Log, Ton und Stems liegen weiter in `work/cp2/final/`

## Abnahme
- CP2 von Marco gesichtet und abgenommen (2026-12-19: „sieht gut aus“)

## Nächste Schritte
- keine offenen Aufgaben; weitere Arbeit nur nach neuem Auftrag
- Repo-Aufbau seit 2026-12-19: lokaler Klon `~/projects/KI` (Branch `main` verfolgt `origin/master`, `push.default=upstream`, Commit-Adresse im Klon = GitHub-Noreply, weil GitHub Pushes mit der privaten Adresse ablehnt). Der frühere Ordner `~/projects/kampfstation` existiert nicht mehr (Symlink am 2026-12-19 entfernt). Das KI-Repo ist öffentlich und enthält weitere Projekte (`rag-lernlabor/`, `giraffe/`; seit 2026-12-19 jedes Projekt in eigenem Ordner) – Änderungen dort nicht anfassen
- Alte Einzel-Historie (alle Commits seit AUFTRAG.md) am 2026-12-19 auf Wunsch gelöscht; die Hashes in diesem Dokument und NOTES.md sind nur noch Verweise und lassen sich nicht mehr auflösen. Der Stand von damals steckt vollständig im Import-Commit 54dc0b8
- Push nur auf Ansage

## Wiederaufnahme
- Arbeitsverzeichnis: `~/projects/KI/kampfstation`; git-Befehle wirken auf das ganze KI-Repo
- Build: `nice -n 10 uv run cmake -S engine -B build -G Ninja -DCMAKE_BUILD_TYPE=Release && nice -n 10 uv run cmake --build build -j 10` (build/, build-dev/ und .venv am 2026-12-19 am neuen Ort neu angelegt)
- CP1 **nicht** neu rendern (Entscheidung Marco); `scripts/render_cp1.sh` bleibt nur zur Nachvollziehbarkeit
- `work/cp1/` (CP1-Frames, Durchgang 1, Zwischenstills, 47 GB) am 2026-12-19 auf Wunsch gelöscht; die Abgabe in `checkpoints/cp1/` ist unberührt
- Gearbeitet wird auf `main` (= `origin/master`); für neue Arbeit einen eigenen Branch anlegen und per PR einbringen
- CP2 rendern: `scripts/render_cp2.sh` (SPP=4 MBLUR=4 TAA=1, Ausgabe `checkpoints/cp2/`, vorhandene Frames in `work/cp2/final/…` werden übersprungen; derzeit gelöscht → Neulauf ~3 h). Überschreibt die abgenommene Abgabe – nur auf Ansage
- Experimente in `build-dev/` (nicht versioniert), nie `build/` neu bauen, während ein Lauf es nutzt
- GPU-Befehle mit `sg render -c "…"`
- Kamerapfad prüfen/ändern: `uv run python scripts/pathedit.py` (Tunnel `ssh -L 8765:127.0.0.1:8765 nexus`), schnelle Prüfung ohne Oberfläche: `./build/ksr pathcheck --out /tmp/p.csv`
