"""Hält docs/index.html auf dem Stand des Codes."""

import json
import re

from conftest import ROOT

PAGE = (ROOT / "docs" / "index.html").read_text()


def test_links_exist():
    anchors = set(re.findall(r'\bid="([^"]+)"', PAGE))
    for target in re.findall(r'href="([^"]+)"', PAGE):
        if target.startswith("#"):
            assert target[1:] in anchors, target
        elif not target.startswith("http"):
            assert (ROOT / "docs" / target).exists(), target


def test_all_issue_codes_are_documented():
    code = "".join((ROOT / "engine" / "app" / f).read_text() for f in ("validation.py", "main.py"))
    codes = set(re.findall(r'(?:self\.add\(|code=)\s*"([a-z_]+)"', code))
    assert len(codes) > 10
    assert {c for c in codes if f"<code>{c}</code>" not in PAGE} == set()


def test_all_workflow_nodes_are_documented():
    workflow = json.loads((ROOT / "n8n" / "workflow.json").read_text())
    workflow = workflow[0] if isinstance(workflow, list) else workflow
    assert {n["name"] for n in workflow["nodes"] if n["name"] not in PAGE} == set()
