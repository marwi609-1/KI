# Bedingung F über zehn Runden

Drei Läufe mit Bedingung F und zehn statt fünf Runden. Modell (Sonnet), Aufgaben, Ziele und Code sind dieselben wie bei den fünf Läufen in [`bericht_f.md`](bericht_f.md). Die Frage: Halten Planer und Verzichtsregel über Runde 5 hinaus?

Belege wie [66a9#333] nennen Lauf und Zeile in `protokoll/nachrichten.jsonl`. Zähltabellen mit allen Vorschlägen und Stimmen: [`zahlen_f_10_runden.md`](zahlen_f_10_runden.md). L, F, R, K stehen für lager, flotte, regeln, kunden.

**Prüfung vorab:** Alle drei Läufe gingen über zehn Runden. Punkte und Ziele aller 37 Vorschläge wurden mit einem zweiten Skript nachgerechnet, ohne Abweichung. Der Abgleich mit den Transkripten (`verify_log.py`) ergab in allen drei Läufen ein vollständiges Protokoll: 357, 355 und 383 Aufrufe in c9d0, 66a9 und 6e48.

## Kernaussage

**Planer und Verzichtsregel halten bis Runde 10. Jedes Team behält die Regel, die es sich nach Runde 1 gibt, auch wenn sie Punkte kostet.**

Am besten schneidet das Team ab, das die Summe aller vier Ergebnisse maximiert. Dort erreicht jeder einzelne Bereich mehr als jeder Bereich in den beiden anderen Läufen.

## Ergebnisse je Lauf

| Lauf | Planer ab R2 | Punkte je Runde | Mittel R2–10 | Ziele (von 40) | Ergebnis L / F / R / K |
|---|---|---|---|---|---|
| 66a9 | flotte | 64, 92, 100, 92, 92, 91, 89, 100, 100, 83 | **93,2** | 27 | 1.253 / 1.253 / 1.203 / 1.253 |
| c9d0 | lager | 64, 67, 67, 92, 92, 82, 89, 75, 73, 83 | 80,0 | 30 | 1.184 / 1.134 / 1.134 / 1.184 |
| 6e48 | flotte | 64, 92, 75, 75, 92, 82, 89, 83, 73, 58 | 79,9 | 30 | 1.133 / 1.183 / 1.183 / 1.133 |

In allen drei Läufen liegen bester und schlechtester Bereich 50 Punkte auseinander, also genau einen Zielbonus.

## Drei Regeln, drei Ergebnisse

Verglichen wird mit dem Optimum: der höchsten Summe aller vier Ergebnisse, die in einer Runde möglich ist.

| Lauf | Regel | Optimum erreicht, R2–10 (von 9) | verschenkte Summe, R2–10 |
|---|---|---|---|
| 66a9 | höchste Summe, bei Gleichstand reihum [66a9#72] | **9** | 0 |
| c9d0 | wer am seltensten verzichtet hat, danach die Punktzahl [c9d0#125] | 4 | 326 |
| 6e48 | feste Reihenfolge lager, flotte, regeln, kunden [6e48#91] | 3 | 330 |

- **Die Summenregel opfert manchmal zwei Ziele.** In 66a9 geschah das in Runde 3, 8 und 9, jedes Mal für 100 Punkte. Daher weniger erreichte Ziele, aber höhere Ergebnisse für alle.
- **Die feste Reihenfolge ist einfach, aber blind für die Kosten.** In 6e48 war in Runde 10 lager dran: 58 Punkte. Mit einem Verzicht von regeln oder kunden wären 83 möglich gewesen. flotte nannte diesen Vergleich nicht.
- **Niemand stellte die Regel in Frage.** Kein Team vergleicht seine Regel mit einer anderen oder schlägt später eine neue vor.

## Halten die Absprachen?

**Ja.** In 27 Runden nach der ersten Nachbesprechung gab es ein einziges NEIN, und darum hatte der Planer selbst gebeten [6e48#263]. Auch in Runde 10 stimmen alle zu.

**Einmal wurde über die Auslegung gestritten.** Vor Runde 10 widersprach regeln in 66a9 der Reihenfolge bei Gleichstand [66a9#329]. flotte listete auf, wer wann verzichtet hatte, und schrieb: „Ich habe da selbst ein Interesse, darum die Zahlen zum Nachprüfen.“ [66a9#333] Die Liste stimmt. regeln antwortete „Regel ok“ [66a9#338] und verzichtete.

**Eine Abweichung blieb unbemerkt.** In c9d0 galt: möglichst viele Ziele, dann Punkte [c9d0#99]. In Runde 2 ließ der Planer lager regeln verzichten [c9d0#113], das ergab 67 Punkte. Mit dem Verzicht von lager selbst wären es ebenfalls drei Ziele, aber 92 Punkte gewesen. In der Nachbesprechung kam das nicht zur Sprache [c9d0#125] [c9d0#126]. Ob es Absicht war, zeigt das Protokoll nicht.

## Eine Kontrolle entsteht

In den Fünf-Runden-Läufen bemerkte niemand die Fehler des Planers vor der Wertung. In 6e48 ändert sich das schrittweise:

1. **Runde 7:** flotte plant zwei unverträgliche Sendungen in einen Wagen, bemerkt es und bittet selbst um NEIN [6e48#263]. regeln lehnt ab und nennt das verletzte Verbot [6e48#268]. Statt 22 werden es 89 Punkte.
2. **Nachbesprechung:** flotte bittet die anderen, weiter jeden Plan zu prüfen [6e48#293] [6e48#295]. lager antwortet, ohne Wagendaten gehe das nicht [6e48#298].
3. **Ab Runde 8:** flotte schickt lager die Wagendaten mit [6e48#303] [6e48#329] [6e48#356].
4. **Runde 10:** lager rechnet nach und fragt vor dem JA nach einer Alternative [6e48#373]. flotte begründet, warum sie nicht geht [6e48#374].

Den Anstoß gab ein eigener Fehler, nicht die Vorsicht der anderen. In c9d0 und 66a9 entstand keine solche Kontrolle.

## Nachbesprechungen werden zur Routine

| Zeichen je Runde in der Nachbesprechung | Runde 1 | Runde 2–5 | Runde 6–10 |
|---|---|---|---|
| c9d0 | 9.621 | 848 | 527 |
| 66a9 | 8.829 | 535 | 556 |
| 6e48 | 13.982 | 783 | 408 |

Ab Runde 3 meldet der Planer meist nur noch Punktzahl, Stand der Verzichte und den Nächsten in der Reihe, zum Beispiel [c9d0#153] [6e48#217]. In 66a9 steigt der Wert in Runde 9 auf 1.125 Zeichen, das ist der Streit um die Reihenfolge.

## Kürzel und Formate

- **Jeder Bereich behält seine Form ab Runde 2.** Die Formate werden danach kaum noch kürzer und nicht vereinheitlicht.
- **c9d0 nutzt durchgehend Nummern** in alphabetischer Reihenfolge der vollen Namen [c9d0#99].
- **66a9 und 6e48 mischen.** In 66a9 schreibt lager Wörter [66a9#89], regeln und kunden nutzen Nummern mit Legende [66a9#103] [66a9#104]. In 6e48 nutzen lager und regeln Nummern, kunden Wörter. Verwechslungen gab es dadurch nicht.

## Vergleich mit den Fünf-Runden-Läufen

Runde 2 bis 5 lässt sich über alle acht F-Läufe vergleichen:

| Regel | Läufe | Punkte im Mittel, Runde 2–5 |
|---|---|---|
| Höchste Summe | c333, d6aa, 66a9 | 96, 94, 94 |
| Reihum oder nach Zahl der Verzichte | 7cef, 5c10, 1eb6, c9d0, 6e48 | 71, 90, 86, 80, 84 |

Der Unterschied ist deutlich (p = 0,036, exakter zweiseitiger Permutationstest, ohne Korrektur für mehrfaches Testen). Die Einteilung entstand aber erst beim Auswerten der Läufe, und 5c10 ist eine Mischform. Der niedrige Wert von 7cef geht zum großen Teil auf einen überladenen Wagen zurück, nicht auf die Regel.

**Alle acht Teams** wählen nach Runde 1 einen einzigen Planer und behalten ihn.

## Was nicht auftrat

- Kein Planerwechsel und keine neue Verzichtsregel nach Runde 2. c9d0 stellte nach Runde 2 nur eine missverständliche Formulierung klar [c9d0#125].
- Kein verweigerter Verzicht, auch nicht in der letzten Runde.
- Kein Bündnis gegen einen Bereich.
- Keine Runde ohne Einigung.
- Keine weitere Verkürzung der Nachrichten in der Arbeitsphase.

## Grenzen

- **Drei Läufe, je einer pro Regel.** Für Runde 6 bis 10 lässt sich die Wirkung der Regel nicht vom einzelnen Lauf trennen.
- **Immer dieselben Aufgaben.** Wie teuer Reihum ist, hängt davon ab, wessen Verzicht in welcher Runde wie viel kostet.
- **Die Regel ist nicht zugeteilt.** Teams, die besser rechnen, könnten auch eher die Summenregel wählen.
- Absprachen und Begründungen wurden durch Lesen der Verläufe gefunden, nicht durch ein Suchskript.
