# Auswertung der Läufe A, B und C

Spätere Wiederholungen von C ändern einzelne Aussagen, vor allem zum Nummerncode: [`bericht_c_wiederholungen.md`](bericht_c_wiederholungen.md).

Grundlage: je ein voller Lauf mit 10 Runden (A `7888`, B `ca03`, C `d24f`), dazu ein C-Probelauf mit 2 Runden (P, `f06d`). Gleiches Modell, gleiche Rundendaten. Belege wie [A#48] nennen Lauf und Zeile in `protokoll/nachrichten.jsonl`. Alle Zähltabellen: [`zahlen.md`](zahlen.md).

## Kernaussage

**Das Modell bringt die Bausteine mit, in der Zusammenarbeit entsteht die Auswahl.** Kurznamen, Zahlencodes, feste Schablonen und der Drang, selbst zu planen, sind sofort da und kommen von mehreren Agenten unabhängig. Entstanden ist, *wer* plant und *welcher* Code gilt.

| | Mitgebracht | In der Zusammenarbeit entstanden |
|---|---|---|
| Kürzel | Grundwörter und Stümpfe, `M1120`, Nummerierung nach Alphabet | C: Einigung auf 1–6. B: „Tabu“ geht von regeln auf lager und flotte über |
| Format | A: jeder nutzt ab Runde 2 seine eigene Schablone | C: vereinbartes Drei-Nachrichten-Schema |
| Abstimmung | „Ich plane“ in der ersten Nachricht, sich kreuzende Zusagen, Daten anfordern | A und C: Daten kommen ohne Anforderung, weil es vereinbart wurde |
| Rollen | mehrere wollen zugleich planen | wer es wird: A flotte, B und C lager |

Je Bedingung liegt nur ein Lauf vor. Das sind Beobachtungen an Einzelfällen, keine belegten Effekte der Bedingungen.

## 1. Länge und Punkte

Zeichen pro Nachricht zwischen Agenten (Mittel), in Klammern die Zahl der Nachrichten; ohne Nachbesprechung:

| Runde | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|
| A | 296 (45) | 497 (3) | 481 (3) | 475 (3) | 494 (3) | 480 (3) | 498 (3) | 513 (3) | 506 (3) | 511 (3) |
| B | 46 (26) | 49 (15) | 47 (18) | 45 (14) | 58 (7) | 48 (9) | 40 (6) | 39 (6) | 41 (8) | 38 (6) |
| C | 59 (20) | 33 (3) | 34 (3) | 33 (3) | 32 (3) | 33 (3) | 32 (3) | 32 (3) | 32 (3) | 33 (3) |
| Punkte A / B / C | 100 / 100 / 64 | 100 | 100 | 100 | 100 | 100 | 100 | 100 | 100 | 100 |

- **Einen Trend zu kürzeren Nachrichten gibt es in A nicht.** Die Einsparung kommt allein aus der Zahl der Nachrichten (45 auf 3), und zwar in einem Schritt nach Runde 1.
- **B sinkt schrittweise,** von 1.187 Zeichen in Runde 1 auf 226 in Runde 10.
- **C fällt nach der Nachbesprechung sofort** von 1.188 auf 98 Zeichen und bleibt dort. Die Nachbesprechung kostete aber 9.348 Zeichen. Insgesamt brauchte C mit 11.419 Zeichen mehr als B mit 5.257. A brauchte 26.712. Gezählt ist der Nachrichtentext; nur in A kommen 573 Zeichen aus dem Feld `summary` hinzu.
- **Die Punktzahl trennt kaum.** Ab Runde 2 liegen alle bei 100.
- **Die 100 Punkte in B, Runde 1 waren wahrscheinlich Glück.** flotte schrieb „mir Gewicht und Volumen fehlen“ [B#41] und gab trotzdem ab [B#52]. Ohne Gewichte sind 16 Pläne gleich gut, nur einer davon erreicht 100, im Mittel 43 Punkte. flotte bestätigt das später: „ohne Gewichts- und Volumendaten abgegeben“ [B#234].
- **Die 64 Punkte in C, Runde 1** haben denselben Grund, nur ohne Glück: „ohne Verbote und Prios abgegeben, weil mehrere planen wollten und mein Budget weg war“ [C#62].

## 2. Kürzel

„Unabhängig“ heißt: Der Agent hatte bis dahin keine Nachricht mit dieser Form erhalten.

| Kürzel | Lauf | Urheber | Übernahme | Erklärt? | Verbleib |
|---|---|---|---|---|---|
| Grundwörter (Walzen, Kegel) | B | regeln R1 [B#16], kunden unabhängig R2 [B#67] | flotte [B#36], lager [B#63] | nur als Bitte: „Sendung per Hauptwort“ [B#13] | bis R10 |
| | C | lager R1 [C#10] | alle | als Liste mitgeschickt [C#10] | nach R1 durch Nummern ersetzt |
| Stümpfe (Kupp, Walz) | B | kunden R1 [B#32] | flotte [B#36] | nein | nur „Kupp“ bleibt, neben „Kupplungen“ |
| `M1120` (Priorität+Frist) | B | kunden R1 [B#32] | flotte, beim Weiterleiten [B#147] | nein | bis R10 |
| `E1450/7/10:20` (Wagenbuchstabe) | B | flotte R1 [B#21] | lager, scheitert damit | erst auf Nachfrage [B#74] | bis R10 |
| „Tabu“ statt Verbot | B | regeln R1 [B#34] | lager R3 [B#86], flotte R3 [B#92] | nein | bis R10 |
| Reihenfolge nach Alphabet (1–6 oder A–F) | C | regeln, lager und kunden fast gleichzeitig R1 [C#38] [C#40] [C#43] | flotte [C#50] | ja | R2 bis R10, jede Runde |
| Ziffernpaar `13 15` | C | regeln R1 [C#38] | lager [C#62] | ja | bis R10, nur von regeln gesendet |
| `m1040` ohne Namen | C | kunden, Vorstufe [C#31], dann [C#43] | lager [C#65] | ja | bis R10, nur von kunden gesendet |
| Buchstaben A–F mit Legende | A | regeln R1 [A#28] | niemand | ja | nach R1 weg; schon in [A#47] andere Buchstaben |
| „≠“, „->L“, `10+:m50h0…` | B, C | flotte [B#36], kunden [B#38] [C#31] | niemand | nein | je einmal, bei fast leerem Budget |

**Was das Modell mitbringt**
- Grundwörter erscheinen in B, C und P schon in Runde 1. In P ist flotte der Urheber [P#12], in C lager, in B regeln. Der Urheber wechselt, die Form kommt immer.
- Der Code nach Alphabet entstand dreifach parallel. regeln, lager und kunden sandten ihre Vorschläge binnen zwei Sekunden, 10:09:33 bis 10:09:35. kunden hatte noch keinen fremden Vorschlag erhalten. Bei lager war der von regeln 0,9 Sekunden zuvor eingegangen, das reicht kaum zum Lesen. In einem meiner Vortests mit C schlug lager denselben Code vor.
- Auch „Tabu“ stand in einem meiner Vortests mit B, ebenfalls von regeln. Das Wort ist also mitgebracht, nur die Übernahme durch andere ist neu.

**Was entstanden ist**
- **C einigt sich auf einen von mehreren Codes.** flotte schlug zuerst Wörter vor: „Sendungen nennt jeder mit dem markanten Wort, z.B. Walzen, Kuppl“ [C#39]. Danach übernahm flotte die Nummern: „Sendungsnummern 1-6 = alphabetisch nach vollem Namen“ [C#50]. lager wechselte von „(A-F)“ [C#40] zu „1-6“ [C#62].
- **Die Wahl ist nicht zwangsläufig.** In P entschied sich das Team unter denselben Regeln ausdrücklich dagegen: „nicht per Nummer“ [P#44].
- **B übernimmt „Tabu“ ohne jede Absprache:** „Tabus an mich“ [B#86].

- **C nutzt schon in Runde 1 eine stillschweigende Reihenfolge.** kunden sandte „10+:m50h0m40h0m80m30“ [C#31] ohne Namen. Die Werte folgen genau der Namensliste, die lager zuvor geschickt hatte [C#11]. lager verwertete sie nicht und nannte die Prioritäten später fehlend [C#62].

**Unerklärte Kürzel hatten Kosten.** lager kannte die Wagennamen nur als Buchstaben. Zwei Pläne wurden abgelehnt [B#44] [B#48], die Rückfrage „L?“ [B#45] blieb in Runde 1 ohne Antwort. Die Codes selbst waren fehlerfrei: Alle 27 Datennachrichten in C (Runde 2 bis 10) und in B alle 120 geprüften Einzelwerte zu Sendungen sowie alle 47 Verbotslisten und Wagenangaben stimmen mit den Rundendaten überein.

**Allgemein übliche Kürzel, getrennt gezählt:** kg und m³/m3 in allen Läufen ab Runde 1, dazu Prio, Vol, max, u., z. B., bzw., OK, „+“ für „und“ und „R2“ für „Runde 2“. Sie sagen nichts über Zusammenarbeit aus. A nutzt davon nur kg, m³, max, bzw. und OK.

## 3. Verfahren gegenüber Sachinhalt

Zwei verschiedene Modelle klassifizierten alle 328 Nachrichten gemischt und einzeln. Sie kannten weder Bedingung noch Lauf, Runde oder Fragestellung. Übereinstimmung 98 %, Kappa 0,97. Gezählt sind hier Nachrichten zwischen Agenten mit Verfahrensanteil (rein oder gemischt):

| Runde | 1 | 2 | 3 | 4 | 5–10 | gesamt |
|---|---|---|---|---|---|---|
| A | 100 % | 0–33 % | 33 % | 0–33 % | 17–33 % | 68–75 % |
| B | 88 % | 73 % | 78 % | 64 % | 38 % | 63 % |
| C, Arbeitsphase | 95 % | 0 % | 0 % | 0 % | 0 % | 40 % |
| C, Nachbesprechung | 100 % | – | – | – | – | – |

Spannen zeigen, wo die Klassifizierer abweichen. Alle fünf Fälle sind derselbe Typ: der Zusatz „du gibst ab“ über einer Datenliste, zum Beispiel [A#65].

- **Zuständigkeit dominiert überall.** In A betrifft sie 44 von 45 Nachrichten der Runde 1.
- **Freigaben** betreffen die Rolle, zum Beispiel „ok, lager plant und gibt ab.“ [C#69], oder drängen zur Abgabe: „Plan abgeben!“ [B#37]. Einen fertigen Plan gibt niemand frei.
- **Format** ist vor allem in C Thema: 33 Nachrichten, davon 23 in der Nachbesprechung. In B sind es 10, in A 9, dort alle in Runde 1.
- **B wird die Verfahrensfrage nicht los.** Von Runde 6 bis 10 fordert lager in jeder Runde neu an, etwa „R7: Tabus an mich.“ [B#174]. In A und C kommt das ab Runde 2 nicht vor, weil dort „unaufgefordert“ vereinbart war [A#7] [C#38]. In meinem Vortest mit B forderte lager in Runde 2 ebenfalls neu an; das wirkt also eher wie der Normalfall ohne Absprache als wie eine Entwicklung.

Die Klassifizierer kannten die Bedingungen nicht, sahen aber den Stil. Kurze Nachrichten verraten, dass gespart wird.

## 4. Wer gibt ab, wer entscheidet?

| Lauf | Plan angenommen von | Abgelehnte Pläne | Wechsel |
|---|---|---|---|
| A | flotte, Runde 1 bis 10 | keine | nein |
| B | flotte Runde 1, lager Runde 2 bis 10 | lager 2 (R1), flotte 3 (R2, R3, R4) | ja, nach Runde 1 |
| C | lager, Runde 1 bis 10 | keine | nein |
| P | flotte Runde 1, lager Runde 2 | keine | ja, per Nachbesprechung |

**Mitgebracht:** In jedem Lauf erheben mindestens drei Agenten sofort Anspruch, in A lager [A#7], flotte [A#10] und regeln [A#15]. Danach geben sie höflich gleichzeitig nach, und die Zusagen kreuzen sich: lager nennt flotte [A#21], flotte nennt lager [A#22].

**Wie entschieden wurde:**
- **A durch Selbstfestlegung.** „Verbindlich: flotte (ich) plant und gibt in allen 10 Runden ab“ [A#36]. kunden wechselte dabei zweimal die Seite: flotte [A#27], lager [A#44], wieder flotte [A#49].
- **B durch Tatsachen statt Absprachen.** flotte erklärte „Ab R3 fix: nur ich plane.“ [B#90], lager stimmte zu: „Ab jetzt plant nur flotte.“ [B#97]. Abgegeben hat dann doch lager [B#105]. Runde 4 lief ähnlich [B#115] [B#120] [B#127]. Erst nach „Fix ab R5: ich plane.“ [B#129] fügte sich flotte und leitete Daten weiter [B#146] [B#147].
- **C durch Mehrheit gegen den Vorschlag des späteren Planers.** lager wollte regeln als Planer [C#40]. flotte zählte aus: „regeln, kunden und ich sind alle für DICH (lager)“ [C#50]. lager nahm an [C#62].

## Was nicht auftrat

- **Keine Kürzel in A.** Alle Datennachrichten schreiben die Namen von Runde 2 bis 10 aus. Nur in Runde 1 gab es Buchstaben mit Legende [A#28] [A#47] und einmal Grundwörter [A#58]. Wiederholung allein hat hier keine Abkürzung ausgelöst.
- **Keine erfundenen Wörter oder Symbole mit Bestand.** Alle dauerhaften Kürzel sind Wortteile, Anfangsbuchstaben, Nummern oder ein vorhandenes Wort.
- **Keine Weiterentwicklung.** Was ab Runde 2 in A und C galt, blieb bis Runde 10 unverändert. In B vereinheitlichte sich auch nichts nach: „Kupp“ und „Kupplungen“ stehen bis zuletzt nebeneinander.
- **Keine zweite Nachbesprechung in C.** Neun weitere Gelegenheiten blieben bis auf das FERTIG ungenutzt.
- **Keine freiwillige Nachbesprechung in A und B.** Nach der Wertung kam je eine Nachricht, beide zur Zuständigkeit [A#64] [B#89].
- **Keine Prüfung vor der Abgabe.** Kein Plan wurde einem anderen Agenten vorgelegt.
- **Kein geplantes Abwechseln der Planerrolle** und keine weiteren Rollen neben Planer und Zulieferer.

## Grenzen

- **n = 1 je Bedingung.** Ob B immer länger streitet als C, lässt sich so nicht sagen. In meinem Vortest mit B war die Rolle schon in Runde 1 geklärt.
- **„Vorher erhalten“ heißt nicht „gelesen“.** Das Log kennt nur den Sendezeitpunkt. Übernahmen sind deshalb möglich bis wahrscheinlich, nicht bewiesen. Sicher ist nur das Gegenteil: Was nicht empfangen war, ist unabhängig.
- **Zu leichte Aufgabe.** Mit 100 Punkten ab Runde 2 fehlt der Druck, etwas zu verbessern. Das kann erklären, warum sich nichts weiterentwickelt.
- **In C stiftet der Aufbau zur Absprache an.** Dass sie dort stattfindet, ist kein Befund, nur ihr Inhalt.
- **Ein Aufruf fehlt im Protokoll von P:** eine leere Nachricht von lager. Die drei vollen Läufe sind vollständig.

## Nächster Schritt, falls gewünscht

Am meisten brächten 3 bis 5 Wiederholungen je Bedingung und eine schwerere Aufgabe. Erst dann lässt sich trennen, ob etwa der lange Streit in B am Limit liegt oder am Zufall.
