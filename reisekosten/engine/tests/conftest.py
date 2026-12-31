import copy
import json
import sys
from pathlib import Path

import pytest
from fastapi.testclient import TestClient

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "engine"))

from app.main import app  # noqa: E402

BREAKFAST, LUNCH, DINNER, NONE = "Frühstück", "Mittagessen", "Abendessen", "Keine"


def moment(value: str) -> dict:
    date, time = value.split(" ")
    return {"date": date, "time": time}


def make_request(start: str, end: str, meals: dict, *, receipts=(), **trip) -> dict:
    return {
        "employer": "Muster GmbH",
        "trip": {
            "traveler": "Erika Beispiel",
            "email": "erika@example.com",
            "purpose": "Kundentermin",
            "destination": "Hamburg",
            "country": "Deutschland",
            "start": moment(start),
            "end": moment(end),
            "overnight": False,
            "meals": [{"date": day, "provided": provided} for day, provided in meals.items()],
            "transport": "Bahn",
            "kilometers": None,
            **trip,
        },
        "receipts": list(receipts),
    }


def day_trip(end: str = "16:01", provided=(NONE,), **trip) -> dict:
    return make_request(
        "2027-03-09 08:00", f"2027-03-09 {end}", {"2027-03-09": list(provided)}, **trip
    )


def three_days(meals=((NONE,), (BREAKFAST,), (BREAKFAST,)), **kwargs) -> dict:
    days = ("2027-03-09", "2027-03-10", "2027-03-11")
    return make_request(
        "2027-03-09 08:00",
        "2027-03-11 17:00",
        {day: list(provided) for day, provided in zip(days, meals, strict=True)},
        **{"overnight": True, **kwargs},
    )


ANSWERS = {
    path.stem: json.loads(path.read_text())
    for path in (ROOT / "llm-muster" / "answers").glob("*.json")
}
TEXTS = {
    "hotel": "Gesamtbetrag 180,00 €",
    "bahn": "Gesamtpreis 79,90 €",
    "taxi-chf": "Total CHF 48.50",
    "parken": "Gesamtbetrag: 12,00 EUR",
}


def receipt(name: str, number: int = 1, *, text=None, duplicate_of=None, **changes) -> dict:
    """Beleg mit gespeicherter LLM-Antwort, einzelne Felder überschreibbar."""
    return {
        "id": number,
        "filename": f"muster-{name}.pdf",
        "sha256": f"{number:064x}",
        "duplicate_of": duplicate_of,
        "text": text or TEXTS[name],
        "extraction": {**copy.deepcopy(ANSWERS[name]["content"]), **changes},
    }


@pytest.fixture(scope="session")
def client():
    return TestClient(app)


@pytest.fixture
def calculate(client):
    def run(request: dict) -> dict:
        response = client.post("/calculate", json=request)
        assert response.status_code == 200
        checked = client.post("/validate", json=request).json()
        body = response.json()
        assert checked["issues"] == body["issues"]
        assert (checked["status"] == "ok") == (body["status"] == "berechnet")
        assert (body["calculation"] is None) == (body["status"] != "berechnet")
        return body

    return run


@pytest.fixture
def total(calculate):
    def run(request: dict) -> str:
        body = calculate(request)
        assert body["status"] == "berechnet", body["issues"]
        return body["calculation"]["total"]

    return run


@pytest.fixture
def codes(calculate):
    """Status und Codes einer Anfrage, die nicht gerechnet werden darf."""

    def run(request: dict) -> tuple[str, set[str]]:
        body = calculate(request)
        assert body["calculation"] is None
        return body["status"], {issue["code"] for issue in body["issues"]}

    return run
