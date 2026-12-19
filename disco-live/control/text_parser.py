"""Sehr einfacher Regelparser: Freitext (de/en) → Befehlsliste.

Bewusst simpel gehalten. Mit Gemini Live braucht man ihn kaum noch, weil das
Modell direkt Tool-Calls schickt – er bleibt als Fallback und für Tipp-Eingabe.
"""
from __future__ import annotations

import re

_BASS_RULES: list[tuple[str, dict]] = [
    (r"(?:mehr|more|fetter\w*|stärker\w*|extra)\s+bass|bass\s+(?:lauter|boost|rauf|hoch|stärker|fetter|up)|bass\s+an\b|boost the bass",
     {"cmd": "adjust_bass", "delta": 0.4}),
    (r"(?:weniger|less|schwächer\w*)\s+bass|bass\s+(?:leiser|runter|weniger|down|schwächer)|kein(?:en)?\s+bass|bass\s+aus\b|no bass",
     {"cmd": "adjust_bass", "delta": -0.4}),
]

_RULES: list[tuple[str, list[dict]]] = [
    (r"\b(schneller|faster|speed up|beschleunig)", [{"cmd": "adjust_tempo", "delta": 8}]),
    (r"\b(langsamer|slower|slow down|runter vom gas)", [{"cmd": "adjust_tempo", "delta": -8}]),
    (r"\b(dunkler|dumpf|darker|filter zu|close the filter|muffled)", [{"cmd": "adjust_filter", "delta": -0.25}]),
    (r"\b(heller|brighter|öffne|oeffne|filter auf|open the filter|sweep)", [{"cmd": "adjust_filter", "delta": 0.25}]),
    (r"\b(drop|peak|volle power|full power|ausrasten|mehr energie|more energy|lauter|intensiver)",
     [{"cmd": "adjust_intensity", "delta": 0.25}]),
    (r"\b(breakdown|ruhiger|calmer|chill|weniger energie|less energy|leiser|sanfter)",
     [{"cmd": "adjust_intensity", "delta": -0.25}]),
    (r"\b(mehr echo|more delay|mehr delay|echo an)", [{"cmd": "set_delay", "value": 0.6}]),
    (r"\b(weniger echo|less delay|kein echo|echo aus|no delay)", [{"cmd": "set_delay", "value": 0.05}]),
    (r"\b(lösche|loesche|clear|neue melodie|new melody)", [{"cmd": "clear_melody"}]),
    (r"\b(summen aus|hum off|stimme aus)", [{"cmd": "set_hum_mapping", "record": False, "intensity": False, "filter": False}]),
    (r"\b(summen an|hum on|stimme an)", [{"cmd": "set_hum_mapping", "record": True, "intensity": True, "filter": True}]),
    (r"\b(moll|minor)\b", [{"cmd": "set_scale", "name": "minor"}]),
    (r"\b(dur|major)\b", [{"cmd": "set_scale", "name": "major"}]),
    (r"\b(dorisch|dorian)", [{"cmd": "set_scale", "name": "dorian"}]),
    (r"\b(pentatonik|pentatonic)", [{"cmd": "set_scale", "name": "pentatonic"}]),
]


def parse_text(text: str) -> list[dict]:
    t = text.lower()
    cmds: list[dict] = []

    # Absolutes Tempo: "128 bpm", "tempo 120", "bpm auf 130"
    m = re.search(r"(\d{2,3})\s*(?:bpm|schläge)", t) or re.search(r"(?:tempo|bpm)\D{0,12}(\d{2,3})", t)
    if m:
        cmds.append({"cmd": "set_tempo", "bpm": int(m.group(1))})
        t = t.replace(m.group(0), " ")

    # Grundton: "in C", "in f#", "root d"
    m = re.search(r"\b(?:in|root|grundton)\s+([a-g][#♯]?)\b", t)
    if m:
        cmds.append({"cmd": "set_scale", "root": m.group(1).upper()})

    # Bass-Phrasen zuerst (und aus dem Text nehmen, sonst löst "bass lauter" auch "lauter" aus)
    bass_hits = []
    for pattern, cmd in _BASS_RULES:
        m = re.search(pattern, t)
        if m:
            bass_hits.append((m.start(), cmd))
            t = t[:m.start()] + " " * len(m.group(0)) + t[m.end():]   # gleiche Länge → Positionen bleiben

    # Regeln in der Reihenfolge ausführen, in der die Wörter im Satz stehen
    hits = [(m.start(), cmd_list) for pattern, cmd_list in _RULES if (m := re.search(pattern, t))]
    hits += [(pos, [cmd]) for pos, cmd in bass_hits]
    for _, cmd_list in sorted(hits, key=lambda h: h[0]):
        cmds.extend(dict(c) for c in cmd_list)
    return cmds
