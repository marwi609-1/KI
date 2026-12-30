"""Rechenregeln. Setzt eine Anfrage voraus, die validate_request ohne Befund bestanden hat."""

import datetime as dt
from decimal import ROUND_HALF_UP, Decimal

from .models import (
    PRIVATE_VEHICLES,
    Calculation,
    CalculationRequest,
    DayResult,
    Meal,
    MileageResult,
    ReceiptGroup,
    ReceiptResult,
    ReceiptTotals,
    Reduction,
    RulesInfo,
    Transport,
)
from .rates import YearRates
from .validation import (
    BERLIN,
    duplicate_ids,
    hotel_breakfast_dates,
    to_berlin,
    trip_dates,
)

ZERO = Decimal("0.00")
CENT = Decimal("0.01")
MEAL_ORDER = (Meal.BREAKFAST, Meal.LUNCH, Meal.DINNER)


def _elapsed(start: dt.datetime, end: dt.datetime) -> dt.timedelta:
    """Tatsächlich vergangene Zeit, auch über die Zeitumstellung hinweg."""
    return end.astimezone(dt.UTC) - start.astimezone(dt.UTC)


def _absence_by_day(start: dt.datetime, end: dt.datetime, dates: list[dt.date]):
    absences = {}
    for date in dates:
        midnight = dt.datetime.combine(date, dt.time(), tzinfo=BERLIN)
        next_midnight = dt.datetime.combine(date + dt.timedelta(days=1), dt.time(), tzinfo=BERLIN)
        day_start = start if date == start.date() else midnight
        day_end = end if date == end.date() else next_midnight
        absences[date] = _elapsed(day_start, day_end)
    return absences


def _provided_meals(
    request: CalculationRequest, duplicates: dict[int, int]
) -> dict[tuple[dt.date, Meal], str]:
    """(Tag, Mahlzeit) -> Herkunft. Jede Mahlzeit zählt nur einmal."""
    provided: dict[tuple[dt.date, Meal], str] = {}
    for day in request.trip.meals:
        for meal in day.provided:
            if meal is not Meal.NONE:
                provided[(day.date, meal)] = "Formular"
    for receipt in request.receipts:
        if receipt.id not in duplicates:
            for date in hotel_breakfast_dates(receipt.extraction):
                provided.setdefault((date, Meal.BREAKFAST), f"Hotelrechnung, Beleg {receipt.id}")
    return provided


def _reductions(
    dates: list[dt.date], provided: dict[tuple[dt.date, Meal], str], rates: YearRates
) -> list[Reduction]:
    amounts = {
        Meal.BREAKFAST: rates.meal_reduction.breakfast,
        Meal.LUNCH: rates.meal_reduction.lunch,
        Meal.DINNER: rates.meal_reduction.dinner,
    }
    return [
        Reduction(meal=meal, meal_date=date, source=provided[(date, meal)], amount=amounts[meal])
        for date in dates
        for meal in MEAL_ORDER
        if (date, meal) in provided
    ]


def _calculate_days(
    request: CalculationRequest, rates: dict[int, YearRates], duplicates: dict[int, int]
) -> list[DayResult]:
    trip = request.trip
    start, end = to_berlin(trip.start), to_berlin(trip.end)
    dates = trip_dates(trip)
    absences = _absence_by_day(start, end, dates)
    provided = _provided_meals(request, duplicates)
    # Ohne Übernachtung gibt es höchstens eine Pauschale, für den Tag mit der längeren
    # Abwesenheit. Bei Gleichstand der erste Tag; der Betrag hängt davon nicht ab.
    main_day = max(dates, key=lambda d: absences[d])

    results = []
    for date in dates:
        year_rates = rates[date.year]
        partial, full = year_rates.per_diem.partial_day, year_rates.per_diem.full_day
        threshold = dt.timedelta(hours=year_rates.per_diem.threshold_hours)
        meal_dates = [date]
        if len(dates) == 1 or not trip.overnight:
            long_enough = _elapsed(start, end) > threshold
            hours = f"{year_rates.per_diem.threshold_hours} h"
            if len(dates) == 1:
                label = f"Eintägig, {'mehr als' if long_enough else 'höchstens'} {hours}"
                base = partial if long_enough else ZERO
            elif not long_enough:
                label, base = f"Über Nacht ohne Übernachtung, zusammen höchstens {hours}", ZERO
            elif date == main_day:
                label = f"Über Nacht ohne Übernachtung, zusammen mehr als {hours}"
                base = partial
                # BMF 25.11.2020, Beispiel 49: Auch die am anderen Kalendertag gestellte
                # Mahlzeit kürzt die eine Pauschale.
                meal_dates = dates
            else:
                label, base = "Pauschale beim Tag mit der längeren Abwesenheit", ZERO
        elif date == dates[0]:
            label, base = "Anreisetag", partial
        elif date == dates[-1]:
            label, base = "Abreisetag", partial
        else:
            label, base = "Voller Tag", full

        # Ohne Pauschale gibt es nichts zu kürzen.
        reductions = _reductions(meal_dates, provided, year_rates) if base else []
        results.append(
            DayResult(
                date=date,
                label=label,
                absence_minutes=int(absences[date].total_seconds() // 60),
                base=base,
                reductions=reductions,
                amount=max(ZERO, base - sum((r.amount for r in reductions), ZERO)),
            )
        )
    return results


def _calculate_mileage(
    request: CalculationRequest, rates: dict[int, YearRates]
) -> MileageResult | None:
    trip = request.trip
    if trip.transport not in PRIVATE_VEHICLES:
        return None
    # Die Kilometer liegen nur als Gesamtzahl vor, deshalb gilt der Satz des Beginnjahrs.
    mileage = rates[trip.start.date.year].mileage
    rate = mileage.car if trip.transport is Transport.PRIVATE_CAR else mileage.motorcycle
    return MileageResult(
        vehicle=trip.transport,
        kilometers=trip.kilometers,
        rate=rate,
        amount=(trip.kilometers * rate).quantize(CENT, ROUND_HALF_UP),
    )


def _assess_receipts(
    request: CalculationRequest, duplicates: dict[int, int]
) -> list[ReceiptResult]:
    groups = {
        "travel": ReceiptGroup.TRAVEL,
        "lodging": ReceiptGroup.LODGING,
        "incidental": ReceiptGroup.INCIDENTAL,
        "fuel": ReceiptGroup.TRAVEL,
    }
    results = []
    for receipt in request.receipts:
        data = receipt.extraction
        group = groups.get(data.category) if data else None
        status, note = "erstattet", None
        if receipt.id in duplicates:
            status = "dublette"
            note = f"Gleiche Datei wie Beleg {duplicates[receipt.id]}"
        elif data.category == "food":
            status, note = "nicht_erstattungsfaehig", "Mit der Verpflegungspauschale abgegolten"
        elif data.category == "fuel" and request.trip.transport in PRIVATE_VEHICLES:
            status, note = "nicht_erstattungsfaehig", "Mit der Kilometerpauschale abgegolten"
        elif hotel_breakfast_dates(data):
            note = "Mit Frühstück, Tagespauschale gekürzt"
        amount = data.amount.quantize(CENT) if data and data.amount is not None else None
        results.append(
            ReceiptResult(
                id=receipt.id,
                filename=receipt.filename,
                sha256=receipt.sha256,
                issuer=data.issuer if data else None,
                date=(data.service_start or data.document_date) if data else None,
                group=group,
                amount=amount,
                reimbursed=amount if status == "erstattet" else ZERO,
                status=status,
                note=note,
            )
        )
    return results


def calculate(request: CalculationRequest, rates: dict[int, YearRates]) -> Calculation:
    duplicates = duplicate_ids(request.receipts)
    days = _calculate_days(request, rates, duplicates)
    mileage = _calculate_mileage(request, rates)
    receipts = _assess_receipts(request, duplicates)
    totals = {
        group: sum((r.reimbursed for r in receipts if r.group is group), ZERO)
        for group in ReceiptGroup
    }
    per_diem_total = sum((day.amount for day in days), ZERO)
    return Calculation(
        rules=[
            RulesInfo(**rates[year].model_dump(include={"year", "version", "sha256", "source"}))
            for year in sorted({day.date.year for day in days})
        ],
        start=to_berlin(request.trip.start),
        end=to_berlin(request.trip.end),
        days=days,
        per_diem_total=per_diem_total,
        mileage=mileage,
        receipts=receipts,
        receipt_totals=ReceiptTotals(
            travel=totals[ReceiptGroup.TRAVEL],
            lodging=totals[ReceiptGroup.LODGING],
            incidental=totals[ReceiptGroup.INCIDENTAL],
        ),
        total=per_diem_total + (mileage.amount if mileage else ZERO) + sum(totals.values(), ZERO),
    )
