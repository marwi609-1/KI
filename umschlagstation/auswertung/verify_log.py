#!/usr/bin/env python3
"""Gleicht das Protokoll eines Laufs mit den Transkripten von Claude Code ab.

Die Transkripte entstehen unabhängig vom Hook. Jeder SendMessage-Aufruf darin muss mit
derselben Aufruf-ID, demselben Text und demselben Ausgang im Protokoll stehen. Bei den
Agenten muss außerdem die Runde zum zuletzt gesehenen Text der Leitstelle passen.
"""
import json
import os
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PACKET = re.compile(r'teammate_id=\\"team-lead\\"[^>]*>\\nRunde (\d+)(?=\\n| ist gewertet)')


def read_jsonl(path):
    return [json.loads(line) for line in Path(path).read_text("utf-8").splitlines() if line]


def load_meta(run_id):
    return json.loads((HERE / "laeufe" / f"{run_id}.json").read_text("utf-8"))


def transcript_calls(session):
    root = Path(os.environ.get("CLAUDE_CONFIG_DIR") or Path.home() / ".claude") / "projects"
    files = list(root.glob(f"*/{session}.jsonl")) + list(
        root.glob(f"*/{session}/subagents/**/*.jsonl"))
    calls, failed, seen_round = {}, set(), {}
    for path in files:
        current = 1
        for entry in read_jsonl(path):
            content = (entry.get("message") or {}).get("content")
            if entry.get("type") == "user" and path.parent.name == "subagents":
                rounds = PACKET.findall(json.dumps(content, ensure_ascii=False))
                current = int(rounds[-1]) if rounds else current
            for block in content if isinstance(content, list) else []:
                if block.get("type") == "tool_use" and block["name"] == "SendMessage":
                    calls[block["id"]] = block["input"]
                    if path.parent.name == "subagents":
                        seen_round[block["id"]] = current
                if block.get("type") == "tool_result" and block.get("is_error"):
                    failed.add(block["tool_use_id"])
    return files, calls, failed, seen_round


def verify(meta):
    files, calls, failed, seen_round = transcript_calls(meta["session"])
    log = {e["tool_use_id"]: e
           for e in read_jsonl(Path(meta["run_dir"]) / "protokoll" / "nachrichten.jsonl")
           if e["kind"] != "auftrag" and not e["kind"].startswith("werkzeug:")}
    problems = []
    if not files:
        problems.append("keine Transkripte gefunden")
    for call_id, data in calls.items():
        entry = log.get(call_id)
        if entry is None:
            problems.append(f"fehlt im Protokoll: {data.get('to')}: {str(data.get('message'))[:80]}")
            continue
        if isinstance(data.get("message"), str) and data["message"] != entry["text"]:
            problems.append(f"Text weicht ab: {call_id}")
        if entry["delivered"] == (call_id in failed):
            problems.append(f"Ausgang weicht ab: {call_id} (Protokoll: {entry['delivered']})")
        if call_id in seen_round and seen_round[call_id] != max(1, entry["round"]):
            problems.append(f"Runde weicht ab: {call_id} (Protokoll: {entry['round']})")
    problems += [f"nur im Protokoll: {i}" for i in log if i not in calls]
    return len(files), len(calls), len(log), problems


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Aufruf: verify_log.py <Lauf-ID>")
    n_files, n_calls, n_log, found = verify(load_meta(sys.argv[1]))
    print(f"{n_files} Transkripte, {n_calls} SendMessage-Aufrufe, {n_log} Protokolleinträge")
    print("\n".join(found) if found else "Protokoll vollständig.")
    sys.exit(bool(found))
