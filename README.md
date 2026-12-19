# KI

Sammel-Repo für Projekte, die mit Claude entstanden sind. Jedes Projekt liegt in einem eigenen Ordner, ist dort vollständig beschrieben und baut bzw. startet unabhängig von den anderen.

| Ordner | Projekt | Technik | Start |
|---|---|---|---|
| [`rag-lernlabor/`](rag-lernlabor/) | Lern-Dashboard für Vektorsuche, RAG und Agentic RAG (Embeddings, Qdrant, Claude, FIT-Trainingsdaten) | Python/FastAPI, Qdrant, Docker Compose | `cd rag-lernlabor && docker compose up -d --build` |
| [`giraffe/`](giraffe/) | Prozedural modellierte, laufende Giraffe | Three.js, ohne Build | `giraffe/index.html` im Browser öffnen |
| [`kampfstation/`](kampfstation/) | Eigene Render-Engine und Kamerafahrt um eine Kampfstation (Checkpoint 1 und 2) | C++20 + Vulkan Compute, Python (uv) für Ton und Werkzeuge | siehe [`kampfstation/README.md`](kampfstation/README.md) |

## Konventionen

- Neue Projekte bekommen einen eigenen Ordner auf oberster Ebene mit eigener `README.md`, eigener `.gitignore` für Build- und Arbeitsdateien und eigenen Abhängigkeiten.
- Geheimnisse gehören in `.env`-Dateien (ignoriert); versioniert wird nur `.env.example`.
- Große Zwischenergebnisse (Frames, Renderläufe, virtuelle Umgebungen) werden nicht versioniert.
