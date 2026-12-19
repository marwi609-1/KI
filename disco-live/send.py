"""Kleiner Terminal-Client: schickt Text oder JSON an den laufenden Server.

    python send.py "schneller und dunkler"
    python send.py --json '{"cmd":"set_tempo","bpm":128}'
"""
import argparse
import json
import urllib.request

ap = argparse.ArgumentParser()
ap.add_argument("text", nargs="?", help="Freitext-Befehl")
ap.add_argument("--json", help="strukturierter Befehl als JSON")
ap.add_argument("--url", default="http://127.0.0.1:8765")
a = ap.parse_args()

path, body = ("/command", json.loads(a.json)) if a.json else ("/text", {"text": a.text or ""})
req = urllib.request.Request(a.url + path, json.dumps(body).encode(), {"Content-Type": "application/json"})
print(urllib.request.urlopen(req).read().decode())
