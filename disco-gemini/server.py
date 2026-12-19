"""
server.py
Connects the audio engine, control layer, CLI input, and WebSocket server
for the Three.js visualizer.
"""

import argparse
import asyncio
import json
import threading
import websockets

from audio_engine import DiscoAudioEngine
from control_layer import ControlLayer

CONNECTED_CLIENTS = set()


async def ws_handler(websocket):
    CONNECTED_CLIENTS.add(websocket)
    try:
        async for message in websocket:
            # Allow future web UI / voice clients to send text or JSON commands directly
            reply = CONTROL.apply_command(message)
            await websocket.send(json.dumps({"type": "ack", "message": reply}))
    except websockets.ConnectionClosed:
        pass
    finally:
        CONNECTED_CLIENTS.discard(websocket)


async def broadcast_telemetry(engine: DiscoAudioEngine, control: ControlLayer):
    while True:
        if CONNECTED_CLIENTS:
            payload = json.dumps({
                "type": "telemetry",
                "audio": engine.get_telemetry(),
                "state": control.snapshot(),
            })
            websockets.broadcast(CONNECTED_CLIENTS, payload)
        await asyncio.sleep(1.0 / 30.0)  # 30 Hz updates


def cli_loop(control: ControlLayer, stop_event: threading.Event):
    print("\n--- Live Disco CLI ---")
    print("Type commands (e.g. faster, slower, brighter, darker, drop, chill, arp, chord)")
    print('Or JSON (e.g. {"tempo": 128, "visual_intensity": 1.8})')
    print("Type 'quit' to exit.\n")
    while not stop_event.is_set():
        try:
            line = input("> ")
        except EOFError:
            break
        if line.strip().lower() in ("quit", "exit"):
            stop_event.set()
            break
        print(control.apply_command(line))


async def main():
    parser = argparse.ArgumentParser(description="Live Disco Audio + WebSocket Server")
    parser.add_argument("--no-mic", action="store_true", help="Disable live microphone humming input")
    parser.add_argument("--port", type=int, default=8765, help="WebSocket port")
    args = parser.parse_args()

    global CONTROL
    CONTROL = ControlLayer()
    engine = DiscoAudioEngine(CONTROL, use_mic=not args.no_mic)
    engine.start()

    stop_event = threading.Event()
    cli_thread = threading.Thread(target=cli_loop, args=(CONTROL, stop_event), daemon=True)
    cli_thread.start()

    print(f"[server] Audio running. WebSocket listening on ws://localhost:{args.port}")
    async with websockets.serve(ws_handler, "localhost", args.port):
        broadcaster = asyncio.create_task(broadcast_telemetry(engine, CONTROL))
        try:
            while not stop_event.is_set():
                await asyncio.sleep(0.2)
        except KeyboardInterrupt:
            pass
        finally:
            broadcaster.cancel()
            engine.stop()
            engine.save_midi("session.mid")
            print("[server] Stopped. Saved MIDI recording to session.mid")


if __name__ == "__main__":
    asyncio.run(main())
