# Auftrag: Kampfstation – cinematische VFX-Sequenz (Checkpoint 1)

## Ziel
Baue in C++ eine eigene Render-Engine und daraus eine durchgehende, ungeschnittene Kamerafahrt von 2–3 Minuten. Sie zeigt eine riesige, frei erfundene Kampfstation von etwa 160 km Durchmesser, die einen Planeten zerstört. Heute Nacht entsteht **Checkpoint 1**: eine Previz des ganzen Films, an der ich Kamera, Timing und Look beurteilen kann. Die finale Qualität kommt in späteren Runden.

Abgabe von Checkpoint 1: **heute, Freitag 18.12.2026, 06:30 Uhr**.

## Warum der Rahmen so aussieht
- nexus hat keine GPU (Ryzen 5 7530U, 6C/12T, 16 GB). Deshalb ist Renderzeit die knappste Ressource. Jede Entscheidung zu Detail, Samples und Auflösung richtet sich danach, was in die verbleibende Zeit passt.
- Ich schlafe, während du arbeitest. Entscheide selbst und halte deine Entscheidungen in `NOTES.md` fest, statt auf mich zu warten.
- Das Motiv muss original sein. Keine Gestaltungselemente, Namen oder Musikzitate aus Star Wars oder anderen Filmen. Station, Schiffe und Planet sind eigene Entwürfe; einen Namen für die Station darfst du erfinden.

## Ausgangslage
`~/projects/kampfstation/` ist bereits ein Git-Repo mit `uv init`. Für Python-Hilfsskripte wie Audio, Encoding oder Auswertungen nutzt du dieses uv-Projekt. Abhängigkeiten fügst du mit `uv add` hinzu, nicht mit pip. Den Platzhalter `main.py` darfst du ersetzen oder löschen. Die Engine selbst bleibt C++ mit eigenem Build, zum Beispiel CMake.

## Die Sequenz (eine durchgehende Einstellung)
1. **Orbit:** Tiefer Raum, die ganze Station ist zu sehen. Zeit lassen, um Silhouette, Umgebung und Größe zu erfassen.
2. **Abstieg:** Vom Orbit bis zur Oberfläche. Was aus der Ferne nur Struktur war, wird als Bauwerk erkennbar, bis hinunter zu einzelnen Paneelen, Rohren und kleinen mechanischen Teilen.
3. **Graben:** Tief über die Oberfläche, dann hinein und durch einen äquatorialen Graben. Das ist der mitreißende Teil: Verkehr, Lichter und Aktivität, die Station wirkt bewohnt und in Betrieb.
4. **Enthüllung:** Aus dem Graben heraus, die ganze Station wird wieder groß spürbar. Der Superlaser lädt sich auf, die Strahlen laufen zusammen, der Hauptimpuls geht auf den Planeten.
5. **Zerstörung:** Einschlag, der Planet bricht auseinander, die Nachwirkungen. Das Ende bekommt Zeit.

Wichtigster Eindruck: **das Gefühl, die gesamte Distanz zurückzulegen.** Die Übergänge vom Gesamtbild bis zum Kleinteil sind nahtlos, ohne sichtbares Umspringen von Geometrie oder Texturen. Vertraute Größenreferenzen (Schiffe, Fenster, Lichter) machen die Maßstäbe lesbar. Die Oberfläche soll nah betrachtet überzeugen, ohne repetitiv oder gleichförmig überladen zu wirken. Ruhige Momente wechseln sich mit Tempo ab, und die Einstellung bleibt jederzeit leicht zu verfolgen.

## Vorgehen
Diese Reihenfolge zählt:

1. **Erst recherchieren, dann bauen (höchstens ~30 min):** Suche auf GitHub nach Open-Source-Ansätzen für CPU-Raymarching/SDF-Renderer, prozedurale Hard-Surface- und Greeble-Generierung mit kontinuierlichem LOD, prozedurale Planeten/Atmosphären sowie Zerlegung/Fraktur. Vergleiche zwei bis drei Ansätze kurz in `NOTES.md` und begründe deine Wahl. Bibliotheken darfst du nutzen; Station und Simulation selbst entstehen in eigenem C++-Code.
2. **Kamerapfad und Timing früh festlegen.** Am besten als Datendatei, damit ich das Timing später ändern kann, ohne den Code anzufassen.
3. **Renderzeit messen, bevor du den Lauf startest:** Sekunden pro Frame bei 540p an typischen Stellen (Orbit, Graben, Zerstörung). Wähle daraus Auflösung und Qualität so, dass der komplette Film rechtzeitig fertig wird. Starte den Lauf spätestens gegen 04:30.
4. **Während der Lauf rendert:** Hero-Stills, Temp-Ton und Notizen.

## Abnahmekriterien Checkpoint 1
Alles unter `~/projects/kampfstation/checkpoints/cp1/`:

- `cp1_previz.mp4`: die **gesamte** Kamerafahrt, 24 fps, H.264, Ziel 960×540, mit Temp-Tonspur. Wenn die Zeit nicht reicht, senke Auflösung oder Detail, aber kürze nicht die Länge. Ich will den ganzen Ablauf sehen.
- 3–5 Stills als PNG in 1920×1080 von Schlüsselmomenten (Orbit, Nähe zur Oberfläche, Graben, Superlaser, Zerstörung).
- `NOTES.md` mit:
  - was fertig ist und wo ich hinschauen soll
  - bekannte Lücken
  - Entscheidungen samt Begründung
  - gemessene Sekunden pro Frame (540p und 1080p)
  - hochgerechnete Renderzeit für finales 1080p und 4K auf nexus
  - Vorschlag, was der nächste Checkpoint bringen sollte
- Der Code liegt in einem Git-Repo unter `~/projects/kampfstation/`, baut mit einem dokumentierten Befehl, und der Checkpoint lässt sich mit einem Befehl neu rendern.

Temp-Ton reicht für Checkpoint 1: synthetisierte Flächen, Whooshes und Impacts, passend zur Kamerabewegung geschnitten. Musik und Sounddesign in voller Qualität kommen später. Nur frei lizenzierte Samples verwenden und die Lizenzen in `NOTES.md` vermerken.

## Regeln
- **Ressourcen:** Render- und Build-Jobs laufen mit `nice -n 10` und höchstens 10 Threads, und der RAM soll unter ~10 GB bleiben. Grund: Auf nexus laufen Traefik, Paperless, UniFi und weitere Dienste, die erreichbar bleiben sollen. Prüfe vor großen Renderläufen den freien Plattenplatz.
- **Systemänderungen:** Kein `sudo apt`, keine Änderungen an Docker-Diensten in `~/docker`, an nftables, Traefik oder UniFi ohne meine Freigabe. Grund: Ich bin nicht wach, um Probleme zu beheben. Tools installierst du im User-Space (Build aus Source, `uv add` für Python, Conda o. Ä.) oder in einem eigenen Docker-Container ohne veröffentlichte Ports. Wenn etwas nur mit Freigabe geht, notiere es in `NOTES.md` und arbeite mit einer Alternative weiter.
- **Wiederaufnahme:** Lange Läufe startest du in `tmux` oder mit `nohup`, damit sie eine abgebrochene Session überleben. Halte `PROGRESS.md` aktuell (Stand, laufende Jobs, nächster Schritt). Grund: Eine neue Session muss ohne Kontext weitermachen können.
- **Commits:** Committe lokal, sobald ein sinnvoller Zwischenstand erreicht ist. Pushe nicht ohne Freigabe.
