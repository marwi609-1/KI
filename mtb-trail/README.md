# Wurzelwerk Downhill

Mountainbike-Side-Scroller im 16-Bit-Stil: bergab über einen Waldtrail, über Hindernisse springen, Saltos schlagen, Combos sammeln. Eine einzelne HTML-Datei ohne Abhängigkeiten und ohne Build, mit Pixelgrafik, eigener Bitmap-Schrift, Musik und Soundeffekten (Web Audio). Gebaut für die Touch-Bedienung auf dem iPad, spielbar auch mit Tastatur.

## Starten

`index.html` im Browser öffnen. Auf dem iPad lässt sich die Seite über „Zum Home-Bildschirm“ als Vollbild-App ablegen.

## Steuerung

| Touch | Tastatur | Aktion |
|---|---|---|
| rechte Bildschirmhälfte tippen | Leertaste, ↑, →, W, D | springen |
| linke Bildschirmhälfte tippen/halten | ↓, ←, S, A | bremsen |
| tippen | Enter | Start / Neustart / Weiterfahren nach Pause |
| – | M | Ton an/aus |

## Punkte

- Strecke: Punkte pro Meter, mehr bei höherem Tempo
- Sprünge mit langer Flugzeit: Air-Bonus
- Salto: +150 und Combo +1; Combo-Bonus bis ×10
- Bremsen beendet die Combo

Rekord und Toneinstellung werden im Browser gespeichert (`localStorage`, Schlüssel `ww_best`, `ww_sound`). Wird der Tab verlassen, pausiert das Spiel.
