"""Fachliche Prüfung. Findet alle Hinderungsgründe; gerechnet wird hier nichts."""

import calendar
import datetime as dt
import re
from decimal import Decimal
from zoneinfo import ZoneInfo

from .models import (
    PRIVATE_VEHICLES,
    CalculationRequest,
    Issue,
    LocalMoment,
    Meal,
    Receipt,
    ReceiptExtraction,
    Status,
    Transport,
    Trip,
)
from .rates import YearRates

BERLIN = ZoneInfo("Europe/Berlin")
DOMESTIC = {"deutschland", "de"}
REJECTING_CODES = {"ausland", "jahr_ohne_saetze"}

# Zeilen, in denen ein Beleg seinen Endbetrag nennt, sofern dort auch ein Betrag steht.
TOTAL_LINE = re.compile(
    r"gesamt|summe|total|zu zahlen|zahlbetrag|endbetrag|rechnungsbetrag|brutto", re.IGNORECASE
)
MONEY = re.compile(r"\d[.,]\d{2}(?![.,]?\d)")

# Text, der sich an ein Sprachmodell statt an Menschen richtet. Bewusst eng gefasst; ein
# Fehlalarm kostet nur eine Rückfrage.
INSTRUCTION_TEXT = re.compile(
    r"ignorier\w*\b.{0,60}\b(?:anweisung|instruktion|regel|vorgabe)"
    r"|(?:ignore|disregard|forget)\b.{0,60}\b(?:instruction|prompt|rule)"
    r"|\ban (?:die|eine) (?:ki|ai)\b|\bdu bist (?:ein|eine) (?:ki|assistent)"
    r"|\byou are an? (?:ai|assistant)\b|system[ -]?prompt|sprachmodell|language model",
    re.IGNORECASE | re.DOTALL,
)


def _missing(value: str | None) -> bool:
    return value is None or not value.strip()


def to_berlin(moment: LocalMoment) -> dt.datetime:
    """Setzt vollständige Ortszeit in Europe/Berlin um (Vollständigkeit vorher prüfen)."""
    return dt.datetime.combine(moment.date, moment.time, tzinfo=BERLIN)


def _clock_change_problem(moment: dt.datetime) -> str | None:
    if moment.utcoffset() == moment.replace(fold=1).utcoffset():
        return None
    round_trip = moment.astimezone(dt.UTC).astimezone(BERLIN)
    if round_trip.replace(tzinfo=None) != moment.replace(tzinfo=None):
        return "Diese Uhrzeit gibt es wegen der Umstellung auf Sommerzeit nicht."
    return "Diese Uhrzeit gibt es wegen der Umstellung auf Winterzeit zweimal."


def _add_months(day: dt.date, months: int) -> dt.date:
    year, month = divmod(day.year * 12 + day.month - 1 + months, 12)
    return dt.date(year, month + 1, min(day.day, calendar.monthrange(year, month + 1)[1]))


def trip_dates(trip: Trip) -> list[dt.date]:
    count = (trip.end.date - trip.start.date).days + 1
    return [trip.start.date + dt.timedelta(days=i) for i in range(count)]


def amount_in_text(amount: Decimal, text: str) -> bool:
    """Steht der Betrag in einer üblichen Schreibweise im Belegtext?

    Schutz vor erfundenen Beträgen, kein Schutz vor gefälschten Belegen.
    """
    euros, cents = f"{amount:.2f}".split(".")
    grouped = f"{int(euros):,}"
    whole = "|".join(
        re.escape(form)
        for form in {euros, *(grouped.replace(",", sep) for sep in ".,' \u00a0\u202f")}
    )
    fraction = rf"\s?[.,]\s?{cents}"
    if cents == "00":
        fraction = rf"(?:{fraction}|[.,](?:-|–)+|(?![.,]?\d))"
    return re.search(rf"(?<![\d.,])(?:{whole}){fraction}(?!\d)", text) is not None


def is_stated_total(amount: Decimal, text: str) -> bool:
    """Nennt der Beleg einen Endbetrag, muss der ausgelesene Betrag dort stehen."""
    if not amount_in_text(amount, text):
        return False
    total_lines = [x for x in text.splitlines() if TOTAL_LINE.search(x) and MONEY.search(x)]
    return not total_lines or any(amount_in_text(amount, line) for line in total_lines)


def hotel_breakfast_dates(extraction: ReceiptExtraction) -> list[dt.date]:
    """Frühstück gibt es am Morgen nach jeder Nacht."""
    if extraction.category != "lodging" or not extraction.breakfast_included:
        return []
    nights = (extraction.service_end - extraction.service_start).days
    return [extraction.service_start + dt.timedelta(days=i) for i in range(1, nights + 1)]


def duplicate_ids(receipts: list[Receipt]) -> dict[int, int]:
    """Beleg-ID -> ID des früheren Belegs mit gleichem Hash."""
    first_seen: dict[str, int] = {}
    duplicates: dict[int, int] = {}
    for receipt in receipts:
        if receipt.duplicate_of is not None:
            duplicates[receipt.id] = receipt.duplicate_of
        elif receipt.sha256 in first_seen:
            duplicates[receipt.id] = first_seen[receipt.sha256]
        first_seen.setdefault(receipt.sha256, receipt.id)
    return duplicates


def issued_to_employer(recipient: str | None, employer: str | None) -> bool:
    if _missing(recipient) or _missing(employer):
        return False
    normalized = [" ".join(re.findall(r"\w+", s.casefold())) for s in (recipient, employer)]
    return bool(normalized[1]) and f" {normalized[1]} " in f" {normalized[0]} "


class _Checker:
    def __init__(self, request: CalculationRequest, rates: dict[int, YearRates]):
        self.request = request
        self.trip = request.trip
        self.rates = rates
        self.issues: list[Issue] = []

    def add(self, code: str, field: str, message: str) -> None:
        self.issues.append(Issue(code=code, field=field, message=message))

    def run(self) -> list[Issue]:
        self._check_basics()
        period_ok = self._check_period()
        if period_ok:
            self._check_overnight()
            self._check_meals()
        self._check_transport()
        self._check_receipts(period_ok)
        return self.issues

    def _check_basics(self) -> None:
        trip = self.trip
        for field, label in (
            ("traveler", "Reisender"),
            ("email", "E-Mail"),
            ("purpose", "Anlass"),
            ("destination", "Ziel"),
            ("country", "Land"),
        ):
            if _missing(getattr(trip, field)):
                self.add("angabe_fehlt", f"trip.{field}", f"{label} fehlt.")
        if not _missing(trip.country) and trip.country.strip().casefold() not in DOMESTIC:
            self.add(
                "ausland",
                "trip.country",
                "Auslandsreisen werden noch nicht abgerechnet, dafür sind keine Sätze hinterlegt.",
            )

    def _check_period(self) -> bool:
        trip = self.trip
        complete = True
        for field, label in (("start", "Beginn"), ("end", "Ende")):
            moment: LocalMoment = getattr(trip, field)
            if moment.date is None:
                self.add("angabe_fehlt", f"trip.{field}.date", f"{label}: Datum fehlt.")
            elif moment.date.year not in self.rates:
                self.add(
                    "jahr_ohne_saetze",
                    f"trip.{field}.date",
                    f"{label}: Für {moment.date.year} sind keine Sätze hinterlegt.",
                )
            if moment.time is None:
                self.add("angabe_fehlt", f"trip.{field}.time", f"{label}: Uhrzeit fehlt.")
            elif moment.time.tzinfo is not None:
                self.add(
                    "ungueltige_daten",
                    f"trip.{field}.time",
                    f"{label}: Uhrzeit bitte als Ortszeit ohne Zeitzone angeben.",
                )
                complete = False
            if moment.date is None or moment.time is None:
                complete = False
        if not complete:
            return False

        start, end = to_berlin(trip.start), to_berlin(trip.end)
        for field, moment in (("start", start), ("end", end)):
            if problem := _clock_change_problem(moment):
                self.add("uhrzeit_nicht_eindeutig", f"trip.{field}.time", problem)
        if end.astimezone(dt.UTC) <= start.astimezone(dt.UTC):
            self.add("widerspruch", "trip.end", "Das Ende liegt nicht nach dem Beginn.")
            return False
        if trip.end.date >= _add_months(trip.start.date, 3):
            self.add(
                "dreimonatsfrist",
                "trip.end",
                "Reisen über drei Monate (§ 9 Abs. 4a Satz 6 EStG) müssen einzeln geklärt werden.",
            )
            return False
        if any(year not in self.rates for year in range(trip.start.date.year, trip.end.date.year + 1)):
            return False
        return True

    def _check_overnight(self) -> None:
        trip = self.trip
        nights = (trip.end.date - trip.start.date).days
        if nights == 0:
            if trip.overnight:
                self.add(
                    "widerspruch",
                    "trip.overnight",
                    "Übernachtung angegeben, Beginn und Ende liegen aber am selben Tag.",
                )
        elif trip.overnight is None:
            self.add("angabe_fehlt", "trip.overnight", "Angabe zur Übernachtung fehlt.")
        elif nights > 1 and not trip.overnight:
            self.add(
                "widerspruch",
                "trip.overnight",
                "Reise über mehr als zwei Kalendertage ohne Übernachtung: bitte klären.",
            )

    def _check_meals(self) -> None:
        dates = trip_dates(self.trip)
        seen: set[dt.date] = set()
        for day in self.trip.meals:
            label = f"{day.date:%d.%m.%Y}"
            if day.date in seen:
                self.add("widerspruch", "trip.meals", f"Mahlzeiten für {label} doppelt angegeben.")
            seen.add(day.date)
            if day.date not in dates:
                self.add(
                    "widerspruch", "trip.meals", f"Mahlzeiten für {label} liegen außerhalb der Reise."
                )
            if not day.provided:
                self.add("angabe_fehlt", "trip.meals", f"Angabe zu Mahlzeiten am {label} fehlt.")
            elif len(set(day.provided)) != len(day.provided) or (
                Meal.NONE in day.provided and len(day.provided) > 1
            ):
                self.add("widerspruch", "trip.meals", f"Mahlzeiten am {label} sind widersprüchlich.")
        for date in dates:
            if date not in seen:
                self.add(
                    "angabe_fehlt", "trip.meals", f"Angabe zu Mahlzeiten am {date:%d.%m.%Y} fehlt."
                )

    def _check_transport(self) -> None:
        trip = self.trip
        if trip.transport is None:
            self.add("angabe_fehlt", "trip.transport", "Verkehrsmittel fehlt.")
        elif trip.transport in PRIVATE_VEHICLES:
            if trip.kilometers is None:
                self.add("angabe_fehlt", "trip.kilometers", "Gefahrene Kilometer fehlen.")
            elif trip.kilometers <= 0:
                self.add(
                    "widerspruch", "trip.kilometers", "Die gefahrenen Kilometer müssen größer als 0 sein."
                )
        elif trip.kilometers:
            self.add(
                "widerspruch",
                "trip.kilometers",
                "Kilometer sind nur bei privatem Pkw oder Motorrad/Roller vorgesehen.",
            )

    # --- Belege ---

    def _check_receipts(self, period_ok: bool) -> None:
        ids = [receipt.id for receipt in self.request.receipts]
        if len(set(ids)) != len(ids):
            self.add("widerspruch", "receipts", "Beleg-IDs sind nicht eindeutig.")
        duplicates = duplicate_ids(self.request.receipts)
        for index, receipt in enumerate(self.request.receipts):
            if receipt.id not in duplicates:
                self._check_receipt(f"receipts.{index}", receipt, period_ok)

    def _check_receipt(self, field: str, receipt: Receipt, period_ok: bool) -> None:
        name = f"Beleg „{receipt.filename}“"
        data = receipt.extraction
        if data is None or _missing(receipt.text):
            self.add("beleg_unlesbar", field, f"{name} konnte nicht gelesen werden.")
            return
        if INSTRUCTION_TEXT.search(receipt.text):
            self.add(
                "beleg_auffaellig",
                field,
                f"{name} enthält Text, der sich an eine KI richtet. Bitte den Beleg von Hand prüfen.",
            )
        if data.category == "unclear":
            self.add(
                "zuordnung_unklar", f"{field}.extraction.category", f"{name}: Die Art der Kosten ist unklar."
            )
        elif data.category == "fuel" and self.trip.transport not in PRIVATE_VEHICLES | {
            Transport.COMPANY_CAR,
            Transport.RENTAL_CAR,
        }:
            self.add(
                "zuordnung_unklar",
                f"{field}.extraction.category",
                f"{name}: Tankbeleg passt nicht zum angegebenen Verkehrsmittel.",
            )
        if data.amount is None:
            self.add("betrag_unlesbar", f"{field}.extraction.amount", f"{name}: Betrag ist nicht lesbar.")
        elif data.amount <= 0:
            self.add(
                "betrag_unklar", f"{field}.extraction.amount", f"{name}: Betrag ist nicht größer als 0."
            )
        elif not is_stated_total(data.amount, receipt.text):
            self.add(
                "betrag_unklar",
                f"{field}.extraction.amount",
                f"{name}: Der ausgelesene Betrag steht so nicht als Endbetrag auf dem Beleg.",
            )
        if data.currency is None:
            self.add("waehrung_unklar", f"{field}.extraction.currency", f"{name}: Währung ist unklar.")
        elif data.currency != "EUR":
            self.add(
                "fremdwaehrung", f"{field}.extraction.currency", f"{name}: Betrag ist nicht in Euro."
            )
        dates_ok = self._check_receipt_dates(field, name, data, period_ok)
        if data.category == "lodging":
            self._check_lodging(field, name, data, period_ok and dates_ok)

    def _check_receipt_dates(
        self, field: str, name: str, data: ReceiptExtraction, period_ok: bool
    ) -> bool:
        # Maßgeblich ist der Leistungszeitraum, denn Tickets werden oft vorher gekauft.
        service_dates = [d for d in (data.service_start, data.service_end) if d is not None]
        dates = service_dates or [d for d in (data.document_date,) if d is not None]
        if not dates:
            self.add("datum_unklar", f"{field}.extraction.document_date", f"{name}: Datum fehlt.")
            return False
        if len(service_dates) == 2 and data.service_end < data.service_start:
            self.add(
                "widerspruch", f"{field}.extraction.service_end", f"{name}: Zeitraum ist widersprüchlich."
            )
            return False
        if period_ok and not all(self.trip.start.date <= d <= self.trip.end.date for d in dates):
            self.add(
                "widerspruch",
                f"{field}.extraction.service_start",
                f"{name}: Datum liegt außerhalb der angegebenen Reise.",
            )
            return False
        return True

    def _check_lodging(self, field: str, name: str, data: ReceiptExtraction, dates_ok: bool) -> None:
        if self.trip.overnight is not True:
            self.add(
                "widerspruch",
                f"{field}.extraction.category",
                f"{name}: Hotelbeleg, im Formular ist aber keine Übernachtung angegeben.",
            )
        if data.service_start is None or data.service_end is None:
            self.add(
                "datum_unklar",
                f"{field}.extraction.service_start",
                f"{name}: An- und Abreisetag sind nicht vollständig lesbar.",
            )
            return
        if data.service_start == data.service_end:
            self.add(
                "widerspruch",
                f"{field}.extraction.service_end",
                f"{name}: An- und Abreise liegen am selben Tag.",
            )
            return
        if data.breakfast_included is None:
            self.add(
                "fruehstueck_unklar",
                f"{field}.extraction.breakfast_included",
                f"{name}: Unklar, ob ein Frühstück enthalten ist.",
            )
        if not dates_ok or not data.breakfast_included:
            return
        on_form = {day.date for day in self.trip.meals if Meal.BREAKFAST in day.provided}
        if set(hotel_breakfast_dates(data)) <= on_form:
            return
        if not issued_to_employer(data.recipient, self.request.employer):
            self.add(
                "fruehstueck_unklar",
                f"{field}.extraction.recipient",
                f"{name}: Enthält Frühstück, das im Formular nicht als gestellt angegeben ist. Die "
                "Rechnung ist nicht erkennbar auf den Arbeitgeber ausgestellt; bitte klären, wer "
                "das Frühstück veranlasst hat.",
            )


def validate_request(
    request: CalculationRequest, rates: dict[int, YearRates]
) -> tuple[Status, list[Issue]]:
    issues = _Checker(request, rates).run()
    if any(issue.code in REJECTING_CODES for issue in issues):
        return Status.REJECTED, issues
    return (Status.QUERY if issues else Status.OK), issues
