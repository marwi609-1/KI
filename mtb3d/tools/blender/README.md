# Trails in Blender bauen

Du formst Kurve, Schanzen und Gelände in Blender, exportierst zwei Dateien und ziehst sie ins Spielfenster. Kein Build, kein Code.

## Einmal einrichten (Blender 4.2 oder neuer, getestet mit 4.2 und 5.3)

1. `mtb3d_trail.py` auf den Rechner mit Blender kopieren.
2. Blender: **Bearbeiten > Einstellungen > Add-ons**, Pfeil oben rechts, **Von Datenträger installieren**, die Datei wählen und den Haken setzen.
3. Neue leere Datei, Würfel löschen, in der 3D-Ansicht **N** drücken, Reiter **MTB3D**, eine **Startszene** wählen: Pumptrack, Abschnitt 1, Flowtrail, Steilhang, Große Abfahrt, Luftlinie oder Talschuss. So liegt der Trail auch im Spiel.
4. Datei speichern. Der Export landet im selben Ordner.

## Ändern und fahren

| Was | Wie |
|---|---|
| Kurve verschieben | Trail anklicken, **Tab**, Punkt wählen, **G** (mit **Umschalt+Z** nur waagerecht), wieder **Tab** |
| Punkt einfügen | zwei Nachbarpunkte wählen, Rechtsklick, **Unterteilen** |
| Höhe eines Punkts | **G**, **Z**. Oder **Punkte auf das Gelände legen** im Reiter |
| Breite | Punkte wählen, **Alt+S**. 1 entspricht 4 m |
| Querneigung | Punkte wählen, **Strg+T**. Positiv = rechter Rand tiefer |
| Schanze ändern | anklicken, Maße im Reiter MTB3D |
| Schanze verschieben | **G**, danach **Ausrichten und prüfen**: Sie springt auf den Trail |
| Neue Schanze oder Baum | 3D-Cursor setzen (**Umschalt+Rechtsklick**), Knopf im Reiter |
| Gelände formen | Gelände anklicken, Modus **Formen** |

Danach **Exportieren** und beide Dateien, z. B. `flow.json` und `flow.png`, **zusammen** ins Spielfenster ziehen. Hast du nur Kurve oder Schanzen geändert, reicht die JSON-Datei, sobald das PNG einmal geladen war. Nach dem Neuladen der Seite gilt wieder der eingebaute Trail.

Das Spiel prüft den Trail und zeigt oben rechts das Ergebnis: ob der Autopilot ankommt und wo er bei jeder Schanze mit drei Tempi landet. Die Meterangaben passen zur Anzeige oben links.

## Die sieben Trails

| Trail | Länge | Gefälle | Engste Kurve | Breite | Hindernisse |
|---|---|---|---|---|---|
| Pumptrack | 600 m | 4,5 %, am Anfang 11 % | 11 m | 4 m | 21 Wellen, zwei kleine Tables, Zieltable, vier Kehren, alles rollbar |
| Abschnitt 1 | 650 m | 16 % | 13 m | 4 m | Wellen, Table, Double, Drop, Slalom |
| Flowtrail | 1300 m | 15 % | 27 m | 4,6 m | Wellen und Tables, alles rollbar |
| Steilhang | 1220 m | 19 %, stellenweise 42 % | 11 m | 3 m | drei Doubles, drei Drops, Table, Kuppen, Slalom |
| Große Abfahrt | 3620 m | 18 %, stellenweise 35 % | 14 m | 3,2 bis 5 m | fünf Teile: Gipfelwiese, Flowkurven, Tannendickicht, Sprunglinie, Zielhang |
| Luftlinie | 2550 m | 26 %, stellenweise 38 % | 12 m | 2,8 bis 4,6 m | sehr schwer: sieben Lücken bis 11 m, Tables bis 4 m Höhe, Klippen bis 3 m |
| Talschuss | 1500 m | 26 %, stellenweise 41 % | 11 m | 2,9 bis 4,4 m | schwer: drei Wurzelfelder, vier Felsstufen bis 2,4 m, zwei Lücken bis 8 m, drei Tables bis 3 m, Kuppen |

## Gut zu wissen

- **Das Gelände passt sich dem Trail an**, nicht umgekehrt. Unter dem Trail wird es abgesenkt, daneben weich angeglichen (bis 40 m weit). Dein Gelände in Blender bleibt dabei unverändert.
- **Steilkurven entstehen von selbst** ab rund 60 m Radius, volle Höhe unter 24 m. Regler „Steilkurven“ im Reiter.
- **Grenzen:** Gefälle bis 45 %, bergauf bis 18 %, Kurvenradius ab 8 m, Breite 1,5 bis 8 m, Schanzen nur auf Geraden (Radius ab 30 m).
- Nur waagerecht verschobene Punkte behalten ihre Höhe. Weit seitlich am Hang entsteht dadurch ein Einschnitt oder Damm, dann hilft **Punkte auf das Gelände legen**.
- **Trailteile** (Name, Baumdichte, Wiese, Zwischenzeit) haben kein Bedienfeld. Sie stehen bei `pumptrack`, `abfahrt`, `luftlinie` und `talschuss` im Skript unter `parts` und in der JSON-Datei unter `sections`. Verschiebst du die Kurve stark, wandern die Grenzen nicht mit.
- Damit eine Änderung für alle gilt, kommen beide Dateien nach `content/tracks/`. Die `.blend`-Datei bleibt lokal, sie wird nicht versioniert.

## Wurzelfelder

**Wurzeln** gibt es unter denselben Knöpfen wie die Schanzen. „Länge“ ist das ganze Feld (3 bis 60 m), „Anzahl“ die Zahl der Hauptwurzeln (höchstens 60), „Höhe“ höchstens 0,12 m. Gut fährt sich etwa eine Wurzel je Meter mit 0,06 bis 0,07 m. Verlauf und Verzweigung entstehen im Spiel, Blender zeigt nur Rippen. Als einziges Hindernis dürfen sie auch in Kurven liegen.

## Prüfen

```bash
python3 tools/blender/mtb3d_trail.py --selbsttest                                      # ohne Blender
uv run --python 3.11 --with 'bpy==4.2.*' tools/blender/test_blender.py                 # in echtem Blender
cargo run --release -p sim --example pruefen content/tracks/abschnitt1.json            # Trail prüfen
uv run --python 3.11 --with 'bpy==4.2.*' tools/blender/mtb3d_trail.py -- szene flow content/tracks   # Trail neu erzeugen
```
