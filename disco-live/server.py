"""Server: verbindet Audio-Engine, Control-Schicht und Web-Frontend.

    python server.py                 # Ton über sounddevice, http://127.0.0.1:8765
    python server.py --silent        # ohne Soundausgabe (Visuals + Steuerung laufen trotzdem)

WebSocket ``/ws`` (JSON, in beide Richtungen):

  Server → Client   {"type":"frame", ...}   ~50×/s: Spektrum, Bass/Mid/High, Beat-Zähler …
                    {"type":"state", ...}   ~4×/s: Tempo, Filter, Melodie-Raster …
                    {"type":"event", "text"} Protokollzeile („Tempo → 128 BPM“)
  Client → Server   {"type":"hum", "f0":220.0, "level":0.4}   Pitch-Frame vom Mikro
                    {"type":"text", "text":"schneller"}        Freitext / Transkript
                    {"type":"command", "cmd":"set_tempo", "bpm":128}   strukturiert

Dieselben Befehle gehen auch per HTTP: POST /text, POST /command (siehe README).
"""
from __future__ import annotations

import argparse
import asyncio
import contextlib
import io
import json
from pathlib import Path

import uvicorn
from fastapi import Body, FastAPI, Response, WebSocket, WebSocketDisconnect
from fastapi.staticfiles import StaticFiles

from audio_engine import AudioRunner, DiscoEngine
from audio_engine.midi_export import loop_to_midi
from control import Controller, HumInterpreter, TOOL_DECLARATIONS

WEB_DIR = Path(__file__).parent / "web"
FRAME_HZ, STATE_HZ = 50, 4

engine = DiscoEngine()
runner = AudioRunner(engine)
clients: set[WebSocket] = set()
pending_events: list[str] = []


def _on_event(msg: str) -> None:
    pending_events.append(msg)


controller = Controller(engine, _on_event)
hum = HumInterpreter(controller)


async def _broadcast(payload: dict) -> None:
    text = json.dumps(payload)
    for ws in list(clients):
        try:
            await ws.send_text(text)
        except Exception:
            clients.discard(ws)


async def _pump() -> None:
    """Schickt Analyse-Frames, Zustand und Ereignisse an alle Browser."""
    tick = 0
    while True:
        await asyncio.sleep(1 / FRAME_HZ)
        if clients:
            await _broadcast({"type": "frame", "hum": hum.voiced, **engine.analysis()})
            if tick % (FRAME_HZ // STATE_HZ) == 0:
                await _broadcast({"type": "state", "audio": runner.mode,
                                  "hum_mapping": controller.hum_mapping, **engine.state()})
        while pending_events:
            await _broadcast({"type": "event", "text": pending_events.pop(0)})
        tick += 1


@contextlib.asynccontextmanager
async def lifespan(_: FastAPI):
    mode = runner.start()
    print(f"[audio] Modus: {mode}")
    task = asyncio.create_task(_pump())
    yield
    task.cancel()
    runner.stop()


app = FastAPI(title="Disco Live", lifespan=lifespan)


@app.websocket("/ws")
async def ws_endpoint(ws: WebSocket) -> None:
    await ws.accept()
    clients.add(ws)
    try:
        while True:
            msg = json.loads(await ws.receive_text())
            kind = msg.get("type")
            if kind == "hum":
                hum.feed(float(msg.get("f0", 0)), float(msg.get("level", 0)))
            elif kind == "text":
                for r in controller.handle_text(str(msg.get("text", ""))):
                    if not r.ok:
                        _on_event("⚠ " + r.message)
            elif kind == "command":
                res = controller.execute({k: v for k, v in msg.items() if k != "type"})
                if not res.ok:
                    _on_event("⚠ " + res.message)
            else:
                _on_event(f"⚠ Unbekannter Nachrichtentyp: {kind!r}")
    except WebSocketDisconnect:
        pass
    except json.JSONDecodeError:
        pass
    finally:
        clients.discard(ws)


@app.post("/command")
def post_command(body: dict = Body(...)) -> dict:
    """Strukturierter Befehl, z. B. {"cmd":"set_tempo","bpm":128}."""
    return controller.execute(body).to_dict()


@app.post("/text")
def post_text(body: dict = Body(...)) -> dict:
    """Freitext, z. B. {"text":"mach es schneller und dunkler"}."""
    results = controller.handle_text(str(body.get("text", "")))
    for r in results:
        if not r.ok:
            _on_event("⚠ " + r.message)
    return {"results": [r.to_dict() for r in results]}


@app.get("/tools")
def get_tools() -> list[dict]:
    """Function-Calling-Deklarationen für Gemini Live o. ä."""
    return TOOL_DECLARATIONS


@app.get("/state")
def get_state() -> dict:
    return {"audio": runner.mode, **engine.state()}


@app.get("/loop.mid")
def get_midi() -> Response:
    """Aktuellen Loop als MIDI-Datei herunterladen (mido)."""
    buf = io.BytesIO()
    loop_to_midi(engine).save(file=buf)
    return Response(buf.getvalue(), media_type="audio/midi",
                    headers={"Content-Disposition": 'attachment; filename="disco-loop.mid"'})


# Statisches Frontend zuletzt, damit es die API-Routen nicht überdeckt
app.mount("/", StaticFiles(directory=WEB_DIR, html=True), name="web")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--host", default="127.0.0.1", help="nur lokal binden (Standard)")
    ap.add_argument("--port", type=int, default=8765)
    ap.add_argument("--silent", action="store_true", help="keine Soundausgabe")
    ap.add_argument("--device", default=None, help="sounddevice-Gerät (Name oder Index)")
    args = ap.parse_args()
    runner.silent = args.silent
    runner.device = int(args.device) if args.device and args.device.isdigit() else args.device
    uvicorn.run(app, host=args.host, port=args.port, log_level="warning")
