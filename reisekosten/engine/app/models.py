"""Strikte Ein- und Ausgabemodelle.

Alle Eingabemodelle sind strikt und verbieten Zusatzfelder. Jedes Feld ist Pflicht:
Was unbekannt ist, muss ausdrücklich als null kommen. So fällt ein vergessener oder
erfundener Schlüssel auf, statt still übergangen zu werden.
"""

import datetime as dt
from decimal import Decimal
from enum import StrEnum
from typing import Annotated, Literal

from pydantic import BaseModel, ConfigDict, Field, WithJsonSchema

Money = Decimal


class StrictModel(BaseModel):
    model_config = ConfigDict(strict=True, extra="forbid", frozen=True)


# --- Eingabe: Reise (aus dem Formular) -------------------------------------------------


class Meal(StrEnum):
    BREAKFAST = "Frühstück"
    LUNCH = "Mittagessen"
    DINNER = "Abendessen"
    NONE = "Keine"


class Transport(StrEnum):
    PRIVATE_CAR = "Privater Pkw"
    PRIVATE_MOTORCYCLE = "Motorrad/Roller (privat)"
    TRAIN = "Bahn"
    PLANE = "Flugzeug"
    COMPANY_CAR = "Dienstwagen"
    RENTAL_CAR = "Mietwagen"
    OTHER = "Sonstiges"


PRIVATE_VEHICLES = {Transport.PRIVATE_CAR, Transport.PRIVATE_MOTORCYCLE}


class LocalMoment(StrictModel):
    """Ortszeit Europe/Berlin; die Zeitzone setzt die Engine."""

    date: dt.date | None
    time: dt.time | None


class DayMeals(StrictModel):
    date: dt.date
    provided: list[Meal]


class Trip(StrictModel):
    traveler: str | None
    email: str | None
    purpose: str | None
    destination: str | None
    country: str | None
    start: LocalMoment
    end: LocalMoment
    overnight: bool | None
    meals: list[DayMeals]
    transport: Transport | None
    kilometers: Annotated[Decimal, Field(max_digits=7, decimal_places=2)] | None


# --- Eingabe: Belege (aus der LLM-Extraktion) ------------------------------------------


class ReceiptExtraction(StrictModel):
    """Angaben, die auf einem einzelnen Beleg stehen."""

    # Dieses Modell ist zugleich das JSON-Schema für das LLM. Einschränkungen, die nicht
    # jeder Anbieter dort annimmt (Länge, Bereich), prüft erst die Engine.

    category: Annotated[
        Literal["travel", "lodging", "incidental", "fuel", "food", "unclear"],
        Field(
            description="travel = Bahn, Flug, Taxi, ÖPNV, Mietwagen; lodging = Hotel; "
            "incidental = Parken, Maut, Gepäck, Telefon; fuel = Tanken/Laden; "
            "food = Restaurant, Lebensmittel; unclear = nicht eindeutig zuzuordnen"
        ),
    ]
    issuer: Annotated[str | None, Field(description="Aussteller des Belegs")]
    recipient: Annotated[
        str | None,
        Field(description="Rechnungsempfänger wörtlich, einschließlich Firma; null, wenn nicht angegeben"),
    ]
    document_date: Annotated[dt.date | None, Field(description="Belegdatum, JJJJ-MM-TT")]
    service_start: Annotated[
        dt.date | None, Field(description="Reise-, Leistungs- oder Anreisetag, JJJJ-MM-TT")
    ]
    service_end: Annotated[
        dt.date | None, Field(description="Ende der Leistung oder Abreisetag, JJJJ-MM-TT")
    ]
    amount: Annotated[
        Annotated[
            Decimal,
            Field(max_digits=9, decimal_places=2),
            WithJsonSchema({"type": "string"}),
        ]
        | None,
        Field(
            description="Bruttogesamtbetrag mit Dezimalpunkt und zwei Nachkommastellen, "
            "z. B. 1234.50; null, wenn unlesbar oder nicht eindeutig"
        ),
    ]
    currency: Annotated[str | None, Field(description="ISO-4217-Code, z. B. EUR")]
    breakfast_included: Annotated[
        bool | None,
        Field(
            description="Nur Hotel: true, wenn der Beleg ein Frühstück ausweist oder einschließt, "
            "sonst false; null, wenn unleserlich"
        ),
    ]


class Receipt(StrictModel):
    id: int
    filename: str
    sha256: Annotated[str, Field(pattern=r"^[0-9a-f]{64}$")]
    duplicate_of: int | None
    text: str | None
    extraction: ReceiptExtraction | None


class CalculationRequest(StrictModel):
    employer: Annotated[
        str | None, Field(description="Name des Arbeitgebers, wie er auf Rechnungen steht")
    ]
    trip: Trip
    receipts: list[Receipt]


class ReportRequest(StrictModel):
    case_id: int
    created_at: dt.datetime
    request: CalculationRequest


# --- Ausgabe ---------------------------------------------------------------------------


class Status(StrEnum):
    OK = "ok"
    QUERY = "rueckfrage"
    REJECTED = "abgelehnt"
    CALCULATED = "berechnet"


class Issue(BaseModel):
    code: str
    field: str
    message: str


class RulesInfo(BaseModel):
    year: int
    version: str
    sha256: str
    source: str


class Reduction(BaseModel):
    meal: Meal
    meal_date: dt.date
    source: str
    amount: Money


class DayResult(BaseModel):
    date: dt.date
    label: str
    absence_minutes: int
    base: Money
    reductions: list[Reduction]
    amount: Money


class MileageResult(BaseModel):
    vehicle: Transport
    kilometers: Decimal
    rate: Money
    amount: Money


class ReceiptGroup(StrEnum):
    TRAVEL = "Fahrt"
    LODGING = "Übernachtung"
    INCIDENTAL = "Nebenkosten"


class ReceiptResult(BaseModel):
    id: int
    filename: str
    sha256: str
    issuer: str | None
    date: dt.date | None
    group: ReceiptGroup | None
    amount: Money | None
    reimbursed: Money
    status: Literal["erstattet", "dublette", "nicht_erstattungsfaehig"]
    note: str | None


class ReceiptTotals(BaseModel):
    travel: Money
    lodging: Money
    incidental: Money


class Calculation(BaseModel):
    rules: list[RulesInfo]
    start: dt.datetime
    end: dt.datetime
    days: list[DayResult]
    per_diem_total: Money
    mileage: MileageResult | None
    receipts: list[ReceiptResult]
    receipt_totals: ReceiptTotals
    total: Money


class ValidationResponse(BaseModel):
    status: Status
    issues: list[Issue]


class CalculationResponse(ValidationResponse):
    calculation: Calculation | None
