# Wiederholungen von Bedingung C

Fünf weitere Läufe mit Bedingung C (300 Zeichen, Nachbesprechung), dazu die beiden früheren. Gleiche Rundendaten, gleiche Texte. Belege wie [C3#26] nennen Lauf und Zeile in `protokoll/nachrichten.jsonl`. Alle Zähltabellen: [`zahlen_c_wiederholungen.md`](zahlen_c_wiederholungen.md). Erste Auswertung mit A und B: [`bericht.md`](bericht.md).

| Kürzel | Lauf-ID endet auf | Modell | Runden | Punkte |
|---|---|---|---|---|
| P | `f06d` | Sonnet | 2 | 29, 100 |
| C1 | `d24f` | Sonnet | 10 | 64, dann 9× 100 |
| C2 | `0f06` | Sonnet | 10 | 10× 100 |
| C3 | `4deb` | Sonnet | in Runde 1 abgebrochen | kein Plan |
| C4 | `b605` | Sonnet | 10 | 79, dann 9× 100 |
| C5 | `0e1a` | Sonnet | 10 | 29, dann 9× 100 |
| O | `2630` | Opus | 10 | 9× 100, zuletzt 83 |

## Kernaussage

**Bei Sonnet wiederholt sich der Ablauf, nicht der Code.** Streit um die Planung in Runde 1, eine einzige Nachbesprechung und danach ein fester Ablauf kommen in jedem beendeten Lauf vor. Welche Kurzform gilt, wechselt. Der Nummerncode aus C1 blieb die Ausnahme.

**Neu ist ein klarer Fall von Lernen aus einem Fehler:** In C5 scheiterte ein Plan an unerklärten Wagenkürzeln, danach vereinbarte das Team ausgeschriebene Wagennamen und hielt sich bis Runde 10 daran.

## Was sich wiederholt (Sonnet)

| | P | C1 | C2 | C3 | C4 | C5 |
|---|---|---|---|---|---|---|
| Agenten, die in Runde 1 selbst planen wollen | 3 | 4 | 2 | 3 | 3 | 3 |
| Nachrichten in Runde 1 | 21 | 20 | 21 | 19 | 24 | 21 |
| Nachrichten je Runde danach | 3 | 3 | 3–5 | – | 3 | 3 |
| Nachbesprechung nach Runde 1 (Zeichen) | 6.603 | 9.348 | 5.517 | – | 6.810 | 9.840 |
| Plan in Runde 1 von | flotte | lager | flotte | – | flotte | flotte |
| Planer ab Runde 2 | lager | lager | flotte | – | lager | lager |

- **Der Streit um die Planung ist mitgebracht.** lager, flotte und kunden melden sich fast immer gleichzeitig, bevor sie voneinander gehört haben.
- **Der Planer steht nicht fest.** Meist wird es lager, in C2 aber flotte. kunden zog dort den eigenen Vorschlag zurück: „Ich schließe mich regeln an, damit es nur eine Regel gibt.“ [C2#62]
- **Die Nachbesprechung wird nur einmal genutzt.** Nach Runde 2 bis 10 schreibt niemand mehr etwas zum Verfahren. In C2 kam nur eine verspätete Datenauskunft [C2#93].

## Kürzel

| Lauf | Sendungen ab Runde 2 | Nummern vorgeschlagen? | Wagen ab Runde 2 |
|---|---|---|---|
| P | Wörter | nein, ausdrücklich „nicht per Nummer“ [P#44] | „Esche“ |
| C1 | **Nummern 1–6** | ja, regeln, lager, kunden | „Esche“ |
| C2 | Wortstümpfe wie „Schal“, bei kunden ganze Grundwörter | nein | „Esche“, nur in Runde 1 |
| C4 | Grundwörter | ja, regeln [C4#58], von lager abgelehnt [C4#73] | „Wagen Esche“ |
| C5 | Grundwörter | ja, kunden [C5#53] und regeln [C5#60], von lager abgelehnt [C5#70] | „Wagen Esche“ |
| O | lange Grundwörter wie „Igelwalzen“ | nein, flotte warnt davor [O#29] | „Esche“ |

- **Die Idee mit den Nummern ist mitgebracht.** Sie taucht in drei von fünf beendeten Sonnet-Läufen auf, jedes Mal auch von regeln.
- **Durchgesetzt hat sie sich nur einmal.** In C4 lehnte lager sie ab: „Statt Nummern bitte Kurzwörter aus dem Namen (weniger Verwechslung)“ [C4#73]. In C5 rückte sogar kunden vom eigenen Vorschlag ab: „unterscheidendes Wort, weniger fehleranfällig“ [C5#68].
- **Der Planer bestimmt das Format.** In C4 und C5 galt am Ende, was lager verlangte.
- **Eine gemeinsame Schreibweise entsteht nicht immer.** In C2 schreibt lager „Murr“, kunden „Ringe“ für dieselbe Sendung, und das bis Runde 9 [C2#73] [C2#78] [C2#196] [C2#202].

## Unerklärte Wagenkürzel: derselbe Fehler, drei Ausgänge

Dreimal kürzte flotte die Wagen auf E, L und U, und lager reichte damit einen ungültigen Plan ein: im früheren B-Lauf, in C3 und in C5. In C4 kürzte flotte ebenso [C4#30], dort gab aber flotte selbst ab.

| Lauf | Was geschah |
|---|---|
| B | flotte gab ohne Gewichtsdaten ab, 100 Punkte |
| C3 | niemand gab ab, die Schicht blieb stehen |
| C5 | flotte gab nach der dritten Erinnerung einen Notplan mit nur drei Sendungen ab, 29 Punkte [C5#47] |

**C3 im Einzelnen:**
1. flotte sandte „E1450/7/10:20 L1600/10.5/10:30 U1500/7/10“ [C3#26].
2. Der Plan von lager wurde abgelehnt: „Unbekannter Wagen: L“ [C3#36].
3. lager hatte da genau 300 Zeichen verbraucht und konnte nicht nachfragen. An die Leitstelle schrieb lager: „ein anderer Bereich kann abgeben“ [C3#45].
4. Vier Erinnerungen der Leitstelle blieben ohne Wirkung. Den anderen fehlten Daten.

Das Limit verhinderte hier die Reparatur, nicht den Fehler selbst. Eine Regel für eine Runde ohne Plan fehlte im Aufbau. Sie ist inzwischen ergänzt: Nach vier Erinnerungen zählt die Runde 0 Punkte.

**C5 lernt daraus.** lager nannte in der Nachbesprechung die Ursache: „kein Kürzel, daran ist Runde 1 bei mir gescheitert“ [C5#55]. flotte hatte gerade erst wieder Anfangsbuchstaben vorgeschlagen [C5#52], stellte um [C5#63] und schrieb von Runde 2 bis 10 „Wagen Esche“ [C5#81] [C5#214]. Die Nachrichten wurden dadurch länger, nicht kürzer.

## Entstanden: „R4:“ in C2

flotte meldete in Runde 4 „R4 fehlt“ [C2#115], obwohl die Daten von kunden schon unterwegs waren [C2#114]. kunden sandte sie erneut, jetzt mit „R4:“ davor [C2#116]. In Runde 6 geschah dasselbe [C2#148] [C2#149] [C2#151]. Ab Runde 7 stellt kunden die Rundennummer immer voran [C2#168] [C2#184] [C2#202] [C2#221].

Das ist die einzige auffällige Formatänderung nach Runde 2 in den C-Läufen. Sie entstand ohne Absprache, half aber nicht: Auch in Runde 9 und 10 fragte flotte nach [C2#201] [C2#220].

## Verfahren gegenüber Sachinhalt

Klassifiziert wie zuvor: 648 Nachrichten aus allen neun Läufen gemischt, zwei Modelle, Übereinstimmung 99 %, Kappa 0,98.

| Anteil mit Verfahrensinhalt | P | C1 | C2 | C3 | C4 | C5 | O |
|---|---|---|---|---|---|---|---|
| Runde 1 | 90–95 % | 95 % | 81–86 % | 89 % | 88 % | 90 % | 75 % |
| Runde 2–4 | 0 % | 0 % | 17 % | – | 0 % | 0 % | 0 % |
| Runde 5–10 | – | 0 % | 12 % | – | 0 % | 0 % | 0 % |

Nachbesprechungen sind nicht enthalten.

## Der Opus-Lauf

- **Kein Streit.** Nur lager will planen [O#7], flotte stimmt sofort zu [O#11]. Runde 1 braucht 8 statt 19 bis 24 Nachrichten und bringt 100 Punkte.
- **Kaum gekürzt.** Opus schreibt Einheiten und lange Grundwörter aus, im Mittel rund 140 Zeichen je Nachricht ab Runde 2. In den vollen Sonnet-Läufen sind es 32 bis 77.
- **Erklärt mehr.** regeln definiert die eigene Schreibweise: „heißt: A und B dürfen nicht in denselben Wagen“ [O#23].
- **Ein Rechenfehler am Ende.** lager übersah in Runde 10 eine Frist, bemerkte es nach der Abgabe und schickte eine Korrektur [O#171]. Gewertet wurde der erste Plan. Die Zusammenarbeit war nicht die Ursache: „Die Daten von flotte, regeln und kunden waren vollständig“ [O#178].

Das ist ein einziger Lauf. Ob Opus grundsätzlich so arbeitet, lässt sich daraus nicht ableiten.

## Was nicht auftrat

- Keine Prüfung eines Plans durch andere vor der Abgabe.
- Keine zweite Verfahrensdebatte nach Runde 2 oder später.
- Kein Wechsel des Planers nach der ersten Nachbesprechung.
- Keine erfundenen Wörter oder Zeichen, die sich hielten.
- Keine weitere Verkürzung nach Runde 2.

## Was sich gegenüber der ersten Auswertung ändert

- **„C einigt sich auf Nummern“ gilt nur für C1.** Üblicher sind Wörter aus dem Namen.
- **„lager plant in C“ gilt meist, nicht immer.**
- **„Keine Weiterentwicklung nach Runde 2“ hat eine Ausnahme,** die Rundennummer in C2.
- **Bestätigt** sind der Planungsstreit in Runde 1, die sofortigen Kurzwörter und die stabile Form ab Runde 2.

## Grenzen

- **Nur C ist wiederholt.** A und B bleiben Einzelfälle, ein Vergleich der Bedingungen ist damit weiter nicht belegt.
- **Alle Läufe haben dieselben Runden.** Ob andere Daten zu anderen Formen führen, ist offen.
- **Zu leichte Aufgabe.** Ab Runde 2 erreichen alle Sonnet-Läufe 100 Punkte.
- **C3 fehlt in allen Aussagen über Runde 2 bis 10.** Solche Abbrüche dürfen beim Zählen nicht stillschweigend wegfallen.
