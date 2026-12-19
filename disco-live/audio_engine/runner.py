"""Treibt die Engine: echte Ausgabe über sounddevice, sonst ein stiller Echtzeit-Takt."""
from __future__ import annotations

import threading
import time

from .engine import BLOCK, DiscoEngine


class AudioRunner:
    """Startet die Wiedergabe in eigenem Thread/Callback.

    * Mit Soundkarte: ``sounddevice.OutputStream`` (Callback-Modus, niedrige Latenz).
    * Ohne (``silent=True`` oder PortAudio fehlt): Takt per ``sleep`` – die Visuals
      laufen weiter, es ist nur nichts zu hören. Praktisch auf Headless-Servern.
    """

    def __init__(self, engine: DiscoEngine, silent: bool = False, device=None) -> None:
        self.engine, self.silent, self.device = engine, silent, device
        self.mode = "stopped"
        self._stream = None
        self._thread: threading.Thread | None = None
        self._stop = threading.Event()

    def start(self) -> str:
        if not self.silent:
            try:
                import sounddevice as sd

                def cb(outdata, frames, _time, _status):
                    outdata[:] = self.engine.render(frames)

                self._stream = sd.OutputStream(
                    samplerate=self.engine.sr, blocksize=BLOCK, channels=2,
                    dtype="float32", device=self.device, callback=cb, latency="low",
                )
                self._stream.start()
                self.mode = "sounddevice"
                return self.mode
            except Exception as exc:                      # PortAudio fehlt / kein Gerät
                print(f"[audio] Keine Soundausgabe ({exc}); starte stillen Takt.")
        self._stop.clear()
        self._thread = threading.Thread(target=self._silent_loop, daemon=True)
        self._thread.start()
        self.mode = "silent"
        return self.mode

    def _silent_loop(self) -> None:
        period = BLOCK / self.engine.sr
        nxt = time.perf_counter()
        while not self._stop.is_set():
            self.engine.render(BLOCK)
            nxt += period
            time.sleep(max(0.0, nxt - time.perf_counter()))

    def stop(self) -> None:
        self._stop.set()
        if self._stream is not None:
            self._stream.stop()
            self._stream.close()
            self._stream = None
        self.mode = "stopped"
