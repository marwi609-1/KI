# CLAUDE.md – Repo `KI`

Sammel-Repo mit unabhängigen Projekten, jedes in einem eigenen Ordner auf oberster Ebene. Übersicht mit Startbefehlen: [`README.md`](README.md).

## Projekte

| Ordner | Kurz | Eigene Regeln |
|---|---|---|
| `rag-lernlabor/` | Vektorsuche/RAG-Dashboard, Python/FastAPI + Qdrant, Docker Compose | – |
| `giraffe/` | Three.js-Giraffe, ohne Build | – |
| `kampfstation/` | Render-Engine `ksr` (C++20/Vulkan), Python via uv | `kampfstation/PROGRESS.md` (Arbeitsstand, Wiederaufnahme) |
| `zeta_animation/` | Zeta-Nullstellen-Animation, Python + NumPy | – |
| `trucks/` | Rennspiel, Rust/WASM/Bevy/Rapier | `trucks/CLAUDE.md` (harte Architekturregeln, gepinnte Versionen) |
| `snake/` | Snake, eine HTML-Seite, AWS Amplify | `snake/CLAUDE.md` (AWS-Regeln, gelten nur dort) |
| `mtb-trail/` | MTB-Side-Scroller, eine HTML-Datei | – |
| `mtb3d/` | „Peer's Bike Simulator“, MTB-Downhill in 3D, Rust/WASM/Bevy/Rapier | `mtb3d/CLAUDE.md` (harte Architekturregeln, gepinnte Versionen), `mtb3d/PLAN.md` |
| `disco-live/` | Live-Disco-Demo: Python-Audio (numpy/sounddevice/mido) + Three.js, Steuerung per Summen/Text/Sprache | – |
| `balloon-arcade/` | BALLOON ARCADE, Canvas-2D-Arcade, eine HTML-Datei | – |
| `disco-gemini/` | Disco-Synth + Three.js-Visualizer, Python (sounddevice, WebSocket) | – |
| `umschlagstation/` | Beladungsplanung mit Leitstelle und vier Agenten, Claude Code Agent Teams + Python | `umschlagstation/AGENTS.md` (Trennung `lauf/` und `auswertung/`, Testläufe) |
| `siedlung/` | Vier Claude-Sitzungen als Bewohner mit gemeinsamem Wald, Python + HTML-Ansicht | `siedlung/README.md` (volle Läufe startet Marco) |
| `kampfarena/` | „Peer's Kampfarena“, 3D-Arena-Shooter (Ego-Sicht) für Tablets, JavaScript + Three.js ohne Build | `kampfarena/README.md` (Aufbau, Balance-Messung, Stufen) |
| `blubberriff/` | Unterwasser-Jump'n'Run für Kinder, PWA, eine HTML-Datei | `blubberriff/README.md` (nach Änderungen `version.py` ausführen) |
| `blechhausen/` | 3D-Autospiel: Stadt, Geld sammeln, Autos kaufen, JavaScript + Three.js ohne Build, PWA | `blechhausen/README.md` (nach Änderungen `version.py` ausführen) |
| `reisekosten/` | Reisekostenabrechnung Inland, Python/FastAPI-Engine + n8n + Docling + PostgreSQL, Docker Compose | `reisekosten/README.md` (nur die Engine rechnet, keine Fachlogik in n8n) |

Vor Arbeit in einem Projekt dessen `README.md` und, falls vorhanden, `CLAUDE.md`/`AGENTS.md`/`PROGRESS.md`/`PLAN.md` lesen. Regeln eines Projekts gelten nur in seinem Ordner.

## Grundregeln

- Eine Aufgabe betrifft in der Regel genau ein Projekt. Dateien anderer Projekte nicht anfassen, außer der Auftrag verlangt es.
- Projekte sind eigenständig: keine gemeinsamen Abhängigkeiten, keine Importe oder relativen Pfade über Projektgrenzen hinweg.
- Neues Projekt = neuer Ordner auf oberster Ebene mit eigener `README.md`, eigener `.gitignore` (Build-, Arbeits- und Ausgabedateien) und eigenen Abhängigkeiten. Danach eine Zeile in der Projekttabelle der Haupt-`README.md` und in der Tabelle oben ergänzen.
- Doku und Commit-Nachrichten auf Deutsch, Code-Bezeichner auf Englisch.

## Git und GitHub

- Remote `origin` = github.com/marwi609-1/KI, Standard-Branch **`master`**. Lokal heißt der Branch `main` und verfolgt `origin/master` (`push.default=upstream`, ein einfaches `git push` geht also nach `master`).
- Neue Arbeit auf einem eigenen Branch, eingebracht per Pull Request gegen `master`. Direkt auf `master` nur kleine Doku-Änderungen und nur auf Ansage.
- Committen, Pushen, PRs öffnen und Branches löschen nur, wenn Marco es sagt. Mergen macht Marco selbst.
- Gemergte Branches anschließend lokal und auf GitHub löschen (auf Ansage).

## Das Repo ist öffentlich

- Keine privaten Daten versionieren: keine private E-Mail-Adresse (auch nicht in `pyproject.toml`, `Cargo.toml`, `package.json`), keine IP-Adressen oder Zugangsdaten des Heimnetzes.
- Commit-Adresse im lokalen Klon ist die GitHub-Noreply-Adresse; GitHub lehnt Pushes mit der privaten Adresse ab. Nicht ändern.
- Geheimnisse nur in `.env` (ignoriert); versioniert wird `.env.example` mit leeren Werten.
- Große Dateien nicht einchecken: Frames, Renderläufe, Videos, Build-Ordner, virtuelle Umgebungen. Fertige Abgaben in Videoform bleiben lokal (siehe `kampfstation/.gitignore`).

## Lokale Umgebung

- Klon unter `~/projects/KI` auf dem Homeserver (Linux). Lange Läufe (Builds, Renderings) mit `nice -n 10` und im Hintergrund starten.
- In `kampfstation/` liegen große, nicht versionierte Arbeitsdaten (`work/`, `build/`, `.venv/`). Nur auf ausdrückliche Ansage löschen.
- Dienste mit Web-Oberfläche nur an `127.0.0.1` binden; Zugriff per SSH-Tunnel.
