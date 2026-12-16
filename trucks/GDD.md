# Game-Design-Dokument (Phase 0)

Status: **Entwurf v0.1**. Punkte mit ❓ sind Vorschläge, die noch bestätigt werden müssen (Abschnitt 13).

Grundlage: [`PLAN.md`](PLAN.md). Festgelegt sind Rust + WASM + Rapier, Bevy, WebGL2, Draufsicht, Desktop-Browser und eine lokale Bestenliste.

---

## 1. Pitch

**Arbeitstitel:** „Schotter-Cup“ ❓ (Platzhalter; intern nur `trucks`, der Name steht ausschließlich in der Konfiguration)

Kurze, chaotische Arcade-Rennen mit kleinen, wendigen Offroad-Trucks, von oben gesehen. Eine Runde dauert unter einer Minute, ein Rennen etwa zwei. Gewonnen wird durch gute Linienwahl, kontrolliertes Driften und geschickt eingesetztes Nitro. Nach dem Rennen kommt die eigene Zeit in die Top 10. „Noch eine Runde“ ist das Ziel.

**Design-Säulen** (jede Feature-Entscheidung wird daran gemessen):

1. **Sofort spielbar:** Vom Laden bis zum Losfahren unter 10 Sekunden und drei Tastendrücken.
2. **Fahrgefühl vor allem anderen:** Driften und Springen müssen Spaß machen, bevor es Inhalte gibt.
3. **Lesbarkeit von oben:** Straße, Truck, Gegner, Sprünge und Pickups sind in einem Blick erkennbar.
4. **Fair statt realistisch:** Kein Schadensmodell, schnelles Recovery, keine Frust-Strafen.

---

## 2. Kamera (Draufsicht)

| Parameter | Festlegung | Begründung |
|---|---|---|
| Ausrichtung | Fest, Norden bleibt oben, dreht **nicht** mit | Klassisches Arcade-Gefühl, Strecke bleibt lernbar |
| Neigung | ca. 65° (nicht ganz senkrecht) ❓ | Trucks und Rampen bekommen etwas Tiefe, Höhe bleibt lesbar |
| Projektion | Perspektivisch mit engem Sichtfeld (ca. 30°) | Fast orthografisch, aber Sprünge wirken plastischer |
| Sichtbereich Standard | ca. 70 m breit × 40 m hoch | Bei 30 m/s etwa 1 s Vorausschau in Fahrtrichtung |
| Sichtbereich Höchsttempo | bis ca. 90 m breit (Auto-Zoom) | Mehr Übersicht bei hoher Geschwindigkeit |
| Vorausschau | Kamera verschiebt sich bis ca. 15 m in Fahrtrichtung, weich gedämpft | Man sieht, was kommt, statt was war |
| Ganze Strecke im Bild? | **Nein**, die Kamera folgt dem Spieler | Größere, abwechslungsreichere Strecken möglich |
| Minimap | Ja, Ecke oben rechts, aus der Spline erzeugt | Ersetzt die Gesamtübersicht |

**Lesbarkeit von Höhe:** Ein dunkler Schatten direkt unter dem Truck (bleibt am Boden), leichte Vergrößerung des Trucks in der Luft (bis ca. +15 %), Staubwolke bei der Landung.

---

## 3. Steuerung

| Aktion | Tastatur | Gamepad |
|---|---|---|
| Gas | W / ↑ | Rechter Trigger |
| Bremse / Rückwärts | S / ↓ | Linker Trigger |
| Lenken | A, D / ←, → | Linker Stick |
| Nitro | Leertaste | A (Süd-Taste) |
| Handbremse (Drift einleiten) | Shift | B (Ost-Taste) |
| Zurücksetzen | R | Y (Nord-Taste) |
| Pause | Esc | Start |

- **Lenkmodus Standard:** fahrzeugbezogen (links/rechts dreht den Truck).
- **Lenkmodus Alternative** ❓ (in Phase 2 testen, nur Gamepad): bildschirmbezogen, die Stick-Richtung gibt die Fahrtrichtung vor. Kommt nur ins Spiel, wenn er sich im Test klar besser anfühlt.
- Tastenbelegung ist im MVP fest, später frei belegbar.

---

## 4. Fahrzeug und Fahrgefühl

**Fahrzeugtyp:** kompakter Offroad-Pickup mit großen Rädern und kurzem Radstand ❓ (wendig, gut lesbar von oben, nicht zu verwechseln mit Monstertrucks).

| Größe | Zielwert (Startpunkt fürs Tuning) |
|---|---|
| Abmessungen | ca. 4,5 m × 2,3 m |
| Höchstgeschwindigkeit | ca. 30 m/s (108 km/h), mit Nitro ca. 38 m/s |
| Beschleunigung 0 auf Höchstgeschwindigkeit | ca. 3 s |
| Bremsweg aus Höchstgeschwindigkeit | ca. 25 m |
| Wendekreis bei Schrittgeschwindigkeit | ca. 10 m |

**Gewünschtes Gefühl:**

- Leichtes, kontrollierbares Übersteuern auf Schotter. Driften ist schneller als Bremsen, aber nicht in jeder Kurve.
- Sprünge: Truck bleibt in der Luft waagerecht (automatische Ausrichtung), landet meistens auf den Rädern. Leichte Luftsteuerung (Lenken dreht den Truck in der Luft ein wenig).
- Kollisionen mit Gegnern: Rempeln ist erlaubt und spürbar, aber niemand wird von der Strecke geschossen.
- Wände: abprallen mit Geschwindigkeitsverlust, kein Hängenbleiben.

**Untergründe:**

| Untergrund | Grip | Höchsttempo | MVP |
|---|---|---|---|
| Schotter (Standard) | mittel | 100 % | ✅ |
| Asphalt / Beton | hoch | 100 % | ✅ |
| Schlamm | niedrig | 70 % | ✅ |
| Flaches Wasser | mittel | 60 % | später |
| Gras / Abseits | niedrig | 75 % | ✅ |

**Nitro:**

- Nitro-Kanister liegen als Pickups auf der Strecke (2–3 Stellen je Runde). Jeder füllt eine Ladung auf, maximal 3 Ladungen.
- Eine Ladung = 1,5 s Schub mit ca. +40 % Antriebskraft und höherer Höchstgeschwindigkeit.
- Pickups erscheinen nach 5 s wieder.

**Kein Schadensmodell.** Trucks können umkippen, werden dann aber automatisch zurückgesetzt.

---

## 5. Rennformat

| Parameter | MVP |
|---|---|
| Teilnehmer | 4 (Spieler + 3 KI) |
| Runden | 3 |
| Start | Startaufstellung 2 × 2, Spieler startet hinten ❓, Countdown 3-2-1-Los |
| Rundenlänge | 600–900 m |
| Ziel-Rundenzeit | 35–50 s |
| Renndauer | ca. 2–2,5 min |
| Rennende | Wenn der Spieler im Ziel ist; die Gegner fahren zu Ende, die Restplätze werden aus dem Fortschritt geschätzt |

**Recovery:**

- Automatisch, wenn ein Truck 2 s auf dem Dach oder der Seite liegt, 3 s feststeckt oder die Strecke verlässt (Wasser, Abgrund, außerhalb der Begrenzung).
- Manuell mit R/Y jederzeit (frühestens 1 s nach dem letzten Reset).
- Reset auf den nächsten gültigen Punkt der Mittellinie **hinter** dem Truck, ausgerichtet in Fahrtrichtung, 1,5 s „Geist“-Modus ohne Kollision mit anderen Trucks.

**Abkürzungen:** Im MVP keine. Checkpoints sind so gesetzt, dass Abschneiden nichts bringt.

---

## 6. Spielmodi

| Modus | Beschreibung | MVP |
|---|---|---|
| Einzelrennen | 4 Trucks, 3 Runden, Platzierung und Zeit | ✅ |
| Zeitfahren | Allein, 3 Runden, beste Runde und Gesamtzeit | ✅ |
| Ghost im Zeitfahren | Gegen die eigene Bestrunde fahren | später |
| Meisterschaft | Mehrere Rennen mit Punkten | später |

**KI-Schwierigkeit:** Im MVP eine Stufe („mittel“). Drei Stufen später.

---

## 7. Bestenliste (lokal)

- Je Strecke und Modus die **Top 10**.
- Eintrag: 3 Initialen (Arcade-Eingabe mit Pfeiltasten oder Stick), Gesamtzeit, beste Runde, Datum.
- Im Einzelrennen zählt die Zeit nur bei Platz 1–3 ❓ (sonst zählt jede Fahrt, auch eine schlechte).
- Gespeichert im Browser. Ein Hinweis im Menü sagt, dass die Zeiten nur in diesem Browser liegen.

---

## 8. Bildschirme und Ablauf

```
Ladebildschirm ─► Titel („Taste drücken“) ─► Hauptmenü
                                              │
             ┌────────────────────────────────┼──────────────────┐
             ▼                                ▼                  ▼
       Einzelrennen                       Zeitfahren        Bestenliste
             │                                │
             └────────► Streckenwahl ◄────────┘
                             │
                        Truckwahl (Farbe)
                             │
                     Rennen (HUD, Pause)
                             │
                Ergebnis ─► Initialen (falls Top 10) ─► Bestenliste
                             │
                  Nochmal / Andere Strecke / Menü
```

**HUD im Rennen:** Platz (groß, oben links), Runde x/3, aktuelle und beste Rundenzeit, Nitro-Ladungen (3 Symbole), Minimap (oben rechts), Countdown und „Letzte Runde!“-Einblendung.

**Ziel „sofort spielbar“:** Im Hauptmenü merkt sich „Einzelrennen“ die letzte Strecke. Zweimal Enter startet das nächste Rennen.

---

## 9. Strecken

### Testkurs (Phase 2, nicht im Spiel)

Flache Fläche mit einzelnen Prüfstationen: Gerade für Höchstgeschwindigkeit, Haarnadel, Steilkurve, kleine und große Rampe, Lücke zum Überspringen, Wand im 90°- und 30°-Winkel, Hang quer und längs, Schlammfeld.

### MVP-Strecke: „Steinbruch“ ❓

Ein Rundkurs in einem stillgelegten Steinbruch, ca. 750 m.

| Abschnitt | Inhalt | Prüft |
|---|---|---|
| Start-Ziel-Gerade | Breite Betonpiste, ca. 120 m | Start, Überholen, Nitro |
| Haarnadel 1 | Enge Schotterkehre um einen Felsblock | Driften, Bremspunkt |
| Rampe über Graben | Sprung über einen trockenen Graben | Springen und Landen |
| Steilkurve | Lange, überhöhte Kurve an der Bruchwand | Querneigung, Tempo halten |
| Schlammsenke | Senke mit Schlammfeld, Ideallinie am Rand | Untergründe, Linienwahl |
| Schikane | Links-rechts zwischen Reifenstapeln | Wechselkurven, Rempeln |
| Kuppe vor dem Ziel | Kleine Kuppe, leichtes Abheben | Kleiner Sprung bei Tempo |

- Fahrbahnbreite 11–14 m, an Haarnadel und Schikane 10 m.
- Begrenzung: Felswände, Reifenstapel, an offenen Stellen unsichtbare Wände plus sichtbare Absperrung.
- Keine Kreuzungen oder Brücken im MVP (Fortschritt und Kollision auf zwei Ebenen erst später).

---

## 10. Look und Moodboard

**Stil:** Stilisiertes Low-Poly mit flacher Schattierung, kräftige Farben, keine Fototexturen. Einfarbige Flächen bzw. Vertex-Farben, wenige Materialien.

**Licht:** Eine Sonne von schräg oben mit weichen Schatten, warmes Licht, kühle Schatten. Tageszeit fest am frühen Nachmittag.

**Palette Steinbruch** (Startpunkt, wird in Phase 8 verfeinert):

| Rolle | Farbe | Hex |
|---|---|---|
| Schotter-Fahrbahn | Hellbeige | `#D9C3A0` |
| Abseits / Erde | Ocker | `#B98B5E` |
| Fels / Bruchwand | Warmes Grau | `#8E8580` |
| Schlamm | Dunkelbraun | `#5A4233` |
| Beton | Hellgrau | `#C9C9C4` |
| Vegetation | Olivgrün | `#7D8F4E` |
| Schatten | Kühles Violettgrau | `#4B4A5C` |

**Trucks:** Gesättigte Farben, die sich von der Umgebung abheben: Rot `#E8483B`, Blau `#3B7BE8`, Gelb `#F2C230`, Grün `#3BBF6A`. Der Spieler erhält zusätzlich einen Markierungsring am Boden.

**Pickups und Gefahren:** Nitro-Kanister in Cyan `#2FD4E0` (kommt sonst nirgends vor), Rampen mit gelb-schwarzen Kanten.

**Regeln für Lesbarkeit:**

- Fahrbahn immer deutlich heller als das Abseits.
- Keine Fahrzeugfarbe darf der Umgebung ähneln.
- Effekte (Staub, Funken) halbtransparent und kurzlebig, sie verdecken nie die Strecke.

---

## 11. Audio (Bedarfsliste)

| Klang | Quelle | MVP |
|---|---|---|
| Motor (Leerlauf, mittel, hoch) | Gekauft oder CC0, Pitch und Crossfade zur Laufzeit | ✅ |
| Nitro-Zündung und -Schub | Gekauft oder CC0 | ✅ |
| Aufprall Wand / Truck (3 Stärken) | Gekauft oder CC0 | ✅ |
| Landung | Gekauft oder CC0 | ✅ |
| Schotter-Rutschen beim Driften | Gekauft oder CC0 | ✅ |
| Countdown, Ziel, Menü-Klicks | Gekauft oder CC0 | ✅ |
| Musik Menü und Rennen | Lizenzfrei | ✅ (1 Stück je) |
| Publikum, Umgebung | Gekauft oder CC0 | später |

---

## 12. MVP-Umfang

**Enthalten:**

- 1 Strecke (Steinbruch) + Testkurs (nur im Entwicklungsmodus)
- 1 Truckmodell in 4 Farben
- Einzelrennen und Zeitfahren
- 3 KI-Gegner, eine Schwierigkeitsstufe
- Nitro-Pickups, 4 Untergründe, Sprünge, Recovery
- Lokale Top-10-Bestenliste
- Menüs, HUD, Pause, Ergebnis
- Tastatur und Gamepad
- Sound und Musik wie oben

**Ausdrücklich nicht im MVP:**

- Weitere Strecken und Trucks, Meisterschaft, Freischaltungen
- Ghost, Replays
- Schadensmodell, Wetter, Tag/Nacht
- Brücken und Kreuzungen
- Frei belegbare Tasten, Grafikoptionen
- Mobil, Online-Funktionen

**Messbare Ziele für „macht Spaß“ (Playtest nach dem MVP):**

- Neue Spieler schaffen ihre erste Runde ohne Erklärung.
- Im Durchschnitt mindestens 3 Rennen am Stück pro Testperson.
- Weniger als 1 automatischer Reset pro Runde bei geübten Spielern.
- Abstand Platz 1 zu Platz 4 im Ziel meist unter 8 s (enges Feld).

---

## 13. Offene Punkte zur Bestätigung ❓

| # | Frage | Vorschlag |
|---|---|---|
| 1 | Arbeitstitel | „Schotter-Cup“ (Platzhalter) |
| 2 | Fahrzeugtyp | Kompakter Offroad-Pickup |
| 3 | Kameraneigung | ca. 65° |
| 4 | Startposition des Spielers | Hinten (Aufholjagd) |
| 5 | Bestenliste im Einzelrennen | Nur Platz 1–3 zählt |
| 6 | Setting der ersten Strecke | Steinbruch |
| 7 | Bildschirmbezogene Lenkung | In Phase 2 testen, nur bei klarem Vorteil übernehmen |
