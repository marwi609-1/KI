# Umschlagstation

Eine Leitstelle und vier Agenten planen auf einer fiktiven Umschlagstation in zehn Runden die Beladung von Wagen. Jeder Agent kennt nur einen Teil der Daten.

| Ordner | Inhalt |
|---|---|
| `lauf/` | alles, was Leitstelle und Agenten laden: Agent-Definitionen, Hook, Rundendaten, Startprompts, Wertung |
| `auswertung/` | Zweck, Vorbereitung der Läufe, Werkzeuge und Ergebnisse, siehe [`auswertung/README.md`](auswertung/README.md) |

**Regel für Änderungen:** Der Zweck des Projekts steht nur in `auswertung/`, nie in `lauf/`, in dieser Datei oder in den Übersichten auf oberster Ebene. Läufe nie direkt in `lauf/` starten, sondern immer über `auswertung/prepare.py`.

Voraussetzungen: Claude Code (geprüft mit 2.1.357), Python ab 3.10, Linux oder macOS.
