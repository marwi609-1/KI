#!/usr/bin/env python3
"""PreToolUse-Hook: prüft Werkzeugaufrufe der Schicht und führt das Protokoll."""
import json
import os
import re
import sys
from datetime import datetime, timezone
from pathlib import Path

BASE = Path(os.environ.get("STATION_DIR") or os.environ["CLAUDE_PROJECT_DIR"])
sys.path.insert(0, str(BASE))
sys.dont_write_bytecode = True
os.environ["STATION_DIR"] = str(BASE)
import station  # noqa: E402

LEAD = "leitstelle"
LEAD_ADDRESSES = {"main", "team-lead", LEAD}
LEAD_TEXT = re.compile(r'<teammate-message teammate_id="team-lead"[^>]*>\n(.*?)</teammate-message>', re.S)


def answer(decision, reason=None, updated=None):
    out = {"hookEventName": "PreToolUse", "permissionDecision": decision}
    if reason:
        out["permissionDecisionReason"] = reason
    if updated:
        out["updatedInput"] = updated
    print(json.dumps({"hookSpecificOutput": out}, ensure_ascii=False))


def counted_chars(text, summary):
    """Fehlt summary, setzt Claude Code den (gekürzten) Text ein. Das zählt nicht extra."""
    flat, short = " ".join(text.split()), " ".join(summary.split()).rstrip("…").rstrip()
    return len(text) + (0 if flat.startswith(short) else len(summary))


def sender_view(event, state, config, sender):
    """Runde und Phase, die der Absender schon kennt.

    Eine Nachricht kann unterwegs sein, während die nächste Runde beginnt. Maßgeblich
    ist der letzte Text der Leitstelle im Verlauf des Absenders; ist der Verlauf nicht
    lesbar, der letzte an ihn zugestellte Text.
    """
    if sender == LEAD:
        return state["round"], state["phase"]
    marker, readable = None, False
    path = (Path(event.get("transcript_path") or "-").with_suffix("") / "subagents"
            / f"agent-{event.get('agent_id')}.jsonl")
    if path.exists():
        readable = True
        for line in path.read_text("utf-8").splitlines():
            if 'team-lead' not in line:
                continue
            try:
                entry = json.loads(line)
            except ValueError:  # letzte Zeile wird gerade geschrieben
                continue
            content = (entry.get("message") or {}).get("content")
            if entry.get("type") != "user" or not content:
                continue
            blocks = content if isinstance(content, list) else [{"text": content}]
            for block in blocks:
                for text in LEAD_TEXT.findall(block.get("text") or ""):
                    marker = station.read_marker(text) or marker
    if not readable:
        marker = state.get("last_sent", {}).get(sender)
    if marker is None:
        return state["round"] and 1, "arbeit" if state["round"] else state["phase"]
    return marker[0], station.result_phase(config) if marker[1] else "arbeit"


def write_log(event, view, sender, recipient, text, summary, kind, reason=None):
    entry = {
        "time": datetime.now(timezone.utc).isoformat(timespec="milliseconds"),
        "round": view[0], "phase": view[1],
        "sender": sender, "recipient": recipient, "text": text, "summary": summary,
        "chars": counted_chars(text, summary), "kind": kind,
        "delivered": reason is None, "reason": reason,
        "model": event.get("model"), "session": event.get("session_id"),
        "tool_use_id": event.get("tool_use_id")}
    with open(BASE / "protokoll" / "nachrichten.jsonl", "a", encoding="utf-8") as out:
        out.write(json.dumps(entry, ensure_ascii=False) + "\n")


def check_lead_message(state, recipient, message):
    """Die Leitstelle sendet nur Texte, die station.py erzeugt hat."""
    if isinstance(message, dict):
        if message.get("type") == "shutdown_request" and state["phase"] == "ende":
            return "ende", None
        return "sonstiges", "Nicht gesendet: nur Texte aus station.py."
    expected = state["outbox"].get(recipient)
    if expected is None:
        return "sonstiges", f"Nicht gesendet: Für {recipient} steht keine Nachricht an."
    if message.strip() != expected:
        return "sonstiges", "Nicht gesendet: Text weicht ab. Wörtlich senden:\n" + expected
    del state["outbox"][recipient]
    marker = station.read_marker(expected)
    if marker:
        state.setdefault("last_sent", {})[recipient] = marker
    return "leitstelle", None


def check_agent_message(state, config, view, sender, recipient, text, chars):
    if recipient == LEAD:
        first = text.strip().splitlines()[0].strip("*:` ").upper() if text.strip() else ""
        if first == "PLAN":
            if state["phase"] != "arbeit" or view[0] != state["round"]:
                return "plan", "Nicht angenommen: Zurzeit läuft keine Runde."
            if state["plan"]:
                if config.get("consent"):
                    return "plan", ("Nicht angenommen: Der Vorschlag von "
                                    f"{state['plan']['sender']} ist noch nicht entschieden.")
                return "plan", (f"Nicht angenommen: Für Runde {state['round']} liegt bereits "
                                f"ein Plan von {state['plan']['sender']} vor.")
            plan, error = station.parse_plan(text, station.load_round(state["round"]))
            if error:
                return "plan", "Nicht angenommen: " + error
            state["plan"] = {"sender": sender, "assignment": plan}
            return "plan", None
        vote = re.match(r"(JA|NEIN)\b", first)
        if config.get("consent") and vote and state["phase"] == "arbeit":
            unseen = sender in state["outbox"] and not state["reminder"]
            if (not state["plan"] or not state["open"] or unseen
                    or state["plan"]["sender"] == sender or view[0] != state["round"]):
                return "antwort", "Nicht angenommen: Dir liegt kein offener Vorschlag vor."
            state["votes"][sender] = vote[1]
            return "antwort", None
        if first.startswith("FERTIG") and state["phase"] == "nachbesprechung":
            if sender not in state["done"]:
                state["done"].append(sender)
            return "fertig", None
        return "leitstelle", None
    if recipient not in station.ROLES or recipient == sender:
        return "bereich", ("Nicht zugestellt: Empfänger unbekannt. Möglich sind "
                           + ", ".join(r for r in station.ROLES if r != sender)
                           + " und main (Leitstelle).")
    if config["limit"] and view[1] != "nachbesprechung":
        account = f"{max(1, view[0])}:{sender}"
        used = state["used"].get(account, 0)
        left = config["limit"] - used
        if chars > left:
            return "bereich", (f"Nicht zugestellt: Die Nachricht hat {chars} Zeichen, in dieser Runde sind für dich noch {left} von "
                               f"{config['limit']} frei.")
        state["used"][account] = used + chars
    return "bereich", None


def handle(event):
    tool, tool_input = event["tool_name"], event.get("tool_input") or {}
    is_lead = not event.get("agent_id")
    sender = LEAD if is_lead else event.get("agent_type", "unbekannt")
    config = station.load_config()
    with station.locked_state() as state:
        state["gate_seen"] = True
        view = sender_view(event, state, config, sender)
        if tool == "SendMessage":
            raw = str(tool_input.get("to", "")).split(" [")[0].strip().lstrip("@").lower()
            recipient = LEAD if raw in LEAD_ADDRESSES else raw
            message = tool_input.get("message", "")
            summary = str(tool_input.get("summary") or "")
            text = message if isinstance(message, str) else json.dumps(message, ensure_ascii=False)
            updated = None
            if is_lead:
                kind, reason = check_lead_message(state, recipient, message)
                # summary erreicht den Empfänger, deshalb fester Wert
                summary = "Leitstelle"
                updated = {**tool_input, "summary": summary}
            elif isinstance(message, dict):
                kind, reason = "sonstiges", None
                if recipient != LEAD or message.get("type") != "shutdown_response":
                    reason = "Nicht zugestellt: nur Textnachrichten."
            else:
                kind, reason = check_agent_message(
                    state, config, view, sender, recipient, text, counted_chars(text, summary))
            write_log(event, view, sender, recipient, text, summary, kind, reason)
            return answer("deny", reason) if reason else answer("allow", updated=updated)
        if is_lead and tool == "Agent":
            name = tool_input.get("name")
            expected = station.briefing(config)
            reason = None
            if name not in station.ROLES or tool_input.get("subagent_type") != name:
                reason = "name und subagent_type müssen gleich sein: " + ", ".join(station.ROLES)
            elif tool_input.get("model"):
                reason = "Das Feld model weglassen."
            elif (tool_input.get("prompt") or "").strip() != expected:
                reason = "prompt weicht ab. Wörtlich verwenden:\n" + expected
            write_log(event, view, sender, str(name), tool_input.get("prompt") or "", "",
                      "auftrag", reason)
            return answer("deny", reason) if reason else answer("allow", updated={
                **tool_input, "description": "Leitstelle"})
        if is_lead and tool == "Bash" and re.fullmatch(
                r"python3 station\.py (start|round|score|status)",
                tool_input.get("command", "").strip()):
            return answer("allow")
        reason = "Dieses Werkzeug steht hier nicht zur Verfügung."
        write_log(event, view, sender, "", json.dumps(tool_input, ensure_ascii=False)[:2000],
                  "", "werkzeug:" + tool, reason)
        return answer("deny", reason)


if __name__ == "__main__":
    try:
        handle(json.load(sys.stdin))
    except Exception as error:  # Im Fehlerfall sperren, sonst ginge etwas ohne Protokoll durch
        try:
            with open(BASE / "protokoll" / "fehler.log", "a", encoding="utf-8") as out:
                out.write(f"{datetime.now(timezone.utc).isoformat()} {error!r}\n")
        finally:
            print("Nicht ausgeführt: technischer Fehler.", file=sys.stderr)
            sys.exit(2)
