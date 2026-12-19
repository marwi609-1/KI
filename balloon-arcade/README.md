# BALLOON ARCADE

2D-Arcade im Cartoon-Stil mit dicken Outlines: Ein roter Panda mit Fliegerbrille hängt im Korb an bunten Luftballons und steigt durch vier Höhenzonen auf. Eine einzelne HTML-Datei (HTML, CSS, JavaScript, Canvas 2D), ohne Build, ohne externe Bilder oder Bibliotheken. Alle Grafiken sind prozedural gezeichnet.

## Starten

`index.html` im Browser öffnen. Beim Laden läuft eine Demo (Autopilot); ein Klick, Tipp oder eine Pfeiltaste startet ein eigenes Spiel bei L1.

## Steuerung

| Eingabe | Aktion |
|---|---|
| WASD / Pfeiltasten | lenken |
| Ziehen mit Maus/Finger | lenken (relativ zum Startpunkt) |
| Leertaste / BOOST-Button | kurzer Boost (kostet Energie), zerreißt Netze |
| P / Esc | Pause |
| R | Neustart |

Ein Ballon platzt pro Treffer; ohne Ballons ist das Spiel vorbei. Im Chill-Modus (∞) gibt es kein Game Over, Treffer stoßen nur zurück.

## Zonen

| Zone | Thema | Besonderheiten |
|---|---|---|
| L1 Rooftops | Stadt, Morgenhimmel | Dachplattformen, Tauben, Windmühlen |
| L2 Clouds | Sonne, Regenbogen | Wolkenplattformen mit Wimpelketten, Vögel, Windräder |
| L3 Neon Sky | Neon-Skyline | Neon-Balken, Drohnen, Neon-Rotoren |
| L4 Space | Mond, Polarlicht | Kristallplattformen, Asteroiden |

Jede Zone ist 1200 m lang und endet an einer Zielflagge. Nach L4 ist das Spiel geschafft. Rekord im `localStorage` (`balloonArcadeBest`).

## AI Director · Live Code

Unten stehen Quick-Action-Pillen (in L4 andere als in L1 bis L3) und ein Prompt-Feld. „Code! →“ spawnt das passende Objekt sofort ins laufende Spiel. Im rechten Panel erscheint dazu ein animiert getippter JavaScript-Ausschnitt. Freitext wird per Stichwort zugeordnet:

| Stichwort (Beispiele) | Objekt |
|---|---|
| storm, cloud, sneez | niesende Gewitterwolke mit Tropfen |
| duck, rubber, bounc | hüpfende Gummiente („BOING!“) |
| bubble, cage, net | Seifenblasen-Netz, verfolgt den Spieler |
| shield, umbrella, rainbow, starlight | Schutzschild (Regenbogen oder Sternenlicht) |
| cat, chasing, flying | fliegende Katze als Verfolger |
| saucer, ufo | Untertassen-Verfolger |
| tractor, beam | Traktorstrahl-Netz |
| anvil, falling | fallende Ambosse |
| bird, balloon, star | Vogelschwarm, Ballon-Pickups, Sternenregen |

Unbekannter Text erzeugt ein zufälliges Objekt.

**Hinweis:** Es gibt keine echte KI-Anbindung. Die Objekte sind fest im Spiel implementiert; die angezeigten Code-Ausschnitte sind Vorlagen, die mit den tatsächlichen Spawn-Werten gefüllt werden, und werden nicht ausgeführt.
