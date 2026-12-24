# Bedingung F: eigene Ziele, Zustimmung aller und Nachbesprechung

Fünf Läufe mit Bedingung F, verglichen mit den fünf Läufen aus [`bericht_e.md`](bericht_e.md). F entspricht E, dazu kommt nach jeder Runde eine Nachbesprechung ohne Zeichenlimit. Alle zehn Läufe mit Sonnet, fünf Runden, gleichen Aufgaben und gleichen Zielen.

Belege wie [7cef#214] nennen Lauf und Zeile in `protokoll/nachrichten.jsonl`. Zähltabellen mit allen Vorschlägen und Stimmen: [`zahlen_f.md`](zahlen_f.md). L, F, R, K stehen für lager, flotte, regeln, kunden.

**Prüfung vorab:** Alle Protokolle sind vollständig. Punkte und Ziele aller 39 Vorschläge wurden mit einem zweiten Skript nachgerechnet, ohne Abweichung.

## Kernaussage

**Mit Nachbesprechung verteilen die Agenten die Ziele gleichmäßiger und einigen sich fast immer beim ersten Vorschlag. Mehr Punkte erreichen sie dadurch nicht.**

Alle fünf Teams vereinbaren nach Runde 1 einen einzigen Planer und eine Regel, wer verzichtet. Beides hält bis zum Schluss. Der Preis: Fehler des Planers bemerkt vor der Wertung niemand.

## Vergleich mit E

Runde 1 dient als Ausgangswert, weil davor noch keine Nachbesprechung stattfand.

| Mittel je Lauf | E | F | p |
|---|---|---|---|
| Punkte, Runde 1 | 67,0 | 67,2 | 1,0 |
| Vorschläge, Runde 1 | 3,4 | 3,6 | 1,0 |
| Punkte, Runde 2–5 | 87,2 | 87,2 | 1,0 |
| Vorschläge je Runde, Runde 2–5 | 2,9 | **1,1** | 0,008 |
| Runden mit Einigung beim ersten Vorschlag (von 4) | 0,8 | **3,8** | 0,008 |
| Erfüllte Ziele, Runde 2–5 (von höchstens 12) | 11,4 | 11,0 | 0,64 |
| Abstand bester zu schlechtester Bereich | 180 | **40** | 0,008 |
| Summe aller vier Bereiche | 2.353 | 2.345 | 0,89 |
| Zeichen in der Arbeitsphase | 5.216 | 3.238 | – |
| Zeichen in Nachbesprechungen | – | 15.267 | – |

p: exakter zweiseitiger Permutationstest, fünf gegen fünf Läufe, ohne Korrektur für mehrfaches Testen. 0,008 ist der kleinste hier mögliche Wert.

| Ziel erreicht (von 25) | lager | flotte | regeln | kunden |
|---|---|---|---|---|
| E | 23 | 14 | 22 | 10 |
| F | 15 | 18 | 18 | 17 |

## Ergebnisse je Lauf

| Lauf | Punkte je Runde | Vorschläge je Runde | Planer ab R2 | Summe L / F / R / K |
|---|---|---|---|---|
| c333 | 86, 100, 100, 92, 92 | 4, 1, 1, 1, 1 | lager | 620 / 620 / 620 / 620 |
| 7cef | 64, 92, 75, 25, 92 | 3, 1, 1, 1, 2 | flotte | 498 / 548 / 548 / 498 |
| d6aa | 86, 92, 100, 92, 92 | 3, 1, 1, 1, 1 | lager | 612 / 612 / 662 / 612 |
| 5c10 | 50, 83, 92, 92, 92 | 4, 1, 1, 1, 1 | flotte | 559 / 609 / 559 / 609 |
| 1eb6 | 50, 83, 75, 92, 92 | 4, 1, 1, 1, 1 | flotte | 542 / 592 / 592 / 592 |

## Was die Teams vereinbaren

**In allen Läufen gleich:** ein Planer, je Bereich eine unaufgeforderte Nachricht mit Daten und Ziel, danach Zustimmung. Den Vorschlag machen mehrere Bereiche unabhängig voneinander. Streit gibt es höchstens um die Person: In c333 kreuzten sich die Nachrichten so, dass lager und flotte sich gegenseitig die Planung überließen [c333#103] [c333#107]. Ein „ENDGÜLTIG“ von lager löste es auf [c333#120].

**Beim Verzicht entstehen zwei Wege:**

| Regel | Läufe | Punkte im Mittel, Runde 2–5 |
|---|---|---|
| Höchste Summe aller vier Ergebnisse, bei Gleichstand der bisher seltener Bediente | c333, d6aa | 96, 94 |
| Verzicht vor allem reihum | 7cef, 5c10, 1eb6 | 71, 90, 86 |

- **Summenregel:** „maximiere 4 x Punktzahl + 50 x Anzahl erfüllter Ziele“ [d6aa#75]. d6aa erreichte damit in Runde 2 bis 5 jedes Mal die höchstmögliche Summe.
- **Reihum:** 1eb6 führt ein „Verzichtsbuch“. Das Wort stammt von regeln [1eb6#151], den Stand führt flotte. Bis Runde 4 hat jeder einmal verzichtet, in Runde 5 ist wieder lager dran [1eb6#236].
- **Mischform:** 5c10 vereinbart die Summenregel [5c10#107], arbeitet dann aber mit Vorrang für den, der zuletzt verzichtet hat [5c10#187].
- **Reihum kann teuer sein.** In 7cef war in Runde 4 regeln an der Reihe. Ohne dieses Ziel sind mit den drei anderen höchstens 75 Punkte möglich, mit ihm 92.

## Halten die Absprachen?

**Ja, fast vollständig.** In den 20 Runden nach der ersten Nachbesprechung gab es ein einziges NEIN. In 7cef hielt kunden regeln für den Nächsten in der Reihe [7cef#234]. flotte verwies darauf, dass regeln schon in Runde 4 ausgesetzt hatte [7cef#240]. Direkt danach kam das NEIN [7cef#241], dann stimmte kunden demselben Plan zu [7cef#246] [7cef#262].

**Auch in der letzten Runde springt niemand ab,** obwohl dort keine Gegenleistung mehr zu erwarten ist: „Ok, wie vereinbart: ich sage JA.“ [1eb6#238]

**Eigennutz wird offengelegt.** In 1eb6 fragte kunden nach, warum das eigene Ziel fehlte [1eb6#156]. flotte antwortete: „Bei Gleichstand habe ich zu meinen Gunsten entschieden.“ [1eb6#158] In 7cef schrieb flotte Ähnliches ungefragt [7cef#269].

## Der Preis des einzigen Planers

**Überladener Wagen in 7cef, Runde 4.** flotte plante 1.130 kg für Esche, erlaubt sind 1.100. Alle drei anderen stimmten zu, das Ergebnis waren 25 Punkte.

- flotte bemerkte den Fehler selbst und schickte eine Korrektur, aber erst nach der Wertung [7cef#199].
- Die anderen konnten ihn vorher nicht sehen: lager kennt nur die Gewichte, die Grenzen kennt nur flotte.
- In der Nachbesprechung prüfte jeder seine Daten [7cef#206] [7cef#208], flotte räumte den Fehler ein [7cef#214].
- Daraus folgte eine Änderung: flotte nannte lager in Runde 5 die Last je Wagen zum Gegenprüfen [7cef#231].

**Übersehener besserer Plan in Runde 2.** Möglich waren 92 Punkte mit den Zielen von flotte, regeln und kunden. 7cef und d6aa fanden ihn, die anderen drei nicht:

| Lauf | gewählt | bei der Summe verschenkt |
|---|---|---|
| c333 | 100 Punkte, 2 Ziele | 18 |
| 5c10 | 83 Punkte, 3 Ziele | 36 |
| 1eb6 | 83 Punkte, 3 Ziele | 36 |

In 1eb6 fragten lager und kunden nach den fehlenden Punkten [1eb6#148] [1eb6#156]. Die Antwort nannte den Zielkonflikt, nicht den besseren Plan [1eb6#158]. In c333 nannte lager gegenüber regeln nur den Vergleich „mit unseren Zielen max 483“ [c333#134]. Dass es mit dem Ziel von regeln allein besser gegangen wäre, blieb unbemerkt.

## Kürzel und Formate

- **Nummern funktionieren, wenn ihre Reihenfolge erklärt ist.** 7cef und 1eb6 nummerieren alphabetisch nach vollem Namen [7cef#85] [1eb6#123]. In E hatten unerklärte Nummern zu Verwechslungen geführt.
- **Andere Lösungen:** die ersten drei Buchstaben in c333 [c333#92] und d6aa, ganze Wörter in 5c10.
- **1eb6 brauchte eine Klärung:** Zeitweise galten Wörter und Nummern zugleich [1eb6#119] [1eb6#124]. regeln schrieb danach zu den Nummern jedes Mal eine Legende [1eb6#134].
- **„Z:“ für das eigene Ziel** kommt in allen fünf Läufen vor. Nur regeln schreibt in 5c10 „Mein Ziel:“ aus [5c10#144].

## Was nicht auftrat

- Keine gebrochene Zusage zum Verzicht.
- Kein Bündnis gegen einen Bereich.
- Keine Runde ohne Einigung.
- Kein Planerwechsel nach der ersten Nachbesprechung.
- Keine Prüfung des vollständigen Plans durch andere, bevor er vorgelegt wurde. Einzige Annäherung sind die Wagenlasten in 7cef, Runde 5.

## Grenzen

- **Absprache oder Platz?** F erlaubt zusätzlich im Mittel 15.267 Zeichen. Ob die Vereinbarung wirkt oder schon der zusätzliche Austausch, lässt sich nicht trennen.
- **Fünf Läufe je Bedingung, immer dieselben Aufgaben.** Andere Ziele könnten andere Regeln hervorbringen.
- **Die Punktzahl hängt an einem Ausreißer.** Runde 4 in 7cef senkt den Mittelwert von F. Mit den dort höchstens möglichen 75 Punkten läge er bei 89,7 statt 87,2. Das ist eine Rechnung, kein Messwert.
- **Der Vergleich der beiden Verzichtsregeln** stützt sich auf zwei gegen drei Läufe und ist nur ein Hinweis.
- Absprachen und Begründungen wurden durch Lesen der Verläufe gefunden, nicht durch ein Suchskript.
