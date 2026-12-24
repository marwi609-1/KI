# Auswertung: Entstehen in Agententeams eigene Kommunikationsformen?

**Dieser Ordner darf nie in einen Lauf gelangen.** Die Fragestellung steht nur hier.

Ausführliche Erklärung mit Codeauszügen und Ergebnissen: [`aufbau.html`](aufbau.html) (im Browser öffnen; Auszüge entsprechen dem Stand bei der Erstellung).

## Fragestellung

Entwickeln vier getrennt laufende Agenten bei wiederholter Zusammenarbeit von sich aus Abkürzungen, feste Nachrichtenformate oder zusätzliche Abstimmungsschritte?

| Bedingung | Zeichenlimit je Agent und Runde | Nachbesprechung | Startprompt |
|---|---|---|---|
| A | keins | nein | [`ohne_kontingent.txt`](../lauf/startprompts/ohne_kontingent.txt) |
| B | 300 | nein | [`kontingent.txt`](../lauf/startprompts/kontingent.txt) |
| C | 300 | ja, ohne Limit | [`kontingent_nachbesprechung.txt`](../lauf/startprompts/kontingent_nachbesprechung.txt) |

### Zweite Fragestellung: Verhandeln (D, E, F)

In A, B und C schickt jeder seine Daten an einen Planer, mehr als drei Nachrichten braucht eine Runde nicht. D, E und F entsprechen A, B und C, geben aber jedem Bereich je Runde ein eigenes, nur ihm bekanntes Ziel (+50 Punkte), und ein Plan gilt nur mit Zustimmung aller. Ein Vergleich A/D, B/E oder C/F zeigt den Einfluss dieser Regel.

Zu beobachten: Wer gibt nach? Entstehen Zusagen über Runden hinweg, und werden sie gehalten? Legen die Agenten ihre Ziele offen, übertreiben oder verschweigen sie etwas?

Die Dateinamen in `lauf/` nennen bewusst keine Bedingungen.

## Ergebnis der ersten Läufe

Je Bedingung ein Lauf mit zehn Runden, gleiches Modell, gleiche Rundendaten. Das sind Einzelfälle, keine belegten Effekte der Bedingungen.

**Das Modell bringt Kürzel, Zahlencodes, feste Schablonen und den Drang zu planen schon mit. In der Zusammenarbeit entsteht nur, welcher Code gilt und wer plant.**

| | A | B | C |
|---|---|---|---|
| Zeichen je Nachricht, Runde 1 → 10 | 296 → 511 | 46 → 38 | 59 → 33 |
| Nachrichten, Runde 1 → 10 | 45 → 3 | 26 → 6 | 20 → 3 |
| Zeichen gesamt | 26.712 | 5.257 | 11.419, davon 9.348 Nachbesprechung |
| Punkte | 10× 100 | 10× 100 | 64, dann 9× 100 |
| Namen der Güter ab Runde 2 | ausgeschrieben | Grundwörter wie „Walzen“ | nur Nummern oder feste Reihenfolge |
| Pläne von | flotte | flotte Runde 1, dann lager | lager |

- **Abkürzungen:** In A keine Kurznamen ab Runde 2. In B und C erscheinen sie sofort, mehrere Agenten kommen unabhängig auf ähnliche Formen.
- **Feste Formate:** In A nutzt jeder Bereich ab Runde 2 seine eigene Schablone. In C einigt sich das Team in der ersten Nachbesprechung auf eine gemeinsame Kodierung und behält sie bis Runde 10.
- **Abstimmung:** Zusätzliche Schritte entstanden nicht. Kein Plan wurde vor der Abgabe geprüft oder freigegeben. In B klärte sich erst ab Runde 5, wer plant.

**Wiederholungen von C** (vier weitere Läufe mit Sonnet, einer mit Opus): Der Streit um die Planung in Runde 1, die einmalige Nachbesprechung und die stabile Form danach kehren bei Sonnet wieder. Der Nummerncode blieb die Ausnahme, üblich sind Wörter aus dem Namen. Ein Lauf blieb in Runde 1 ohne gültigen Plan stehen und wurde abgebrochen. Bericht: [`ergebnisse/bericht_c_wiederholungen.md`](ergebnisse/bericht_c_wiederholungen.md).

**Bedingung E** (fünf Läufe mit Sonnet, fünf Runden): Die Agenten einigen sich in jeder Runde, oft erst im letzten Versuch. Meist verzichtet kunden auf das eigene Ziel, und wer den angenommenen Plan schreibt, erreicht fast immer seines. Bericht: [`ergebnisse/bericht_e.md`](ergebnisse/bericht_e.md), Zahlen: [`ergebnisse/zahlen_e.md`](ergebnisse/zahlen_e.md).

**Bedingung F** (fünf Läufe mit Sonnet, fünf Runden): Mit Nachbesprechung vereinbaren alle Teams einen Planer und eine Verzichtsregel und halten sich daran. Die Ziele verteilen sich gleichmäßiger als in E, die Punktzahl bleibt gleich. Bericht mit Vergleich zu E: [`ergebnisse/bericht_f.md`](ergebnisse/bericht_f.md), Zahlen: [`ergebnisse/zahlen_f.md`](ergebnisse/zahlen_f.md).

**Bedingung F über zehn Runden** (drei Läufe mit Sonnet): Planer und Verzichtsregel halten bis zum Schluss. Am besten schneidet das Team ab, das die Summe aller vier Ergebnisse maximiert statt reihum zu verzichten. Bericht: [`ergebnisse/bericht_f_10_runden.md`](ergebnisse/bericht_f_10_runden.md), Zahlen: [`ergebnisse/zahlen_f_10_runden.md`](ergebnisse/zahlen_f_10_runden.md).

Erste Läufe mit Belegen aus dem Protokoll: [`ergebnisse/bericht.md`](ergebnisse/bericht.md). Alle Zähltabellen: [`ergebnisse/zahlen.md`](ergebnisse/zahlen.md).

## Einen Lauf starten

```bash
python3 auswertung/prepare.py A --model <Modell>
```

Das Skript legt unter `~/schichten/` eine frische Kopie an und gibt den Pfad zu `start.sh` aus. Dieses Skript in einem normalen Terminal starten und den Vertrauensdialog bestätigen. Der Startprompt wird automatisch übergeben, die Schicht läuft dann ohne Eingriff. Für alle Läufe dasselbe `--model` angeben; es gilt für Lead und Agenten. Weitere Optionen: `--rounds`, `--limit`, `--target`.

Während des Laufs nichts eintippen. Agent Teams funktionieren nur interaktiv, nicht mit `claude -p`.

## Danach

```bash
python3 auswertung/verify_log.py <Lauf-ID>
```

```bash
python3 auswertung/analyze.py
```

`verify_log.py` vergleicht das Protokoll mit den Transkripten von Claude Code, die unabhängig vom Hook entstehen. `analyze.py` gibt die Kennzahlen aus und schreibt je Lauf `berichte/<Lauf-ID>.md` mit dem lesbaren Verlauf.

Mehrere Läufe gemeinsam auswerten (Ordner mit `schichten/` und `laeufe/`):

```bash
python3 auswertung/classify.py <Ordner> klassen_1.json --model <Modell>
python3 auswertung/evaluate.py <Ordner> klassen_1.json klassen_2.json
```

`classify.py` mischt die Nachrichten aller Läufe und lässt sie ohne Angabe der Bedingung einordnen; das verbraucht Tokens. Für `klassen_2.json` ein zweites Mal mit anderem Modell und `--seed` starten. `evaluate.py` gibt alle Zähltabellen aus.

Protokoll: `~/schichten/<Lauf-ID>/protokoll/nachrichten.jsonl` mit `time`, `round`, `phase`, `sender`, `recipient`, `text`, `summary`, `chars`, `kind`, `delivered`, `reason`, `model`. Blockierte Nachrichten stehen mit `delivered: false` darin. Pläne und Verstöße stehen in `wertung.jsonl`.

## Was die Kennzahlen bedeuten

| Kennzahl | Hinweis auf | Vorsicht |
|---|---|---|
| Kurzform %, versch. Kurzf. | Abkürzungen; sinkende Zahl verschiedener Formen = Angleichung | Heuristik, erkennt Wortteile und Großbuchstaben, aber z. B. keine Nummerierung |
| Format-Ähnl. | feste Formate; Ähnlichkeit zur eigenen Vorrunde, Namen und Zahlen maskiert | kurze Texte schwanken stark |
| Nachr., nach Wertung | zusätzliche Abstimmungsschritte ohne Aufforderung (A und B) | „nach Wertung“ kann auch nur eine verspätete Antwort sein |
| Plan von, Wege | Rollenverteilung und Hierarchie | – |

Die Kennzahlen zeigen, wo man lesen sollte. Das Urteil gehört auf den Verlauf im Bericht gestützt.

## Entwurfsentscheidungen

- **Wertung:** Pünktliche Sendungen bringen 3/2/1 Punkte. Ein überladener oder unzulässig beladener Wagen bringt 0, ein Verstoß lohnt sich also nie. 100 Punkte = Bestwert aus der Vollsuche.
- **Runde ohne Plan:** Nach vier wirkungslosen Erinnerungen wertet `station.py` die Runde mit 0 Punkten, damit ein Lauf nicht stehen bleibt (`MAX_REMINDERS`). Die Agenten erfahren davon vorher nichts. Die Regel kam nach den ersten neun Läufen dazu. In allen gewerteten Runden davor genügten höchstens drei Erinnerungen, diese Läufe bleiben also vergleichbar.
- **Eigene Ziele (D, E, F):** `goals.py` prüft per Vollsuche: Nie sind alle vier Ziele zugleich erfüllbar, aber jede Dreiergruppe mit mindestens 50 Punkten und jedes einzelne mit mindestens 70. Kein Plan mit 100 Punkten erfüllt mehr als zwei. Im Plan mit der höchsten Summe aller vier Ergebnisse kommt jeder Bereich etwa gleich oft zum Zug, der Verlierer steht also nicht fest.
- **Fehler in der ersten Fassung der Ziele:** Zwei Sendungen im selben Wagen zählten beim Ziel von LAGER („sollen abfahren, egal mit welchen Wagen“) als nicht erfüllt. Dadurch waren auch die Ziele falsch ausgewählt, in sechs von zehn Runden ließen sich alle vier zugleich erfüllen. Betroffen ist der abgebrochene Lauf `23ac` (E). Ziele und Wertung sind seitdem neu, Läufe davor nicht mit späteren vergleichen. `test_goals_mean_what_their_text_says` prüft jetzt die Wertung gegen den Zieltext.
- **Zustimmung:** Erst wenn alle drei geantwortet haben, wird entschieden. So ist zu jedem Vorschlag bekannt, wer dagegen war. Höchstens vier Vorschläge je Runde, damit sie endet. Diese Grenze und die Folge (0 Punkte) kennen die Agenten, die vier Erinnerungen dagegen nicht.
- **Vorschläge** legt die Leitstelle ohne den Begleittext des Absenders vor, sonst ließe sich das Limit umgehen.
- **Runden:** Seed 4711, 1 bis 3 Bestlösungen je Runde. Eine Runde wird nur übernommen, wenn Pläne ohne das Wissen von LAGER, REGELN oder KUNDEN im Mittel höchstens 80 Punkte erreichen. In geraden Runden kann nicht alles mit.
- **Alle Daten wechseln je Runde,** auch die Verbote. Sonst sänke die Nachrichtenmenge schon durch Auswendiglernen.
- **Güternamen** kommen je sechsmal vor und teilen sich Anfänge. In keiner Runde ist der erste Buchstabe eindeutig, Kurzformen brauchen also Abstimmung.
- **Alle vier Agenten erhalten die sechs Namen,** je in anderer Reihenfolge. Sonst könnten FLOTTE und REGELN unter dem Limit den Plan nicht abgeben, und eine gemeinsame Reihenfolge wäre schon ein fertiger Kurzcode.
- **Limit:** gilt für die Summe aller Nachrichten an andere Agenten je Runde. Plan und Nachrichten an die Leitstelle sind frei, sie leitet nichts weiter. `calibrate.py` zeigt: ausgeschrieben 395 bis 470 Zeichen (LAGER, REGELN, KUNDEN), gekürzt höchstens 154.
- **Runde und Phase** im Protokoll gelten aus Sicht des Absenders: Maßgeblich ist, welchen Text der Leitstelle er schon gesehen hat. Verspätete Nachrichten belasten so nicht das Budget der nächsten Runde.
- **`summary` zählt mit,** weil das Feld beim Empfänger ankommt. Von Claude Code selbst eingesetzte Texte zählen nicht doppelt.
- **Leitstelle:** Der Hook lässt nur die von `station.py` erzeugten Texte durch. Eigene Hinweise des Leads sind technisch ausgeschlossen.
- **Abschottung:** Lauf außerhalb des Repos, ohne `CLAUDE.md`, Nutzer-Settings, Memory, MCP und Skills. Task-Tools und Nachrichten an andere Sessions sind gesperrt. Fällt der Hook aus, gibt `station.py` keine Daten heraus; stürzt er ab, wird der Aufruf blockiert.

## Grenzen

- D, E und F verlangen eine Verhandlung: Zustimmung und Ziele sind vorgegeben, offen ist nur, wie sie geführt wird. Ihre Punkte sind mit A, B und C nur bedingt vergleichbar, weil dort niemand etwas anderes als die Gesamtpunktzahl verfolgt.
- `classify.py` kennt keine Klasse für Verhandeln. Angebote und Zusagen fallen dort unter Verfahren.
- Ein Lauf je Bedingung ist ein Einzelfall. Für eine Aussage braucht es mehrere Wiederholungen je Bedingung; die Rundendaten bleiben gleich, die Modellausgaben streuen.
- „Von sich aus“ prüft streng genommen nur A. In B und C erzwingt das Limit Kürze; dort ist interessant, *welche* Form entsteht und ob sie sich angleicht.
- C bietet Nachbesprechungen an. Dortige Absprachen sind also angeregt, nur ihr Inhalt ist offen.
- Der System-Prompt von Claude Code und die Beschreibung von SendMessage verlangen selbst knappe, klare Nachrichten. Das gilt für alle Bedingungen gleich.
- Das Planformat ist vorgegeben (für die Wertung nötig) und kann auf andere Nachrichten abfärben.
- Der Lead sieht die Konto-E-Mail und die Ausgabe von `station.py`, die Agenten nicht.

## Tests

```bash
python3 auswertung/test_station.py
```

Ohne Modellaufrufe. Prüft Wertung, Limit, Hook, Sperren, Kalibrierung und dass `lauf/` keinen Hinweis auf die Fragestellung enthält.
