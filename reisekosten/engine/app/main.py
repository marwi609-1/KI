"""HTTP-Schnittstelle der Regel-Engine."""

import json
from pathlib import Path
from typing import TypeVar

from fastapi import FastAPI, HTTPException, Request, Response
from fastapi.openapi.utils import get_openapi
from pydantic import BaseModel, ValidationError
from pydantic.json_schema import models_json_schema

from .calculation import calculate
from .models import (
    CalculationRequest,
    CalculationResponse,
    Issue,
    ReportRequest,
    Status,
    ValidationResponse,
)
from .rates import load_rates
from .report import render_report
from .validation import validate_request

SCHEMA_PATH = Path(__file__).resolve().parent.parent / "schema" / "receipt_extraction.schema.json"
RATES = load_rates()
RECEIPT_SCHEMA = json.loads(SCHEMA_PATH.read_text())

app = FastAPI(title="Reisekosten-Engine", version="1.0.0")
REF_TEMPLATE = "#/components/schemas/{model}"
ModelT = TypeVar("ModelT", bound=BaseModel)


def _body(model: type[BaseModel]) -> dict:
    """Beschreibt den Body für /docs; gelesen wird er in _parse."""
    schema = {"$ref": REF_TEMPLATE.format(model=model.__name__)}
    return {"requestBody": {"required": True, "content": {"application/json": {"schema": schema}}}}


def _openapi() -> dict:
    """Ergänzt die Eingabemodelle, die FastAPI wegen _parse nicht selbst kennt."""
    if app.openapi_schema is None:
        document = get_openapi(title=app.title, version=app.version, routes=app.routes)
        _, inputs = models_json_schema(
            [(CalculationRequest, "validation"), (ReportRequest, "validation")],
            ref_template=REF_TEMPLATE,
        )
        # Antwortmodelle von FastAPI behalten Vorrang vor gleichnamigen Teilmodellen.
        schemas = document["components"]["schemas"]
        document["components"]["schemas"] = inputs["$defs"] | schemas
        app.openapi_schema = document
    return app.openapi_schema


app.openapi = _openapi


class PDFResponse(Response):
    media_type = "application/pdf"


async def _parse(request: Request, model: type[ModelT]) -> tuple[ModelT | None, list[Issue]]:
    """Liest den Body direkt mit Pydantic.

    FastAPI würde erst nach Python-Objekten wandeln (Zahlen zu float) und danach
    prüfen; der strikte Modus lehnt dann Datumsangaben ab.
    """
    try:
        return model.model_validate_json(await request.body()), []
    except ValidationError as error:
        return None, [_to_issue(detail) for detail in error.errors(include_url=False)]


FIELD_LABELS = {
    "trip.traveler": "Reisender",
    "trip.email": "E-Mail",
    "trip.purpose": "Anlass",
    "trip.destination": "Ziel",
    "trip.country": "Land",
    "trip.start.date": "Beginn: Datum",
    "trip.start.time": "Beginn: Uhrzeit (Format 08:00)",
    "trip.end.date": "Ende: Datum",
    "trip.end.time": "Ende: Uhrzeit (Format 08:00)",
    "trip.overnight": "Übernachtung",
    "trip.transport": "Verkehrsmittel",
    "trip.kilometers": "Gefahrene Kilometer",
}


def _label(field: str) -> str:
    match field.split("."):
        case ["receipts", index, "extraction", name, *_]:
            return f"{int(index) + 1}. Beleg, ausgelesenes Feld {name}"
        case ["receipts", index, *_] if index.isdigit():
            return f"{int(index) + 1}. Beleg"
    return FIELD_LABELS.get(field, field)


def _to_issue(detail: dict) -> Issue:
    # Eingabewerte bewusst nicht wiederholen: Sie können aus Belegen stammen.
    field = ".".join(str(part) for part in detail["loc"])[:200] or "body"
    messages = {
        "missing": "Pflichtfeld fehlt",
        "extra_forbidden": "Unbekanntes Zusatzfeld",
        "json_invalid": "Kein gültiges JSON",
    }
    message = messages.get(detail["type"], "Ungültiger Wert")
    return Issue(code="ungueltige_daten", field=field, message=f"{message}: {_label(field)}")


@app.get("/health")
def health() -> dict:
    return {"status": "ok", "years": sorted(RATES)}


@app.get("/schema/receipt")
def receipt_schema() -> dict:
    """Das feste JSON-Schema für die LLM-Extraktion."""
    return RECEIPT_SCHEMA


@app.post("/validate", openapi_extra=_body(CalculationRequest))
async def validate_endpoint(request: Request) -> ValidationResponse:
    data, issues = await _parse(request, CalculationRequest)
    if data is None:
        return ValidationResponse(status=Status.QUERY, issues=issues)
    status, issues = validate_request(data, RATES)
    return ValidationResponse(status=status, issues=issues)


@app.post("/calculate", openapi_extra=_body(CalculationRequest))
async def calculate_endpoint(request: Request) -> CalculationResponse:
    """Prüft immer selbst; ohne bestandene Prüfung gibt es keinen Betrag."""
    data, issues = await _parse(request, CalculationRequest)
    if data is None:
        return CalculationResponse(status=Status.QUERY, issues=issues, calculation=None)
    status, issues = validate_request(data, RATES)
    if status is not Status.OK:
        return CalculationResponse(status=status, issues=issues, calculation=None)
    return CalculationResponse(
        status=Status.CALCULATED, issues=[], calculation=calculate(data, RATES)
    )


@app.post(
    "/report",
    openapi_extra=_body(ReportRequest),
    response_class=PDFResponse,
    responses={
        409: {"description": "Rückfrage oder Ablehnung, deshalb kein Bericht"},
        422: {"description": "Ungültige Daten"},
    },
)
async def report_endpoint(request: Request) -> PDFResponse:
    """Rechnet neu und gibt den Bericht als PDF zurück."""
    data, issues = await _parse(request, ReportRequest)
    if data is None:
        raise HTTPException(422, [issue.model_dump() for issue in issues])
    status, issues = validate_request(data.request, RATES)
    if status is not Status.OK:
        raise HTTPException(409, {"status": status, "issues": [i.model_dump() for i in issues]})
    pdf = render_report(data, calculate(data.request, RATES))
    return PDFResponse(pdf)
