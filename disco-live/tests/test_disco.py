"""Tests ohne Soundkarte: Engine rendert Blöcke direkt."""
import io
import sys
from pathlib import Path

import mido
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from audio_engine import DiscoEngine  # noqa: E402
from audio_engine.midi_export import loop_to_midi  # noqa: E402
from control import Controller, HumInterpreter, parse_text  # noqa: E402


def run(engine, seconds):
    n = int(engine.sr * seconds / 512)
    return np.concatenate([engine.render(512) for _ in range(n)])


def test_render_is_finite_and_bounded():
    out = run(DiscoEngine(), 4)
    assert np.isfinite(out).all() and 0.1 < np.abs(out).max() <= 1.0


def test_beats_follow_tempo():
    e = DiscoEngine(bpm=120)
    run(e, 8)                                   # 120 BPM → 4 Kicks/2 s → 16
    assert e.beat_count in (16, 17)
    e2 = DiscoEngine(bpm=60)
    run(e2, 8)
    assert e2.beat_count in (8, 9)


def test_filter_darkens_sound():
    def highs(cutoff):
        e = DiscoEngine(cutoff=cutoff, intensity=0.8)
        run(e, 1)
        e.cutoff = e._cut_now = cutoff
        run(e, 2)
        return e.analysis()["high"]
    assert highs(300) < highs(9000)


def test_intensity_zero_is_quiet():
    e = DiscoEngine(intensity=0.0)
    assert np.abs(run(e, 2)).max() < 0.01


def test_commands_clamp_and_validate():
    e = DiscoEngine()
    c = Controller(e)
    assert c.execute({"cmd": "set_tempo", "bpm": 500}).ok and e.bpm == 180
    assert not c.execute({"cmd": "set_tempo"}).ok            # fehlendes Argument
    assert not c.execute({"cmd": "gibt_es_nicht"}).ok
    assert not c.execute({"cmd": "set_scale", "name": "xyz"}).ok
    assert c.execute({"cmd": "set_scale", "name": "major", "root": "C"}).ok
    assert (e.scale_name, e.root_pc) == ("major", 0)
    assert not c.execute({"cmd": "set_melody", "degrees": [1, 2]}).ok


def test_text_parser():
    assert parse_text("schneller")[0] == {"cmd": "adjust_tempo", "delta": 8}
    assert {"cmd": "set_tempo", "bpm": 128} in parse_text("stell auf 128 bpm")
    assert parse_text("dunkler und langsamer")[0]["cmd"] == "adjust_filter"
    assert parse_text("blabla") == []


def test_bass_commands_and_parser():
    assert parse_text("mehr bass") == [{"cmd": "adjust_bass", "delta": 0.4}]
    assert parse_text("Mach mehr Bass bitte") == [{"cmd": "adjust_bass", "delta": 0.4}]
    assert parse_text("bass lauter") == [{"cmd": "adjust_bass", "delta": 0.4}]      # nicht zusätzlich "lauter"
    assert parse_text("weniger Bass") == [{"cmd": "adjust_bass", "delta": -0.4}]
    assert parse_text("more bass and darker")[0]["cmd"] == "adjust_bass"
    assert [c["cmd"] for c in parse_text("dunkler und mehr bass")] == ["adjust_filter", "adjust_bass"]
    e = DiscoEngine()
    c = Controller(e)
    assert c.handle_text("mehr bass")[0].ok and abs(e.bass_gain - 1.4) < 1e-9
    assert c.execute({"cmd": "set_bass", "value": 9}).ok and e.bass_gain == 2.0


def test_bass_gain_changes_low_end():
    def low(g):
        e = DiscoEngine(bass_gain=g, intensity=0.5)
        run(e, 3)
        return e.analysis()["bass"]
    assert low(0.0) < low(2.0)


def test_hum_records_note_after_stable_frames():
    e = DiscoEngine()
    e.clear_melody()
    c = Controller(e)
    h = HumInterpreter(c)
    run(e, 0.3)
    for _ in range(3):
        h.feed(220.0, 0.5)
    assert all(d is None for d in e.melody)                  # noch nicht stabil
    h.feed(220.0, 0.5)
    assert sum(d is not None for d in e.melody) == 1
    h.feed(220.0, 0.5)                                       # gleicher Ton → kein zweiter Eintrag
    assert sum(d is not None for d in e.melody) == 1
    assert e.intensity > 0.4                                  # Lautstärke → Intensität


def test_hum_quantizes_to_scale():
    e = DiscoEngine()                                         # A-Moll
    scale_pcs = {(e.root_pc + s) % 12 for s in e._scale}
    for midi in np.arange(50, 80, 0.5):
        deg = e.midi_to_degree(midi)
        assert e.degree_to_midi(deg) % 12 in scale_pcs


def test_silence_does_not_record_or_crash():
    e = DiscoEngine()
    before = list(e.melody)
    h = HumInterpreter(Controller(e))
    for _ in range(10):
        h.feed(0.0, 0.0)
    assert e.melody == before


def test_midi_export_roundtrip():
    e = DiscoEngine()
    buf = io.BytesIO()
    loop_to_midi(e).save(file=buf)
    buf.seek(0)
    mid = mido.MidiFile(file=buf)
    assert [t.name for t in mid.tracks] == ["drums", "bass", "lead"]
    notes = [m for m in mid.tracks[2] if m.type == "note_on"]
    assert len(notes) == sum(d is not None for d in e.melody) * 4


def test_server_endpoints_and_ws():
    from fastapi.testclient import TestClient
    import server
    server.runner.silent = True
    with TestClient(server.app) as client:
        assert client.post("/command", json={"cmd": "set_tempo", "bpm": 130}).json()["ok"]
        assert server.engine.bpm == 130
        r = client.post("/text", json={"text": "dunkler"}).json()
        assert r["results"][0]["ok"]
        assert any(t["name"] == "set_tempo" for t in client.get("/tools").json())
        assert client.get("/loop.mid").content.startswith(b"MThd")
        with client.websocket_connect("/ws") as ws:
            ws.send_json({"type": "command", "cmd": "set_intensity", "value": 0.9})
            seen = set()
            for _ in range(40):
                seen.add(ws.receive_json()["type"])
                if {"frame", "state", "event"} <= seen:
                    break
            assert {"frame", "state", "event"} <= seen
        assert client.get("/").status_code == 200
