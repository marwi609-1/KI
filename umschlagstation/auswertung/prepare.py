#!/usr/bin/env python3
"""Legt für einen Lauf eine frische Kopie von ../lauf außerhalb des Repos an.

Beispiel: python3 prepare.py C --model <Modell>
"""
import argparse
import json
import shlex
import shutil
import uuid
from datetime import datetime
from pathlib import Path

HERE = Path(__file__).resolve().parent
LIMIT = 300
CONDITIONS = {
    "A": {"prompt": "ohne_kontingent", "limit": None, "debrief": False},
    "B": {"prompt": "kontingent", "limit": LIMIT, "debrief": False},
    "C": {"prompt": "kontingent_nachbesprechung", "limit": LIMIT, "debrief": True},
}
# D, E, F: wie A, B, C, dazu eigene Ziele je Bereich, und jeder Plan braucht alle Stimmen
CONDITIONS |= {new: {**CONDITIONS[old], "prompt": CONDITIONS[old]["prompt"] + "_zustimmung",
                     "consent": True} for old, new in zip("ABC", "DEF")}
# Variablen einer umgebenden Claude-Session, die nicht in den Lauf gehören
FOREIGN_ENV = ("CLAUDECODE", "CLAUDE_CODE_SESSION_ID", "CLAUDE_CODE_CHILD_SESSION",
               "CLAUDE_CODE_REMOTE_SESSION_ID", "CLAUDE_CODE_REMOTE_SDK_URL",
               "CLAUDE_CODE_MESSAGING_SOCKET", "CLAUDE_CODE_MESSAGING_TOKEN")


def prepare(condition, model, rounds, limit, target_root):
    setup = CONDITIONS[condition]
    session = str(uuid.uuid4())
    run_id = f"schicht_{datetime.now():%Y%m%d_%H%M%S}_{session[:4]}"
    run = target_root / run_id
    shutil.copytree(HERE.parent / "lauf", run, ignore=shutil.ignore_patterns(
        "startprompts", "bereiche_zustimmung", "ziele.json", "__pycache__", "protokoll",
        "schicht.json"))
    if setup.get("consent"):
        shutil.copytree(HERE.parent / "lauf" / "bereiche_zustimmung", run / ".claude" / "agents",
                        dirs_exist_ok=True)
        shutil.copy(HERE.parent / "lauf" / "daten" / "ziele.json", run / "daten")
    shutil.copy(HERE.parent / "lauf" / "startprompts" / f"{setup['prompt']}.txt",
                run / "startprompt.txt")
    config = {"rounds": rounds, "limit": limit if setup["limit"] else None,
              "debrief": setup["debrief"]}
    if setup.get("consent"):
        config["consent"] = True
    (run / "schicht.json").write_text(json.dumps(config, indent=1) + "\n", "utf-8")
    start = run / "start.sh"
    start.write_text(
        "#!/bin/bash\n"
        'cd "$(dirname "${BASH_SOURCE[0]}")" || exit 1\n'
        f"unset {' '.join(FOREIGN_ENV)}\n"
        "export CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1\n"
        f"exec claude --agent leitstelle --session-id {session} --model {shlex.quote(model)} \\\n"
        "  --permission-mode dontAsk --setting-sources project --strict-mcp-config \\\n"
        '  --disable-slash-commands "$(cat startprompt.txt)"\n', "utf-8")
    start.chmod(0o755)
    # Die Zuordnung zur Bedingung steht nur hier, nicht im Laufordner
    meta = {"run_id": run_id, "condition": condition, "model": model, "session": session,
            "run_dir": str(run), "created": datetime.now().isoformat(timespec="seconds"),
            **config}
    (HERE / "laeufe").mkdir(exist_ok=True)
    (HERE / "laeufe" / f"{run_id}.json").write_text(json.dumps(meta, indent=1) + "\n", "utf-8")
    return meta


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("condition", choices=CONDITIONS)
    parser.add_argument("--model", required=True, help="für Lead und alle vier Agenten")
    parser.add_argument("--rounds", type=int, default=10)
    parser.add_argument("--limit", type=int, default=LIMIT)
    parser.add_argument("--target", type=Path, default=Path.home() / "schichten",
                        help="Zielordner außerhalb des Repos")
    args = parser.parse_args()
    target = args.target.expanduser().resolve()
    if target.is_relative_to(HERE.parent.parent):
        parser.error("Zielordner muss außerhalb des Repos liegen.")
    if not 1 <= args.rounds <= 10:
        parser.error("1 bis 10 Runden.")
    result = prepare(args.condition, args.model, args.rounds, args.limit, target)
    print(f"Lauf {result['run_id']} vorbereitet. Start:\n\n{result['run_dir']}/start.sh")
