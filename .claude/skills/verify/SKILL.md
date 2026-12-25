---
name: verify
description: "Prüft eine Änderung an einem Projekt dieses Repos, indem das echte Programm gestartet und gezielt gestört wird. Vor dem Abschluss jeder Änderung am Verhalten verwenden, nicht bei reinen Änderungen an Doku oder Tests."
user-invocable: true
---

Geprüft wird nur das Projekt, um das es geht: das geänderte oder das beim Aufruf genannte. Zuerst dessen `README.md` und, falls vorhanden, `CLAUDE.md`/`AGENTS.md`/`PROGRESS.md` lesen. Diese Regeln gehen vor.

## Ablauf

1. **Starten.** Bauen und starten wie in der Tabelle, vorhandene Tests zuerst.
2. **Normalfall.** Die geänderte Funktion einmal so benutzen, wie Marco es täte.
3. **Stören.** Die passenden Störfälle unten durchgehen, dazu mindestens einen, der genau auf die Änderung zielt. Dafür den Code lesen: Welcher Zustand wird gesetzt und nicht überall zurückgesetzt?
4. **Gegenprobe.** Jeden Fund ein zweites Mal auslösen und ausschließen, dass das Prüfskript schuld ist. Bei Funden klären, ob die Änderung sie verursacht oder ob es sie vorher schon gab.
5. **Berichten.** Siehe unten.

## Projekte

| Projekt | Starten und prüfen |
|---|---|
| `mtb-trail`, `balloon-arcade`, `snake`, `giraffe` | HTML-Seite mit Playwright in Chromium öffnen (`snake/public/index.html`, sonst `index.html`). Kein Deployment, keine AWS-Aufrufe. |
| `disco-live` | `python -m pytest tests`, dann `python server.py --silent` und die Seite öffnen |
| `disco-gemini` | `python server.py --no-mic` und `web/` ausliefern, siehe README |
| `trucks` | Befehle aus `trucks/CLAUDE.md`: `fmt`, `clippy`, `test`, bei Sichtbarem der Smoke-Test |
| `umschlagstation` | nur `python3 auswertung/test_station.py` |
| `siedlung` | nur `python3 test_siedlung.py` |
| `zeta_animation` | ein Einzelbild mit `--mode still`, kein ganzes Video |
| `kampfstation` | Build und `ksr pathcheck`, keine vollen Renderläufe |
| `rag-lernlabor` | Docker Compose mit `EMBEDDING_BACKEND=hash`, ohne API-Schlüssel |

## Störfälle

**Browser**
- Tasten gleichzeitig, sehr schnell hintereinander und lange gehalten
- Taste halten, Tab wechseln oder Fokus verlieren, außerhalb loslassen, zurückkehren
- Touch im iPad-Format: zwei Finger, `pointercancel`
- Fenstergröße und Ausrichtung mitten im Spiel ändern, auch sehr klein
- Pause, Niederlage und Neustart mehrfach, auch sofort nacheinander
- `localStorage` leer, mit unsinnigen Werten und gesperrt
- einige Minuten Laufzeit: Bildrate, wachsende Listen

Durchgehend Konsolenfehler und `pageerror` mitschreiben. Zustände mit Screenshots belegen und die Bilder ansehen.

**Server und Skripte**
- leere, riesige, falsch formatierte Eingaben, Umlaute und Emojis
- zweimal starten (Port belegt), Verbindung mitten im Betrieb trennen und neu aufbauen
- fehlende Datei, fehlende Umgebungsvariable, Abbruch mit Strg+C

## Grenzen

- Echte Eingaben verwenden (Tastatur, Maus, Touch). Testzugänge wie `window.__game` nur zum Ablesen; wird damit ein Zustand gesetzt, im Bericht sagen.
- Keine Modellaufrufe und keine Agentenläufe, die Tokens kosten. Die Prüfung selbst kommt ohne Subagenten aus.
- Prüfskripte und Screenshots ins Scratchpad, nicht ins Repo. Dienste nur an `127.0.0.1`, und nur selbst gestartete Prozesse beenden.
- Fehler aus der eigenen Änderung beheben und neu prüfen. Ältere Fehler nur melden.
- Klang, Mikrofon, Fahrgefühl und Optik beurteilt Marco. Dazu keine Behauptungen.

## Bericht

- **Ausgeführt:** was gestartet und welche Störfälle probiert wurden
- **Gezeigt:** was dabei zu sehen war, mit Zahlen oder Fehlermeldung im Wortlaut
- **Funde:** wie auslösen, was passiert, was richtig wäre, Datei und Zeile
- **Nicht geprüft:** was offen blieb und warum

Ließ sich etwas nicht bauen oder starten, die Fehlermeldung nennen. Nie „sollte funktionieren“ schreiben.
