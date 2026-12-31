"""Übernimmt den Workflow aus der n8n-Oberfläche nach n8n/workflow.json.

Aufruf bei laufendem Stack: python3 scripts/export_workflow.py
Der Export von n8n enthält Name und E-Mail-Adresse des n8n-Kontos und angeheftete Testdaten.
Übernommen wird deshalb nur, was der Workflow zum Laufen braucht.
"""

import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = ROOT / "n8n" / "workflow.json"
KEEP = ("id", "name", "active", "nodes", "connections", "settings")
EXPORT = "n8n export:workflow --id=reisekostenEingang --output=/tmp/w.json >&2 && cat /tmp/w.json"


def main() -> None:
    result = subprocess.run(
        ["docker", "compose", "exec", "-T", "n8n", "sh", "-c", EXPORT],
        cwd=ROOT, check=True, stdout=subprocess.PIPE,
    )
    exported = json.loads(result.stdout)
    workflow = exported[0] if isinstance(exported, list) else exported
    clean = {key: workflow[key] for key in KEEP} | {"pinData": {}}
    TARGET.write_text(json.dumps(clean, ensure_ascii=False, indent=2) + "\n")
    print(f"{TARGET.relative_to(ROOT)} geschrieben, Unterschiede mit git diff ansehen")


if __name__ == "__main__":
    main()
