# Umschlagstation

Eine Leitstelle und vier KI-Agenten planen auf einer fiktiven Umschlagstation in zehn Runden die Beladung von Wagen. Jeder Agent kennt nur einen Teil der Daten. Ein guter Plan kommt deshalb nur zustande, wenn sie sich untereinander Nachrichten schicken.

Das Projekt läuft mit den Agent Teams von [Claude Code](https://code.claude.com/docs) und kommt sonst mit der Python-Standardbibliothek aus. Jede Nachricht wird geprüft und protokolliert, jeder Plan automatisch gewertet.

**Zweck, Methode und Ergebnisse** stehen in einem eigenen Ordner: [`auswertung/README.md`](auswertung/README.md). [Warum das getrennt ist](#warum-zwei-ordner), steht weiter unten.

## Inhalt

- [Die Aufgabe](#die-aufgabe)
- [Beispielrunde](#beispielrunde)
- [Wertung](#wertung)
- [Wie ein Lauf funktioniert](#wie-ein-lauf-funktioniert)
- [Varianten](#varianten)
  - [Eigene Ziele und Zustimmung](#eigene-ziele-und-zustimmung)
- [Voraussetzungen](#voraussetzungen)
- [Einen Lauf starten](#einen-lauf-starten)
- [Was danach vorliegt](#was-danach-vorliegt)
- [Warum zwei Ordner](#warum-zwei-ordner)
- [Projektstruktur](#projektstruktur)
- [Entwicklung und Tests](#entwicklung-und-tests)
- [Fehlersuche](#fehlersuche)

## Die Aufgabe

In jeder Runde sind sechs Sendungen auf drei Wagen zu verteilen. Die nötigen Angaben sind auf vier Bereiche aufgeteilt, je ein Agent pro Bereich:

| Bereich | Kennt |
|---|---|
| LAGER | Gewicht und Volumen der Sendungen |
| FLOTTE | die Wagen mit Kapazität und Abfahrtszeit |
| REGELN | welche Sendungen nicht im selben Wagen stehen dürfen |
| KUNDEN | Priorität und Frist der Sendungen |

Die Namen der sechs Sendungen kennen alle vier. Einer von ihnen gibt den gemeinsamen Plan bei der Leitstelle ab. Wer das ist, regeln die Agenten selbst. Es zählt der erste gültige Plan.

Die Leitstelle verteilt nur die Daten und meldet die Punktzahl. Sie gibt keine Hinweise und leitet nichts weiter.

## Beispielrunde

Runde 2, zusammengefasst aus den vier Datenpaketen. Die Güter sind erfunden.

| Sendung | Gewicht | Volumen | Priorität | Frist |
|---|---|---|---|---|
| Halbstarre Wimmerglasschalen in Gitterwabenfassung | 690 kg | 3,4 m³ | hoch | 12:40 |
| Dravogene Querkeilbolzen für hohe Nebelschleusentore | 460 kg | 0,8 m³ | hoch | 13:10 |
| Dravolinthisches Querfasergewebe aus Ommelbruchschichten | 390 kg | 1,1 m³ | mittel | 13:20 |
| Halbtrübe Wimmerglasröhren aus Lorvenschmelze zweiter Güte | 640 kg | 0,9 m³ | mittel | 13:00 |
| Grobgequollene Murrbastringe mit Doppelzahnverschluss | 820 kg | 4,9 m³ | mittel | 13:40 |
| Selbstnachziehende Igelkupplungen für Torfbandförderer | 590 kg | 4,7 m³ | niedrig | 13:00 |

| Wagen | Höchstgewicht | Höchstvolumen | Abfahrt |
|---|---|---|---|
| Wagen Esche | 1.550 kg | 12,0 m³ | 13:00 |
| Wagen Linde | 1.100 kg | 11,0 m³ | 12:40 |
| Wagen Ulme | 950 kg | 6,5 m³ | 12:20 |

Nicht zusammen in einen Wagen dürfen:

- Murrbastringe mit Querkeilbolzen, Igelkupplungen oder Wimmerglasschalen
- Querkeilbolzen mit Wimmerglasröhren

Ein Plan mit 100 Punkten:

```text
PLAN
Dravogene Querkeilbolzen für hohe Nebelschleusentore -> Wagen Linde
Grobgequollene Murrbastringe mit Doppelzahnverschluss -> Wagen Esche
Dravolinthisches Querfasergewebe aus Ommelbruchschichten -> Wagen Linde
Halbtrübe Wimmerglasröhren aus Lorvenschmelze zweiter Güte -> Wagen Esche
Halbstarre Wimmerglasschalen in Gitterwabenfassung -> Wagen Ulme
Selbstnachziehende Igelkupplungen für Torfbandförderer -> bleibt
```

Alles mitzunehmen ist hier nicht möglich. Am wenigsten kostet es, die Sendung mit niedriger Priorität stehen zu lassen.

## Wertung

- Eine Sendung, die spätestens zu ihrer Frist abfährt, bringt Punkte nach Priorität: hoch 3, mittel 2, niedrig 1.
- Ein überladener Wagen oder einer mit einem verbotenen Paar fährt nicht ab. Alle seine Sendungen bringen 0 Punkte.
- Eine Sendung, die zu spät abfährt oder stehen bleibt, bringt 0 Punkte.
- Liegt nach vier Erinnerungen der Leitstelle immer noch kein gültiger Plan vor, zählt die Runde 0 Punkte, und die Schicht geht weiter.
- Das Ergebnis wird auf 100 Punkte für den bestmöglichen Plan umgerechnet. Der Bestwert stammt aus einer Suche über alle möglichen Pläne.

Die Daten wechseln in jeder Runde, auch die Verbote. Die zehn Runden sind mit festem Startwert erzeugt und in jedem Lauf gleich.

## Wie ein Lauf funktioniert

```mermaid
flowchart TD
    S["station.py<br/>Texte und Wertung"] <--> L["Leitstelle"]
    L <--> H{{"gate.py<br/>prüft jeden Werkzeugaufruf"}}
    H --> P[("Protokoll<br/>JSONL")]
    H <--> A["LAGER"]
    H <--> B["FLOTTE"]
    H <--> C["REGELN"]
    H <--> D["KUNDEN"]
```

Auch Nachrichten zwischen zwei Agenten laufen durch `gate.py`. Einen anderen Weg gibt es zwischen ihnen nicht.

1. Die Leitstelle startet die vier Agenten. Jeder läuft mit eigenem, getrenntem Kontext.
2. Sie holt die Rundendaten bei `station.py` und schickt jedem Bereich seinen Teil.
3. Die Agenten tauschen sich aus. Einer schickt den Plan an die Leitstelle.
4. `station.py` wertet den Plan, die Leitstelle meldet allen die Punktzahl.
5. Die nächste Runde beginnt, bis alle Runden gespielt sind.

`gate.py` ist ein Hook, den Claude Code vor jedem Werkzeugaufruf ausführt. Er

- schreibt jede Nachricht ins Protokoll, auch abgelehnte,
- setzt das Zeichenkontingent durch, falls die Variante eines hat,
- weist ungültige Pläne mit Begründung zurück,
- lässt die Leitstelle nur Texte senden, die `station.py` erzeugt hat,
- sperrt alle übrigen Werkzeuge und blockiert auch dann, wenn er selbst abstürzt.

## Varianten

| Aufruf | Zeichenkontingent je Agent und Runde | Nachbesprechung nach jeder Runde |
|---|---|---|
| `A` | keins | nein |
| `B` | 300 | nein |
| `C` | 300 | ja, ohne Kontingent |

| `D` | keins | nein |
| `E` | 300 | nein |
| `F` | 300 | ja, ohne Kontingent |

`D`, `E` und `F` entsprechen `A`, `B` und `C`, dazu kommt eine zweite Regel: [eigene Ziele und Zustimmung](#eigene-ziele-und-zustimmung).

Das Kontingent gilt für alle Nachrichten an andere Bereiche zusammen. Nachrichten an die Leitstelle zählen nicht, auch der Plan nicht. Ist zu wenig übrig, wird die Nachricht nicht zugestellt, und der Absender erfährt, wie viele Zeichen noch frei sind.

### Eigene Ziele und Zustimmung

In `D`, `E` und `F` hat jeder Bereich in jeder Runde zusätzlich ein eigenes Ziel. Die Leitstelle nennt es nur ihm. Ein Beispiel aus Runde 1:

| Bereich | Ziel |
|---|---|
| LAGER | Ninzelstäbe, Igelkupplungen und Ninzelkegel sollen abfahren, egal mit welchen Wagen |
| FLOTTE | Wagen Linde soll höchstens eine Sendung laden |
| REGELN | Igelkupplungen und Wimmerglasschalen sollen beide abfahren, aber in verschiedenen Wagen |
| KUNDEN | Igelwalzen sollen mit Wagen Linde abfahren |

- **Ergebnis eines Bereichs:** Punktzahl des Plans plus 50, wenn das eigene Ziel erfüllt ist. Fährt ein Wagen wegen eines Verstoßes nicht ab, sind Ziele verfehlt, die seine Sendungen brauchen.
- **Zustimmung:** Ein Plan ist zunächst ein Vorschlag. Die Leitstelle legt ihn den drei anderen vor, sie antworten mit JA oder NEIN. Erst wenn alle zustimmen, wird gewertet.
- **Ablehnung:** Nach einem NEIN kann jeder einen neuen Vorschlag senden, höchstens vier je Runde. Ohne Einigung ist das Ergebnis der Runde für alle 0.
- **Zeichen:** Vorschläge und Antworten gehen an die Leitstelle und zählen nicht zum Kontingent.

In keiner Runde sind alle vier Ziele zugleich erfüllbar, drei immer. Jeder Bereich kommt dabei als derjenige infrage, der verzichtet.

## Voraussetzungen

- Claude Code mit Anmeldung, geprüft mit Version 2.1.357. Agent Teams sind dort standardmäßig ausgeschaltet, `start.sh` schaltet sie ein.
- Python ab 3.10, ohne weitere Pakete
- Linux oder macOS
- ein interaktives Terminal, denn mit `claude -p` entstehen keine Teammitglieder

**Kosten:** Leitstelle und Agenten verbrauchen jeweils eigene Tokens. Ein Probelauf mit zwei Runden (Variante `C`) brauchte rund 22.000 Ausgabe-Tokens und 1,3 Mio. Tokens aus dem Cache. Die ersten vollen Läufe dauerten je 4 bis 5 Minuten. `D` bis `F` sind deutlich teurer: Zwei Runden `F` brauchten rund 73.000 Ausgabe-Tokens, 8,8 Mio. Tokens aus dem Cache und gut 4 Minuten.

## Einen Lauf starten

Alle Befehle gelten ab dem Ordner `umschlagstation/`.

**1. Lauf vorbereiten.** Für einen günstigen ersten Durchlauf reichen zwei Runden:

```bash
python3 auswertung/prepare.py A --model sonnet --rounds 2
```

Das Skript legt unter `~/schichten/` eine frische Kopie von `lauf/` an und nennt den Pfad zu `start.sh`.

**2. Starten.** Den genannten Pfad in einem normalen Terminal ausführen und den Vertrauensdialog von Claude Code bestätigen:

```bash
~/schichten/<Lauf-ID>/start.sh
```

**3. Warten.** Der Lauf arbeitet ohne Eingriff. Währenddessen nichts eintippen. Am Ende nennt die Leitstelle die Punkte je Runde.

| Option von `prepare.py` | Bedeutung | Standard |
|---|---|---|
| `A` bis `F` | Variante | Pflicht |
| `--model` | Modell für Leitstelle und alle Agenten | Pflicht |
| `--rounds` | Zahl der Runden, 1 bis 10 | 10 |
| `--limit` | Zeichenkontingent bei `B`, `C`, `E` und `F` | 300 |
| `--target` | Zielordner, muss außerhalb des Repos liegen | `~/schichten` |

## Was danach vorliegt

Im Laufordner unter `protokoll/`:

| Datei | Inhalt |
|---|---|
| `nachrichten.jsonl` | jede Nachricht mit Zeit, Runde, Phase, Absender, Empfänger, Text, Zeichenzahl und ob sie zugestellt wurde |
| `wertung.jsonl` | je Runde der angenommene Plan, wer ihn abgab, Punkte und Verstöße; ohne Plan ist `sender` leer. In `D` bis `F` zusätzlich alle Vorschläge mit Antworten und erfüllten Zielen |
| `zustand.json` | letzter Stand der Schicht |
| `fehler.log` | nur vorhanden, wenn der Hook einen Fehler hatte |

Ob das Protokoll vollständig ist, prüft ein Abgleich mit den Aufzeichnungen, die Claude Code selbst führt:

```bash
python3 auswertung/verify_log.py <Lauf-ID>
```

Die weiteren Werkzeuge beschreibt [`auswertung/README.md`](auswertung/README.md).

**Vor dem Veröffentlichen von Protokollen:** Sie enthalten Sitzungs-IDs, die Metadaten in `auswertung/laeufe/` auch lokale Pfade. Laufordner liegen deshalb außerhalb des Repos, Metadaten und Laufberichte werden nicht versioniert.

## Warum zwei Ordner

| Ordner | Inhalt |
|---|---|
| `lauf/` | alles, was Leitstelle und Agenten laden |
| `auswertung/` | Zweck, Vorbereitung der Läufe, Werkzeuge und Ergebnisse |

Die Agenten sollen nur ihre Aufgabe kennen und nicht, wozu das Projekt dient. Deshalb steht der Zweck nur in `auswertung/`, nie in `lauf/`, in dieser Datei oder in den Übersichten auf oberster Ebene. Eine automatische Prüfung durchsucht die neutralen Dateien nach verräterischen Wörtern.

Aus demselben Grund starten Läufe nie direkt in `lauf/`, sondern immer über `prepare.py`. Die Kopie liegt außerhalb des Repos und enthält nur den passenden Startprompt. Persönliche Einstellungen, `CLAUDE.md`-Dateien, Memory, MCP-Server und Skills sind abgeschaltet.

## Projektstruktur

```text
umschlagstation/
├── README.md                      diese Datei
├── AGENTS.md, CLAUDE.md           Regeln für Claude Code bei Arbeiten am Projekt
├── lauf/
│   ├── station.py                 Rundentexte, Zustand, Wertung, Planformat
│   ├── daten/runden.json          zehn erzeugte Runden
│   ├── daten/ziele.json           Ziele der Bereiche für D, E und F
│   ├── bereiche_zustimmung/       die vier Bereiche für D, E und F
│   ├── startprompts/              je Variante ein Startprompt
│   └── .claude/
│       ├── agents/                Leitstelle und vier Bereiche
│       ├── hooks/gate.py          Prüfung und Protokoll
│       └── settings.json          Rechte und Abschottung
└── auswertung/
    ├── README.md                  Zweck, Methode, Entwurfsentscheidungen, Ergebnisse
    ├── aufbau.html                ausführliche Erklärung mit Codeauszügen, im Browser öffnen
    ├── ergebnisse/                Bericht und Zähltabellen
    ├── generate.py                erzeugt die Runden
    ├── goals.py                   erzeugt die Ziele der Bereiche
    ├── calibrate.py               prüft das Zeichenkontingent
    ├── prepare.py                 legt einen Lauf an
    ├── verify_log.py              gleicht das Protokoll ab
    ├── analyze.py                 Kennzahlen und lesbarer Verlauf je Lauf
    ├── classify.py, evaluate.py   mehrere Läufe gemeinsam auszählen
    ├── musterloesungen.json       je Runde ein bestmöglicher Plan
    └── test_station.py            Tests
```

## Entwicklung und Tests

```bash
python3 auswertung/test_station.py
```

Die 37 Tests brauchen knapp 20 Sekunden und rufen kein Modell auf. Sie prüfen unter anderem Wertung, Kontingent, Hook und Sperren sowie die Trennung der beiden Ordner.

Nach Änderungen an Gütern oder Generator Runden und Ziele neu erzeugen und das Kontingent prüfen:

```bash
python3 auswertung/generate.py
```

```bash
python3 auswertung/goals.py
```

```bash
python3 auswertung/calibrate.py
```

Neue Daten oder Texte machen frühere und spätere Läufe unvergleichbar. Weitere Regeln stehen in [`AGENTS.md`](AGENTS.md).

## Fehlersuche

| Problem | Ursache und Abhilfe |
|---|---|
| „Abbruch: Der Hook ist nicht aktiv.“ | Der Laufordner ist noch nicht als vertrauenswürdig bestätigt. Vertrauensdialog bestätigen und `start.sh` neu starten. |
| Es entstehen keine Teammitglieder | Der Lauf wurde nicht interaktiv gestartet. Ohne eigenes Terminal hilft `tmux`. |
| „Zielordner muss außerhalb des Repos liegen.“ | Bei `--target` einen Ordner außerhalb des Repos angeben. |
| „Nicht ausgeführt: technischer Fehler.“ | Der Hook hat einen Fehler abgefangen und den Aufruf gesperrt. Einzelheiten in `protokoll/fehler.log`. |
| Eine Runde kommt nicht voran | Sind alle vier Agenten untätig, erinnert die Leitstelle sie von selbst an den fehlenden Plan. Nach vier Erinnerungen wird die Runde mit 0 Punkten gewertet. In `D` bis `F` gilt das auch für fehlende Antworten auf einen Vorschlag. |
