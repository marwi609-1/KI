"""PDF-Bericht."""

import pytest
from conftest import receipt, three_days


def report_request(request: dict) -> dict:
    return {"case_id": 7, "created_at": "2027-03-12T09:00:00+01:00", "request": request}


def test_report_is_reproducible_pdf(client):
    data = report_request(three_days(receipts=[receipt("hotel", 1), receipt("bahn", 2)]))
    first, second = (client.post("/report", json=data) for _ in range(2))
    assert first.status_code == 200
    assert first.headers["content-type"] == "application/pdf"
    assert first.content.startswith(b"%PDF")
    assert first.content == second.content


def test_no_report_without_valid_calculation(client):
    request = three_days()
    request["trip"]["end"]["time"] = None
    assert client.post("/report", json=report_request(request)).status_code == 409
    assert client.post("/report", json={"case_id": 7}).status_code == 422


@pytest.mark.parametrize("text", ["<b>x</b>" * 200, "日本 \x00\n\r**fett**", "x" * 500])
def test_report_survives_foreign_text(client, text):
    data = report_request(three_days(purpose=text, receipts=[receipt("bahn", issuer=text)]))
    assert client.post("/report", json=data).status_code == 200
