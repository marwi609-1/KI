# disco-gemini

Echtzeit-Disco-Synth in Python mit 3D-Visualizer (Three.js). Gesteuert per Mikrofon (Summen/Singen: Grundton, Filter, visuelle Energie) sowie per Text- oder JSON-Befehl im Terminal bzw. über WebSocket (vorbereitet für Sprachsteuerung).

## Aufbau

| Datei | Aufgabe |
|---|---|
| `server.py` | Einstiegspunkt: Audio-Engine, CLI und WebSocket-Server (`ws://localhost:8765`) |
| `audio_engine.py` | Synth, Sequenzer, Mikrofon-Pitch-Erkennung, FFT-Telemetrie, MIDI-Mitschnitt |
| `control_layer.py` | Geteilter Zustand, Parser für Text- und JSON-Befehle (`apply_command()`) |
| `web/` | Visualizer (`index.html`, `visualizer.js`; Three.js wird per CDN geladen) |

## Start

```bash
cd disco-gemini
python -m venv .venv && source .venv/bin/activate
pip install -r requirements.txt
python server.py              # ohne Mikrofon: python server.py --no-mic
python -m http.server 8000 --bind 127.0.0.1 --directory web
```

Danach `http://localhost:8000` öffnen. Auf dem Server per SSH-Tunnel (Ports 8000 und 8765) weiterleiten. Audioausgabe braucht ein Audiogerät am Rechner, auf dem `server.py` läuft.

## Steuerung

- **Summen/Singen:** setzt `root_note`, öffnet den Filter, erhöht die Energie.
- **Text:** `faster`, `slower`, `brighter`, `darker`, `arp`, `chord`, `bass`, `more intense`, `calm`, `chill`, `drop`, `root 60`, `tempo 128`
- **JSON:** `{"tempo": 128, "filter_cutoff": 2800, "melody_mode": "arp", "root_note": 57, "visual_intensity": 1.6}`
- **Beenden:** `quit` oder `Ctrl+C`; gespielte Noten landen in `session.mid` (ignoriert).
