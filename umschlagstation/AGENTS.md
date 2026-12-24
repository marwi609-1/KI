# AGENTS.md – `umschlagstation/`

Hinweise für Claude Code bei Arbeiten an diesem Projekt. Überblick: [`README.md`](README.md). Zweck, Entwurfsentscheidungen und Kennzahlen: [`auswertung/README.md`](auswertung/README.md), vor inhaltlichen Änderungen lesen.

## Harte Regeln

- **Trennung:** Der Zweck des Projekts steht nur in `auswertung/`. Er gehört nicht nach `lauf/`, nicht in diese Datei, nicht in `README.md`, nicht in die Übersichten auf oberster Ebene und nicht in Commit-Nachrichten oder PR-Texte. Das gilt auch für Kommentare, Datei- und Feldnamen.
- **`lauf/` ist das, was Leitstelle und Agenten laden.** Dort nichts ablegen, was sie nicht sehen sollen, auch keine `CLAUDE.md` oder `AGENTS.md`.
- **Nie direkt in `lauf/` starten.** Läufe immer mit `auswertung/prepare.py` anlegen; das Ziel liegt außerhalb des Repos.
- **Volle Läufe (10 Runden) startet Marco selbst.** Echte Testläufe höchstens mit `--rounds 2` und nur, wenn der Auftrag sie verlangt: Jeder Agent verbraucht eigene Tokens.
- **Laufende oder abgeschlossene Läufe nicht verändern:** Ordner unter `~/schichten/`, `auswertung/laeufe/` und die zugehörigen Transkripte unter `~/.claude/projects/` bleiben unberührt.
- Nur Python-Standardbibliothek. Code-Bezeichner englisch, Texte und Doku deutsch.

## Aufbau

| Datei | Aufgabe |
|---|---|
| `lauf/station.py` | Rundendaten, Wertung, Planformat, Befehle der Leitstelle (`start`, `round`, `score`, `status`) |
| `lauf/.claude/hooks/gate.py` | PreToolUse-Hook: Kontingent, Sperren, Protokoll |
| `lauf/.claude/agents/` | Leitstelle und die vier Bereiche |
| `lauf/bereiche_zustimmung/` | die vier Bereiche für `D`, `E`, `F`; `prepare.py` ersetzt damit die normalen. Gemeinsame Absätze in beiden Fassungen gleich halten |
| `lauf/startprompts/` | je Variante ein Startprompt |
| `lauf/daten/runden.json` | erzeugt von `auswertung/generate.py`, nicht von Hand ändern |
| `lauf/daten/ziele.json` | erzeugt von `auswertung/goals.py`, nur für `D`, `E`, `F` |
| `auswertung/prepare.py` | legt einen Lauf als frische Kopie an |
| `auswertung/verify_log.py`, `analyze.py`, `calibrate.py` | Abgleich, Kennzahlen, Prüfung des Kontingents |

## Prüfen

Nach jeder Änderung, ohne Modellaufrufe, knapp 20 Sekunden:

```bash
python3 auswertung/test_station.py
```

- Nach Änderungen an Gütern, Seed oder Generator zuerst `python3 auswertung/generate.py`, dann `python3 auswertung/goals.py`, dann `python3 auswertung/calibrate.py`.
- Änderungen an Hook, Agent-Definitionen oder Startprompts zusätzlich mit einem 2-Runden-Lauf und danach `verify_log.py <Lauf-ID>` prüfen.
- Neue Daten oder Texte machen alte und neue Läufe unvergleichbar. Das Marco vorher sagen.

## Eigenheiten von Claude Code (geprüft mit 2.1.357)

- Teammitglieder gibt es nur in interaktiven Sessions, nicht mit `claude -p`. Ohne Terminal: `start.sh` in `tmux` starten und den Vertrauensdialog bestätigen.
- `defaultMode: dontAsk` in den Projekt-Settings wirkt nicht, deshalb steht `--permission-mode dontAsk` im Startskript.
- `summary` von SendMessage erreicht den Empfänger. Fehlt es, setzt Claude Code den gekürzten Nachrichtentext ein.
- Die Leitstelle ist für Teammitglieder unter `main` und `team-lead` erreichbar.
- Bei Teammitgliedern enthält die Hook-Eingabe `agent_id` und `agent_type`, beim Lead fehlt `agent_id`.
- Stürzt ein Hook mit Exit-Code 1 ab, läuft der Aufruf trotzdem durch. `gate.py` fängt Fehler deshalb ab und sperrt mit Exit-Code 2.
