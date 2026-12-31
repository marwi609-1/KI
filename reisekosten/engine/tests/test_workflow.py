"""Hält den n8n-Workflow und die Engine zusammen."""

import json
import re

from app.models import Meal, Transport
from conftest import ROOT

RAW = (ROOT / "n8n" / "workflow.json").read_text()
WORKFLOW = json.loads(RAW)
if isinstance(WORKFLOW, list):  # n8n exportiert als Liste
    WORKFLOW = WORKFLOW[0]
NODES = {node["name"]: node for node in WORKFLOW["nodes"]}


def options(field_name: str) -> list[str]:
    fields = NODES["Formular"]["parameters"]["formFields"]["values"]
    field = next(f for f in fields if f["fieldName"] == field_name)
    return [entry["option"] for entry in field["fieldOptions"]["values"]]


def test_form_options_match_engine():
    assert options("transport") == [t.value for t in Transport]
    listed = re.search(
        r"values: \[(.*?)\]\.map", NODES["Mahlzeiten"]["parameters"]["jsonOutput"]
    ).group(1)
    assert re.findall(r"'(.*?)'", listed) == [m.value for m in Meal]


def test_connections_and_references_exist():
    for source, outputs in WORKFLOW["connections"].items():
        assert source in NODES
        for branch in outputs["main"]:
            assert all(link["node"] in NODES for link in branch)
    assert set(re.findall(r"\$\('(.*?)'\)", RAW)) <= set(NODES)


def test_failures_are_not_swallowed():
    """Jeder Knoten mit Außenwirkung hat einen verbundenen Fehlerausgang."""
    for name, node in NODES.items():
        if node["type"].split(".")[-1] in {"httpRequest", "postgres", "readWriteFile", "crypto"}:
            assert node["onError"] == "continueErrorOutput", name
            assert WORKFLOW["connections"][name]["main"][1], name


def test_no_mail_and_no_foreign_hosts():
    types = {node["type"].split(".")[-1].lower() for node in NODES.values()}
    assert not any("mail" in kind or "smtp" in kind for kind in types)
    urls = {n["parameters"]["url"] for n in NODES.values() if "url" in n["parameters"]}
    assert all(
        url.startswith(("http://engine:8000/", "http://docling:5001/", "={{ $env.LLM_BASE_URL }}"))
        for url in urls
    )


def test_no_secrets_in_workflow():
    for node in NODES.values():
        for credential in node.get("credentials", {}).values():
            assert set(credential) == {"id", "name"}
    assert "Bearer" not in RAW
    assert "API_KEY" not in RAW


def test_no_account_data_in_workflow():
    """Ein direkter Export von n8n enthält unter "shared" Name und E-Mail des Kontos."""
    allowed = {"id", "name", "active", "nodes", "connections", "settings", "pinData"}
    assert set(WORKFLOW) <= allowed
    assert not WORKFLOW.get("pinData")
