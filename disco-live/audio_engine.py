"""
audio_engine.py
Real-time Python disco synth engine using numpy + sounddevice + mido.
Includes optional live microphone humming/pitch tracking and FFT telemetry.
"""

import threading
import time
import numpy as np
import sounddevice as sd
import mido

from control_layer import ControlLayer


def midi_to_hz(note: float) -> float:
    return 440.0 * (2.0 ** ((note - 69.0) / 12.0))


def hz_to_midi(hz: float) -> int:
    return int(round(69.0 + 12.0 * np.log2(hz / 440.0)))


class DiscoAudioEngine:
    def __init__(self, control: ControlLayer, sample_rate: int = 44100, block_size: int = 1024, use_mic: bool = True):
        self.control = control
        self.sr = sample_rate
        self.block_size = block_size
        self.use_mic = use_mic

        # Playback state
        self.phase_bass = 0.0
        self.phase_lead = 0.0
        self.sample_pos = 0
        self.last_step = -1
        self.step_start_sample = 0
        self.filter_state = 0.0  # One-pole low-pass filter state

        # Current note frequencies
        self.current_bass_hz = midi_to_hz(33)
        self.current_lead_hz = midi_to_hz(57)
        self.kick_env = 0.0
        self.hat_env = 0.0
        self.lead_env = 0.0
        self.beat_flag = False

        # Telemetry shared with WebSocket broadcaster
        self._telemetry_lock = threading.Lock()
        self.telemetry = {
            "energy": 0.0,
            "low": 0.0,
            "mid": 0.0,
            "high": 0.0,
            "beat": False,
        }

        # Simple MIDI recording (saved on exit)
        self.midi_file = mido.MidiFile()
        self.midi_track = mido.MidiTrack()
        self.midi_file.tracks.append(self.midi_track)
        self.midi_track.append(mido.Message("program_change", program=38, time=0))  # Synth bass
        self._last_midi_time = time.time()

        # Streams
        self.out_stream = None
        self.mic_stream = None
        self._running = False

    def _record_midi_note(self, note: int, velocity: int = 90):
        now = time.time()
        delta_ticks = int(max(0, (now - self._last_midi_time) * 480))
        self._last_midi_time = now
        self.midi_track.append(mido.Message("note_on", note=int(note), velocity=velocity, time=delta_ticks))
        self.midi_track.append(mido.Message("note_off", note=int(note), velocity=0, time=120))

    def save_midi(self, path: str = "session.mid"):
        self.midi_file.save(path)

    def _audio_callback(self, outdata, frames, time_info, status):
        s = self.control.snapshot()
        bpm = s["tempo"]
        cutoff = s["filter_cutoff"] + s["mic_energy"] * 1800.0
        root = s["root_note"]
        mode = s["melody_mode"]

        # 16th-note step duration in samples
        samples_per_step = int((60.0 / bpm / 4.0) * self.sr)
        out = np.zeros(frames, dtype=np.float32)

        # Classic disco octave bassline intervals & melody arp
        bass_intervals = [0, 12, 0, 12, 3, 15, 5, 17, 0, 12, 0, 12, 7, 19, 5, 17]
        arp_intervals = [0, 3, 7, 10, 12, 10, 7, 3, 0, 5, 7, 12, 15, 12, 7, 5]

        # Low-pass filter coefficient (one-pole)
        rc = 1.0 / (2.0 * np.pi * min(cutoff, self.sr * 0.45))
        dt = 1.0 / self.sr
        alpha = dt / (rc + dt)

        for i in range(frames):
            cur_sample = self.sample_pos + i
            step = cur_sample // samples_per_step

            # Trigger sequencer step changes
            if step != self.last_step:
                self.last_step = step
                self.step_start_sample = cur_sample
                idx = step % 16

                # 4-on-the-floor kick
                if idx % 4 == 0:
                    self.kick_env = 1.0
                    self.beat_flag = True

                # Off-beat hi-hat
                if idx % 4 == 2:
                    self.hat_env = 0.8

                # Bass note
                bass_note = max(24, root - 24 + bass_intervals[idx])
                self.current_bass_hz = midi_to_hz(bass_note)

                # Melody note
                if mode == "arp":
                    lead_note = root + arp_intervals[idx]
                    self.lead_env = 0.7
                elif mode == "chord":
                    lead_note = root + (0 if idx % 4 == 0 else 7)
                    self.lead_env = 0.9 if idx % 4 == 0 else self.lead_env * 0.6
                else:  # "bass" mode
                    lead_note = root - 12
                    self.lead_env = 0.35

                self.current_lead_hz = midi_to_hz(lead_note)
                if idx % 2 == 0:
                    self._record_midi_note(lead_note, velocity=85)

            # Envelopes
            self.kick_env *= 0.9965
            self.hat_env *= 0.994
            self.lead_env *= 0.9985

            # Kick (pitch-swept sine)
            kick_freq = 48.0 + 110.0 * (self.kick_env ** 3)
            kick = np.sin(2.0 * np.pi * kick_freq * (cur_sample - self.step_start_sample) / self.sr) * self.kick_env * 0.75

            # Hi-hat (filtered noise burst)
            hat = (np.random.rand() * 2.0 - 1.0) * self.hat_env * 0.16

            # Bass (sawtooth wave)
            self.phase_bass = (self.phase_bass + self.current_bass_hz / self.sr) % 1.0
            bass = (2.0 * self.phase_bass - 1.0) * 0.30

            # Lead (detuned square/saw mix)
            self.phase_lead = (self.phase_lead + self.current_lead_hz / self.sr) % 1.0
            lead_raw = (0.6 if self.phase_lead < 0.5 else -0.6) + (2.0 * self.phase_lead - 1.0) * 0.4
            lead = lead_raw * self.lead_env * 0.22

            # Apply resonant-ish low-pass filter to synth bus
            synth = bass + lead
            self.filter_state += alpha * (synth - self.filter_state)

            sample = kick + hat + self.filter_state
            out[i] = np.tanh(sample * 1.1) * 0.7  # Soft clip

        self.sample_pos += frames
        outdata[:, 0] = out
        outdata[:, 1] = out

        # Compute FFT telemetry for visualizer
        spectrum = np.abs(np.fft.rfft(out))
        freqs = np.fft.rfftfreq(frames, d=1.0 / self.sr)
        low = float(np.mean(spectrum[(freqs >= 20) & (freqs < 180)]))
        mid = float(np.mean(spectrum[(freqs >= 180) & (freqs < 2000)]))
        high = float(np.mean(spectrum[(freqs >= 2000) & (freqs < 10000)]))
        energy = float(np.sqrt(np.mean(out ** 2)))

        with self._telemetry_lock:
            self.telemetry = {
                "energy": min(1.0, energy * 2.4),
                "low": min(1.0, low * 0.18),
                "mid": min(1.0, mid * 0.22),
                "high": min(1.0, high * 0.35),
                "beat": self.beat_flag,
            }
            self.beat_flag = False

    def _mic_callback(self, indata, frames, time_info, status):
        if not self.control.snapshot()["mic_enabled"]:
            return
        mono = indata[:, 0]
        rms = float(np.sqrt(np.mean(mono ** 2)))
        energy = min(1.0, rms * 10.0)

        pitch_hz = 0.0
        # Simple autocorrelation pitch detection when singing/humming loudly enough
        if energy > 0.12:
            corr = np.correlate(mono, mono, mode="full")[len(mono) - 1 :]
            min_lag = int(self.sr / 600)   # ~600 Hz max
            max_lag = int(self.sr / 85)    # ~85 Hz min
            if max_lag < len(corr):
                peak = np.argmax(corr[min_lag:max_lag]) + min_lag
                if peak > 0:
                    pitch_hz = self.sr / peak
                    midi_note = hz_to_midi(pitch_hz)
                    # Gently map hummed note into playable root range (C3 - C5)
                    while midi_note < 48:
                        midi_note += 12
                    while midi_note > 72:
                        midi_note -= 12
                    self.control.update(root_note=midi_note)

        self.control.update(mic_energy=energy, detected_pitch_hz=pitch_hz)

    def get_telemetry(self) -> dict:
        with self._telemetry_lock:
            return dict(self.telemetry)

    def start(self):
        self._running = True
        self.out_stream = sd.OutputStream(
            samplerate=self.sr,
            blocksize=self.block_size,
            channels=2,
            callback=self._audio_callback,
        )
        self.out_stream.start()

        if self.use_mic:
            try:
                self.mic_stream = sd.InputStream(
                    samplerate=self.sr,
                    blocksize=2048,
                    channels=1,
                    callback=self._mic_callback,
                )
                self.mic_stream.start()
            except Exception as exc:
                print(f"[mic] Could not open microphone ({exc}). Continuing without mic input.")

    def stop(self):
        self._running = False
        if self.out_stream:
            self.out_stream.stop()
            self.out_stream.close()
        if self.mic_stream:
            self.mic_stream.stop()
            self.mic_stream.close()
