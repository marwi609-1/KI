# Disco Live

Interaktive Live-Disco-Demo: Ein Loop (Drums, Bass, Lead) wird per **Summen/Singen** und **Sprach- bzw. Textbefehlen** verändert, die **Three.js-Visuals** reagieren auf Beat, Spektrum und Energie.

Python erzeugt und spielt den Ton (numpy-Synths, scipy-Filter, `mido` für MIDI), der Browser zeigt die Visuals und erkennt per Mikrofon die Tonhöhe.

```
Browser                                   Python (server.py)
┌──────────────────────┐   hum/text/cmd   ┌─────────────────────────────────────────┐
│ Mikro → YIN (pitch.js)│ ───────────────► │ control/  HumInterpreter, Controller,   │
│ Three.js (visuals.js) │ ◄─────────────── │           Textparser, Tool-Schema       │
└──────────────────────┘  frames (50 Hz)   │ audio_engine/  Sequencer, Synth, Filter,│──► sounddevice
                                           │                Delay, Analyse, MIDI     │
                                           └─────────────────────────────────────────┘
```

## Start

Python ≥ 3.10, auf dem Rechner, an dem du hörst (Ton kommt aus Python, nicht aus dem Browser).

```bash
cd disco-live
python -m venv .venv && source .venv/bin/activate
pip install -r requirements.txt
python server.py                # dann http://127.0.0.1:8765 öffnen
```

* Linux: für `sounddevice` wird PortAudio gebraucht (`sudo apt install libportaudio2`).
* `python server.py --silent` startet ohne Ton (Visuals und Steuerung laufen trotzdem). Das passiert automatisch, wenn kein Audiogerät gefunden wird.
* `--device <Name|Index>` wählt das Ausgabegerät, `--port` ändert den Port. Der Server bindet nur an `127.0.0.1`; auf einem Server per SSH-Tunnel zugreifen (`ssh -L 8765:127.0.0.1:8765 …`) – dann ist die Ton-Ausgabe aber auf dem Server, nicht bei dir.
* Three.js kommt per CDN (gepinnt auf 0.160.0), es ist kein Build nötig, aber beim ersten Laden Internet.

**Bedienung:** „🎤 Mikro starten“ klicken (Browser fragt nach Erlaubnis) und summen. **Kopfhörer benutzen**, sonst hört das Mikro die Musik mit und verwirrt die Tonhöhenerkennung.

| Du … | passiert |
|---|---|
| summst einen Ton (≥ ~130 ms stabil) | Note wird auf die Tonleiter quantisiert und an der gesungenen Loop-Position in die Melodie geschrieben (Looper-Prinzip) |
| summst lauter/leiser | Intensität (Dichte der Drums, Lead-Pegel, Sättigung, Bloom) |
| summst hoch/tief | Filter-Cutoff (tief = dumpf, hoch = offen) |
| tippst „schneller“, „dunkler“, „128 bpm“, „drop“, „breakdown“, „in C dur“, „lösche die Melodie“, „summen aus“ | siehe `control/text_parser.py` |
| nutzt die Regler | Tempo, Filter, Energie |

`GET /loop.mid` lädt den aktuellen Loop als MIDI-Datei (3 Spuren, erzeugt mit `mido`).

## Ohne Python: Browser-Version (z. B. iPad)

Dieselbe Seite läuft auch **komplett im Browser**: `web/js/local/` enthält Engine (WebAudio), Befehle, Textparser und Summ-Interpreter als JavaScript-Gegenstück zu `audio_engine/` und `control/`. `web/js/backend.js` wählt automatisch: antwortet `/state` (Python-Server läuft), spricht die Seite mit dem Server, sonst startet sie lokal. Mit `?local` bzw. `?server` hinter der URL lässt sich das erzwingen.

```bash
cd disco-live/web && python -m http.server 8000 --bind 127.0.0.1     # nur statische Dateien, kein Audio-Server
```

* Die Seite braucht eine **https-Adresse** (oder `localhost`), sonst gibt der Browser das Mikrofon nicht frei. Tippen auf „▶ Disco starten“ ist nötig, weil iOS Ton nur nach einer Geste erlaubt.
* **GitHub Pages:** `.github/workflows/pages-disco-live.yml` veröffentlicht `disco-live/web/` bei jedem Push auf `master` (https://marwi609-1.github.io/KI/). Einmalig: Repo → Settings → Pages → Source „GitHub Actions“. Die Seite ist öffentlich; Mikrofon und Ton funktionieren dort, weil Pages https liefert.
* Als Artifact veröffentlicht sind Mikrofone gesperrt: dort gehen Musik, Visuals, Regler und Textbefehle, aber kein Summen.
* Die JS-Engine klingt ähnlich, ist aber **nicht bitgleich** zur Python-Engine (WebAudio-Oszillatoren und -Filter statt numpy/scipy); Pegel wurden angeglichen (RMS ≈ 0,18 vs. 0,24).
* Auf dem iPad selbst ungetestet; geprüft in Chromium (Playwright, Fake-Mikro).

## Module

| Ordner | Aufgabe | Kennt nicht |
|---|---|---|
| `audio_engine/` | Sequencer (16 Schritte × 4 Takte), Synths (Kick, Clap, Hats, Bass, Lead), Resonanz-Tiefpass, Delay, Sidechain-Pump, Spektrum-/Beat-Analyse, MIDI-Export. `DiscoEngine.render(n)` liefert Samples, ohne Soundkarte nutzbar. | Netzwerk, Browser |
| `control/` | `Controller` (Befehle validieren und ausführen), `HumInterpreter` (Pitch-Frames → Musik), `text_parser` (Freitext → Befehle), `TOOL_DECLARATIONS` (Function-Calling-Schema) | Audio-Details |
| `web/` | `visuals.js` (Three.js, nur `update(frame, dt)`), `pitch.js` (Mikro + YIN), `main.js` (Verdrahtung, UI) | Musiktheorie |
| `server.py` | FastAPI: WebSocket `/ws`, HTTP-Endpunkte, statisches Frontend | – |

## Steuer-Schnittstelle (für Sprache später)

Alles läuft durch dieselbe Schicht, egal woher der Befehl kommt:

```bash
python send.py "schneller und dunkler"                         # Freitext
python send.py --json '{"cmd":"set_tempo","bpm":128}'          # strukturiert
curl -X POST localhost:8765/command -H 'Content-Type: application/json' \
     -d '{"cmd":"set_filter","value":0.2}'
curl localhost:8765/tools                                      # Tool-Schema (JSON)
```

Befehle: `set_tempo`, `adjust_tempo`, `set_filter`, `adjust_filter`, `set_intensity`, `adjust_intensity`, `set_delay`, `set_bass`, `adjust_bass`, `set_melody`, `clear_melody`, `set_scale`, `set_hum_mapping` (Details und Wertebereiche in `control/commands.py`). Ungültige Werte werden begrenzt bzw. mit `{"ok": false, …}` abgelehnt.

### Gemini Live / Antigravity Voice Mode anbinden (Vorbereitung, noch nicht umgesetzt)

Die Schnittstelle ist so geschnitten, dass ein Voice-Adapter nur dünn sein muss:

1. **Tools:** `GET /tools` (bzw. `control.TOOL_DECLARATIONS`) liefert die Befehle als Function-Declarations. Sie bei der Live-Session als Tools registrieren.
2. **Tool-Call → Musik:** kommt ein Function-Call, `Controller.handle_tool_call(name, args)` aufrufen (im selben Prozess) oder `POST /command` mit `{"cmd": name, **args}` (aus einem separaten Prozess). Das Ergebnis `{"ok", "message"}` als Tool-Antwort zurückgeben.
3. **Nur Transkript:** liefert der Voice Mode bloß Text, `POST /text` bzw. WebSocket `{"type":"text","text":…}`; der Regelparser übersetzt.
4. **Summen bleibt im Browser:** `pitch.js` schickt weiter `{"type":"hum"}`-Frames; Mikro für die Stimme und für Voice Mode können parallel laufen (zwei Mikrofon-Streams) oder der Adapter schickt später eigene `hum`-Frames.

Nicht getestet: der Adapter selbst und die Live-API; nur die Seite dieses Projekts ist fertig und getestet.

## Tests

```bash
pip install pytest httpx
python -m pytest tests
```

Engine, Befehle, Textparser, Summ-Interpreter, MIDI-Export und Server laufen ohne Soundkarte.

## Grenzen der ersten Version

* Ein Loop (4 Takte, feste Akkordfolge i–VI–III–VII), Melodie = ein Takt, 16 Schritte; Tonleitern: Moll, Dur, Dorisch, Pentatonik.
* Einsingen kennt keine Notenlängen und löscht nie automatisch (nur „Melodie löschen“ oder Überschreiben).
* Naive Sägezahn-Oszillatoren (leichtes Aliasing, durch Tiefpass großteils verdeckt).
* Pitch-Latenz grob 100–200 ms (Fensterlänge + Stabilitätsprüfung); der Look-back-Wert (`lookback_s`, 0,15 s) gleicht das beim Einsingen aus, wurde aber nur mit synthetischem Mikro-Signal geprüft, nicht mit echter Stimme.
* Auf Windows/macOS ungetestet.
