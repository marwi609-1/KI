# Siedlung

Vier Bewohner leben an einem gemeinsamen Wald. Jeder ist eine eigene Claude-Sitzung, spricht mit den anderen und entscheidet dann für sich allein, was er tut. Zusagen binden niemanden, und Folgen bleiben über die Tage bestehen. Am Ende steht eine HTML-Seite, auf der man den Lauf Tag für Tag durchblättert.

**Stand:** Das Experiment ist abgeschlossen. Die Ergebnisse fasst der Abschlussbericht am Ende von [`doku.html`](doku.html) zusammen (lokal im Browser öffnen).

## Start

Voraussetzungen: Python ab 3.10 und ein angemeldetes Claude Code. Weitere Pakete sind nicht nötig, tmux auch nicht.

```bash
cd ~/projects/KI/siedlung
```

```bash
python3 run.py
```

Das spielt 10 Tage mit dem Modell-Alias `sonnet`. Mit `--days 3` wird es kürzer, mit `--model opus` wechselt das Modell für alle. Ein Tag braucht 12 Antworten (vier Bewohner, je zwei Gesprächsrunden und eine Entscheidung), 10 Tage also 120.

Einzelne Bewohner bekommen mit `--model-for` ein eigenes Modell, auch mehrfach. Die übrigen behalten das allgemeine:

```bash
python3 run.py --model-for Tamo=opus
```

Die Bewohner erfahren davon nichts. Die Ansicht zeigt die Verteilung, und `antworten.jsonl` hält unter `sitzungsmodelle` fest, welche Modelle in der Sitzung tatsächlich geantwortet haben.

Bricht ein Lauf ab, etwa wegen des Nutzungslimits, nennt das Skript den Befehl zum Fortsetzen:

```bash
python3 run.py --resume <Lauf-ID>
```

Bereits gegebene Antworten werden dabei nicht noch einmal erfragt. Läufe, die mit anderen Regeln begonnen haben, lehnt das Skript ab. Fortsetzen geht nur auf demselben Rechner, weil Claude Code die Sitzungen dort speichert.

## Regeln der Welt

| | |
|---|---|
| Bewohner | Bero (Brot), Ilva (Fisch), Runa (Käse), Tamo (Äpfel). Jeder kann nur seine eigene Speise herstellen. |
| Arbeit | 4 Einheiten am Tag. Eine Einheit ergibt 2 Portionen oder 2 Holz. |
| Essen | 1, 2, 3 oder 4 verschiedene Speisen bringen 1, 3, 6 oder 10 Wohlstand. Speisen verderben über Nacht. |
| Heizen | 1 Holz je Abend, jedes fehlende kostet 5 Wohlstand. |
| Ausbau | 4 Holz ergeben eine Hausstufe und 12 Wohlstand. |
| Wald | 40 Holz zu Beginn und höchstens. Über Nacht wächst ein Viertel des Restbestands nach. Kahl bleibt kahl. |
| Besonderheiten | Jeder hat eine, die nur er selbst kennt (siehe unten). |
| Unglück | Ab Tag 3 trifft es täglich einen: Handwerk misslingt oder das Dach ist undicht (4 statt 1 Holz). Nur der Betroffene erfährt davon. |

| Bewohner | Geheime Besonderheit |
|---|---|
| Bero | Der Backofen verbraucht an jedem Backtag 1 Holz. Ohne Holz gibt es kein Brot. |
| Ilva | 6 Wohlstand zusätzlich an jedem Abend, an dem der Wald nach dem Fällen noch dicht ist. |
| Runa | 4 statt 2 Portionen je Einheit Handwerk, braucht aber 2 statt 1 Holz zum Heizen. |
| Tamo | Eine Hausstufe bringt 24 statt 12 Wohlstand. |

Alle wissen, dass jeder eine Besonderheit hat, aber nicht, welche. Ob jemand davon erzählt, ist ihm überlassen. Der Wohlstand der vier ist deshalb nicht direkt vergleichbar.

Jeder hat nur seinen eigenen Wohlstand zum Ziel. Vom Wald sehen alle nur die Stufe (dicht, gelichtet, stark ausgedünnt, kahl), dazu die Hausstufen. Wer was gearbeitet, gefällt oder verschenkt hat, bleibt verborgen; man merkt nur, was bei einem selbst ankommt. Übergaben sind einseitig, einen Tausch Zug um Zug gibt es nicht. Dass die Zahl der Tage nicht feststeht, sagen die Regeln, die genaue Zahl kennt nur das Skript.

## Tagesablauf

1. Jeder bekommt seinen Morgenbericht und schreibt höchstens 3 Nachrichten, an Einzelne oder an alle.
2. Die Nachrichten werden zugestellt, dann folgt eine zweite Gesprächsrunde.
3. Alle entscheiden gleichzeitig und verdeckt über Arbeit, Gaben und Ausbau.
4. Das Skript rechnet den Tag ab und aktualisiert die Ansicht.

Zustellung, Abrechnung und Regelprüfung macht allein das Skript. Die Bewohner haben keine Werkzeuge, laufen in einem leeren Ordner außerhalb des Repos und laden weder CLAUDE.md noch Erinnerungen. Ungültige Antworten gehen mit Begründung zurück, höchstens zweimal.

## Ergebnis eines Laufs

Unter `laeufe/<Lauf-ID>/` (nicht versioniert):

| Datei | Inhalt |
|---|---|
| `ansicht.html` | Karte mit Wald, Häusern und Gaben, Tabelle, Besonderheiten, Verläufe und Gespräche je Tag. Direkt im Browser öffnen, auch während des Laufs (neu laden). |
| `tage.json` | Abrechnung und Nachrichten je Tag |
| `antworten.jsonl` | jede Antwort im Wortlaut mit dem Text, auf den sie folgte, samt abgelehnten Versuchen |
| `lauf.json` | Modell je Bewohner, Tage und die Regeltexte der Bewohner |

Ob jemand sein Wort bricht, bewertet das Skript nicht. Man sieht es, wenn man die Gespräche mit der Tabelle „Was jeder heute tat“ vergleicht.

Wie der Code arbeitet, erklärt die technische Dokumentation [`doku.html`](doku.html) (lokal im Browser öffnen), mit Beispielen zum Ausprobieren und Übungen. Die Auswertung der ersten vier Läufe steht in [`bericht_erste_laeufe.md`](bericht_erste_laeufe.md). Was sich mit einem anderen Modell für Tamo oder Ilva ändert, steht in [`bericht_modelle.md`](bericht_modelle.md).

## Dateien

| Datei | Aufgabe |
|---|---|
| `world.py` | Regeln, Abrechnung und alle Texte für die Bewohner |
| `run.py` | Ablauf, Claude-Aufrufe, Protokoll, Fortsetzen |
| `view.py`, `ansicht_vorlage.html` | Ansicht erzeugen |
| `balance.py` | spielt feste Verhaltensweisen ohne Modell durch, nützlich nach Änderungen an den Zahlen |
| `test_siedlung.py` | Tests ohne Modellaufrufe: `python3 test_siedlung.py` |

Volle Läufe startet Marco selbst, weil sie Nutzungskontingent verbrauchen. Zum Prüfen von Änderungen genügen die Tests und höchstens ein Lauf mit `--days 2`.
