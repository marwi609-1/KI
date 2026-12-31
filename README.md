# KI

Sammel-Repo für Projekte, die mit Claude entstanden sind. Jedes Projekt liegt in einem eigenen Ordner, ist dort vollständig beschrieben und baut bzw. startet unabhängig von den anderen.

| Ordner | Projekt | Technik | Start |
|---|---|---|---|
| [`rag-lernlabor/`](rag-lernlabor/) | Lern-Dashboard für Vektorsuche, RAG und Agentic RAG (Embeddings, Qdrant, Claude, FIT-Trainingsdaten) | Python/FastAPI, Qdrant, Docker Compose | `cd rag-lernlabor && docker compose up -d --build` |
| [`giraffe/`](giraffe/) | Prozedural modellierte, laufende Giraffe | Three.js, ohne Build | `giraffe/index.html` im Browser öffnen |
| [`kampfstation/`](kampfstation/) | Eigene Render-Engine und Kamerafahrt um eine Kampfstation (Checkpoint 1 und 2) | C++20 + Vulkan Compute, Python (uv) für Ton und Werkzeuge | siehe [`kampfstation/README.md`](kampfstation/README.md) |
| [`zeta_animation/`](zeta_animation/) | Deterministische Animation der Nullstellen der Riemannschen Zeta-Funktion | Python + NumPy, ffmpeg für MP4 | `cd zeta_animation && python zeta_vortex.py` |
| [`trucks/`](trucks/) | Arcade-Offroad-Rennspiel im Browser (in Arbeit: Phase 2, Fahrgefühl noch nicht abgenommen) | Rust, WebAssembly, Bevy (WebGL2), Rapier | `cd trucks && trunk serve`, siehe [`trucks/README.md`](trucks/README.md) |
| [`snake/`](snake/) | Snake-Spiel | eine HTML-Seite, Hosting über AWS Amplify | `snake/public/index.html` im Browser öffnen |
| [`mtb-trail/`](mtb-trail/) | „Wurzelwerk Downhill“: Mountainbike-Side-Scroller im 16-Bit-Stil, Touch-Steuerung fürs iPad | eine HTML-Datei, ohne Build | `mtb-trail/index.html` im Browser öffnen |
| [`mtb3d/`](mtb3d/) | „Peer's Bike Simulator“: Mountainbike-Downhill in 3D aus der Ego-Perspektive (in Arbeit: sieben Trails, Zeitfahren mit Bestzeit) | Rust, WebAssembly, Bevy (WebGL2), Rapier | `cd mtb3d && trunk serve --features dev`, siehe [`mtb3d/README.md`](mtb3d/README.md) |
| [`disco-live/`](disco-live/) | Live-Disco-Demo: Loop per Summen und Sprach-/Textbefehlen steuern, Three.js-Visuals reagieren auf den Klang | Python (FastAPI, numpy, sounddevice, mido), Three.js ohne Build | `cd disco-live && pip install -r requirements.txt && python server.py`, siehe [`disco-live/README.md`](disco-live/README.md) |
| [`balloon-arcade/`](balloon-arcade/) | „BALLOON ARCADE“: Cartoon-Arcade mit Heißluft-Panda, vier Höhenzonen und „AI Director“ mit Live-Code-Panel | eine HTML-Datei (Canvas 2D), ohne Build | `balloon-arcade/index.html` im Browser öffnen |
| [`disco-gemini/`](disco-gemini/) | Echtzeit-Disco-Synth mit 3D-Visualizer, steuerbar per Mikrofon, Text und JSON | Python (numpy, sounddevice, websockets, mido), Three.js | `cd disco-gemini && python server.py`, siehe [`disco-gemini/README.md`](disco-gemini/README.md) |
| [`umschlagstation/`](umschlagstation/) | Beladungsplanung auf einer fiktiven Umschlagstation mit einer Leitstelle und vier Agenten | Claude Code Agent Teams, Python (nur Standardbibliothek) | siehe [`umschlagstation/README.md`](umschlagstation/README.md) |
| [`siedlung/`](siedlung/) | Vier Bewohner einer kleinen Siedlung reden, tauschen und teilen sich einen Wald, mit Kartenansicht Tag für Tag | Claude Code (`claude -p`), Python (nur Standardbibliothek), HTML | `cd siedlung && python3 run.py` |
| [`kampfarena/`](kampfarena/) | „Peer's Kampfarena“: 3D-Arena-Shooter aus der Ego-Sicht für Tablets gegen den Roboter KOBOLT, der nach jeder Niederlage ein Update bekommt, mit 16 Waffen, Aufgaben und Shop | JavaScript-Module, Three.js (liegt bei), ohne Build | `cd kampfarena && npm start`, siehe [`kampfarena/README.md`](kampfarena/README.md) |
| [`blubberriff/`](blubberriff/) | Unterwasser-Jump'n'Run für Kinder: Eine Schildkröte sucht drei Babys im Riff, als PWA offline spielbar | HTML/CSS/JS, Canvas 2D, ohne Build | `cd blubberriff && python3 -m http.server 8000 --bind 127.0.0.1`, siehe [`blubberriff/README.md`](blubberriff/README.md) |
| [`blechhausen/`](blechhausen/) | „Blechhausen“: 3D-Autospiel, frei durch eine Stadt fahren, Geld einsammeln und im Autohaus zwölf Autos kaufen, als PWA offline spielbar | JavaScript, Three.js (liegt bei), ohne Build | `blechhausen/index.html` im Browser öffnen |
| [`reisekosten/`](reisekosten/) | Reisekostenabrechnung nach deutschem Recht, erste Stufe: Formular, Belege lesen, Regel-Engine, PDF-Bericht (Inlandsreisen 2027) | Python/FastAPI, n8n, Docling, PostgreSQL, Docker Compose | `cd reisekosten && docker compose up -d --build` (vorher `.env` anlegen), siehe [`reisekosten/README.md`](reisekosten/README.md) |

## Konventionen

- Neue Projekte bekommen einen eigenen Ordner auf oberster Ebene mit eigener `README.md`, eigener `.gitignore` für Build- und Arbeitsdateien und eigenen Abhängigkeiten.
- Geheimnisse gehören in `.env`-Dateien (ignoriert); versioniert wird nur `.env.example`.
- Große Zwischenergebnisse (Frames, Renderläufe, virtuelle Umgebungen) werden nicht versioniert.
