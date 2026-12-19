"""
control_layer.py
Shared state and command parser for text or structured JSON commands.
Designed so Antigravity Voice Mode or Gemini Live can plug straight into `apply_command()`.
"""

from dataclasses import dataclass, asdict
import json
import threading
from typing import Any, Dict


@dataclass
class SessionState:
    tempo: float = 122.0             # BPM (80 - 160)
    filter_cutoff: float = 1400.0    # Low-pass filter Hz (200 - 6000)
    melody_mode: str = "arp"         # "arp" | "chord" | "bass"
    root_note: int = 57              # MIDI note (57 = A3)
    visual_intensity: float = 1.0    # Visual multiplier (0.3 - 2.5)
    mic_enabled: bool = True
    mic_energy: float = 0.0          # Live mic loudness (0.0 - 1.0)
    detected_pitch_hz: float = 0.0   # Live detected vocal pitch


class ControlLayer:
    def __init__(self, initial_state: SessionState | None = None):
        self._lock = threading.Lock()
        self.state = initial_state or SessionState()

    def snapshot(self) -> Dict[str, Any]:
        with self._lock:
            return asdict(self.state)

    def update(self, **kwargs) -> Dict[str, Any]:
        """Thread-safe partial update with clamping."""
        with self._lock:
            if "tempo" in kwargs:
                self.state.tempo = float(max(80.0, min(160.0, kwargs["tempo"])))
            if "filter_cutoff" in kwargs:
                self.state.filter_cutoff = float(max(200.0, min(6000.0, kwargs["filter_cutoff"])))
            if "melody_mode" in kwargs and kwargs["melody_mode"] in ("arp", "chord", "bass"):
                self.state.melody_mode = kwargs["melody_mode"]
            if "root_note" in kwargs:
                self.state.root_note = int(max(36, min(79, kwargs["root_note"])))
            if "visual_intensity" in kwargs:
                self.state.visual_intensity = float(max(0.3, min(2.5, kwargs["visual_intensity"])))
            if "mic_enabled" in kwargs:
                self.state.mic_enabled = bool(kwargs["mic_enabled"])
            if "mic_energy" in kwargs:
                self.state.mic_energy = float(max(0.0, min(1.0, kwargs["mic_energy"])))
            if "detected_pitch_hz" in kwargs:
                self.state.detected_pitch_hz = float(kwargs["detected_pitch_hz"])
            return asdict(self.state)

    def apply_command(self, raw: str) -> str:
        """
        Accepts either:
          1. A JSON object string, e.g. '{"tempo": 128, "melody_mode": "chord"}'
          2. Simple natural text commands, e.g. 'faster', 'brighter', 'drop'
        Returns a short status message.
        """
        text = raw.strip()
        if not text:
            return "Empty command."

        # 1. Try structured JSON first
        if text.startswith("{"):
            try:
                payload = json.loads(text)
                if not isinstance(payload, dict):
                    return "JSON command must be an object."
                updated = self.update(**payload)
                return f"Updated state -> {updated}"
            except json.JSONDecodeError as exc:
                return f"Invalid JSON: {exc}"

        # 2. Fallback to simple natural-language commands
        cmd = text.lower()
        s = self.snapshot()

        if "faster" in cmd or "speed up" in cmd:
            self.update(tempo=s["tempo"] + 8)
            return f"Tempo -> {self.state.tempo:.0f} BPM"
        if "slower" in cmd or "slow down" in cmd:
            self.update(tempo=s["tempo"] - 8)
            return f"Tempo -> {self.state.tempo:.0f} BPM"
        if "bright" in cmd or "open filter" in cmd:
            self.update(filter_cutoff=s["filter_cutoff"] * 1.45)
            return f"Filter -> {self.state.filter_cutoff:.0f} Hz"
        if "dark" in cmd or "muffled" in cmd or "close filter" in cmd:
            self.update(filter_cutoff=s["filter_cutoff"] * 0.65)
            return f"Filter -> {self.state.filter_cutoff:.0f} Hz"
        if "drop" in cmd:
            self.update(tempo=128, filter_cutoff=4200, melody_mode="arp", visual_intensity=1.9)
            return "DROP triggered!"
        if "chill" in cmd or "breakdown" in cmd:
            self.update(tempo=112, filter_cutoff=700, melody_mode="chord", visual_intensity=0.7)
            return "Chill breakdown active."
        if "intense" in cmd or "more energy" in cmd:
            self.update(visual_intensity=s["visual_intensity"] + 0.35)
            return f"Visual intensity -> {self.state.visual_intensity:.2f}"
        if "calm" in cmd or "less energy" in cmd:
            self.update(visual_intensity=s["visual_intensity"] - 0.35)
            return f"Visual intensity -> {self.state.visual_intensity:.2f}"
        if "arp" in cmd:
            self.update(melody_mode="arp")
            return "Melody mode -> arp"
        if "chord" in cmd:
            self.update(melody_mode="chord")
            return "Melody mode -> chord"
        if "bass" in cmd:
            self.update(melody_mode="bass")
            return "Melody mode -> bass"
        if cmd.startswith("root "):
            try:
                note = int(cmd.split()[1])
                self.update(root_note=note)
                return f"Root note -> MIDI {self.state.root_note}"
            except ValueError:
                return "Usage: root <midi_note> (e.g. root 60)"
        if cmd.startswith("tempo "):
            try:
                bpm = float(cmd.split()[1])
                self.update(tempo=bpm)
                return f"Tempo -> {self.state.tempo:.0f} BPM"
            except ValueError:
                return "Usage: tempo <bpm> (e.g. tempo 126)"

        return f"Unrecognized command: '{text}'"
