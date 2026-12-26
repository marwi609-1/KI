# Trails in Blender bauen

Du formst Kurve, Schanzen und Gelände in Blender, exportierst zwei Dateien und ziehst sie ins Spielfenster. Kein Build, kein Code.

## Einmal einrichten (Blender 4.2 oder neuer, getestet mit 4.2 und 5.3)

1. `mtb3d_trail.py` auf den Rechner mit Blender kopieren.
2. Blender: **Bearbeiten > Einstellungen > Add-ons**, Pfeil oben rechts, **Von Datenträger installieren**, die Datei wählen und den Haken setzen.
3. Neue leere Datei, Würfel löschen, in der 3D-Ansicht **N** drücken, Reiter **MTB3D**, **Startszene anlegen**. Das ist Abschnitt 1, wie er im Spiel liegt.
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

Danach **Exportieren** und `abschnitt1.json` und `abschnitt1.png` **zusammen** ins Spielfenster ziehen. Hast du nur Kurve oder Schanzen geändert, reicht die JSON-Datei, sobald das PNG einmal geladen war. Nach dem Neuladen der Seite gilt wieder der eingebaute Trail.

Das Spiel prüft den Trail und zeigt oben rechts das Ergebnis: ob der Autopilot ankommt und wo er bei jeder Schanze mit drei Tempi landet. Die Meterangaben passen zur Anzeige oben links.

## Gut zu wissen

- **Das Gelände passt sich dem Trail an**, nicht umgekehrt. Unter dem Trail wird es abgesenkt, daneben weich angeglichen (bis 40 m weit). Dein Gelände in Blender bleibt dabei unverändert.
- **Steilkurven entstehen von selbst** ab rund 60 m Radius, volle Höhe unter 24 m. Regler „Steilkurven“ im Reiter.
- **Grenzen:** Gefälle bis 45 %, bergauf bis 18 %, Kurvenradius ab 8 m, Breite 1,5 bis 8 m, Schanzen nur auf Geraden (Radius ab 30 m).
- Nur waagerecht verschobene Punkte behalten ihre Höhe. Weit seitlich am Hang entsteht dadurch ein Einschnitt oder Damm, dann hilft **Punkte auf das Gelände legen**.
- Damit eine Änderung für alle gilt, kommen beide Dateien nach `content/tracks/`. Die `.blend`-Datei bleibt lokal, sie wird nicht versioniert.

## Prüfen

```bash
python3 tools/blender/mtb3d_trail.py --selbsttest                                      # ohne Blender
uv run --python 3.11 --with 'bpy==4.2.*' tools/blender/test_blender.py                 # in echtem Blender
cargo run --release -p sim --example pruefen content/tracks/abschnitt1.json            # Trail prüfen
```
