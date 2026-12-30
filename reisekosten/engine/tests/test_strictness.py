"""Ungültige Daten: nie rechnen, nie HTTP-Fehler, immer „rueckfrage“."""

import json

import pytest
from app.main import RECEIPT_SCHEMA
from app.models import ReceiptExtraction
from conftest import ANSWERS, day_trip, receipt, three_days


def leaves(node, path=()):
    """Alle Pfade zu Schlüsseln in verschachtelten Objekten."""
    if isinstance(node, dict):
        for key, value in node.items():
            yield (*path, key)
            yield from leaves(value, (*path, key))
    elif isinstance(node, list):
        for index, value in enumerate(node):
            yield from leaves(value, (*path, index))


def objects(node, path=()):
    if isinstance(node, dict):
        yield path
        for key, value in node.items():
            yield from objects(value, (*path, key))
    elif isinstance(node, list):
        for index, value in enumerate(node):
            yield from objects(value, (*path, index))


def resolve(node, path):
    for part in path:
        node = node[part]
    return node


def full_request() -> dict:
    return three_days(receipts=[receipt("hotel")])


@pytest.mark.parametrize("path", list(leaves(full_request())), ids=lambda p: ".".join(map(str, p)))
def test_every_key_is_required(codes, path):
    request = full_request()
    del resolve(request, path[:-1])[path[-1]]
    assert codes(request) == ("rueckfrage", {"ungueltige_daten"})


@pytest.mark.parametrize("path", list(objects(full_request())), ids=lambda p: ".".join(map(str, p)))
def test_extra_fields_are_forbidden(codes, path):
    request = full_request()
    resolve(request, path)["erfunden"] = "x"
    assert codes(request) == ("rueckfrage", {"ungueltige_daten"})


@pytest.mark.parametrize(
    ("path", "value"),
    [
        (("trip", "overnight"), "true"),
        (("trip", "overnight"), 1),
        (("trip", "start", "date"), "09.03.2027"),
        (("trip", "start", "date"), 1),
        (("trip", "start", "time"), "8 Uhr"),
        (("trip", "start", "time"), 800),
        (("trip", "transport"), "Auto"),
        (("trip", "kilometers"), "viel"),
        (("trip", "purpose"), 5),
        (("trip", "meals"), None),
        (("trip", "meals", 0, "provided"), ["Snack"]),
        (("receipts", 0, "id"), "1"),
        (("receipts", 0, "sha256"), "abc"),
        (("receipts", 0, "extraction"), "Der Beleg ist über 180 Euro."),
        (("receipts", 0, "extraction", "amount"), "180,00"),
        (("receipts", 0, "extraction", "amount"), "1.234.50"),
        (("receipts", 0, "extraction", "amount"), "180.001"),
        (("receipts", 0, "extraction", "amount"), "NaN"),
        (("receipts", 0, "extraction", "amount"), "Infinity"),
        (("receipts", 0, "extraction", "category"), "hotel"),
        (("receipts", 0, "extraction", "breakfast_included"), "ja"),
    ],
)
def test_wrong_types_lead_to_query(codes, path, value):
    request = full_request()
    resolve(request, path[:-1])[path[-1]] = value
    assert codes(request) == ("rueckfrage", {"ungueltige_daten"})


def test_time_with_offset_leads_to_query(codes):
    request = day_trip()
    request["trip"]["start"]["time"] = "08:00Z"
    assert codes(request) == ("rueckfrage", {"ungueltige_daten"})


@pytest.mark.parametrize("body", [b"", b"{", b"[]", b"null", b"\xff\xfe"])
@pytest.mark.parametrize("path", ["/validate", "/calculate"])
def test_broken_body(client, path, body):
    response = client.post(path, content=body)
    assert response.status_code == 200
    assert response.json()["status"] == "rueckfrage"


def test_error_does_not_repeat_input(client):
    request = day_trip()
    request["trip"]["overnight"] = "<script>geheim</script>"
    assert "geheim" not in client.post("/validate", json=request).text


def test_decimals_are_exact(client):
    """Zahlen im JSON dürfen nicht über Gleitkomma verfälscht werden."""
    request = three_days(receipts=[receipt("bahn", text="Betrag 1234567.89 EUR")])
    raw = json.dumps(request).replace('"79.90"', "1234567.89")
    result = client.post("/calculate", content=raw).json()["calculation"]
    assert result["receipts"][0]["amount"] == "1234567.89"


def test_committed_schema_matches_model(client):
    assert ReceiptExtraction.model_json_schema() == RECEIPT_SCHEMA
    assert client.get("/schema/receipt").json() == RECEIPT_SCHEMA
    assert RECEIPT_SCHEMA["additionalProperties"] is False
    assert set(RECEIPT_SCHEMA["required"]) == set(RECEIPT_SCHEMA["properties"])


@pytest.mark.parametrize("name", ANSWERS)
def test_stored_answers_match_model(name):
    ReceiptExtraction.model_validate_json(json.dumps(ANSWERS[name]["content"]))




def test_messages_name_the_form_field(client):
    request = day_trip(receipts=[receipt("bahn", amount="")])
    request["trip"]["start"]["time"] = "8 Uhr"
    messages = [i["message"] for i in client.post("/validate", json=request).json()["issues"]]
    assert messages == [
        "Ungültiger Wert: Beginn: Uhrzeit (Format 08:00)",
        "Ungültiger Wert: 1. Beleg, ausgelesenes Feld amount",
    ]
