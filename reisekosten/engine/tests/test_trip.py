"""Pauschalen, Kilometer und Prüfung der Reisedaten."""

import pytest
from conftest import BREAKFAST, DINNER, LUNCH, NONE, day_trip, make_request, three_days

ALL_MEALS = (BREAKFAST, LUNCH, DINNER)


@pytest.mark.parametrize(("end", "expected"), [("16:00", "0.00"), ("16:01", "14.00")])
def test_day_trip_threshold(total, end, expected):
    assert total(day_trip(end)) == expected


def test_three_days_with_two_breakfasts(calculate):
    result = calculate(three_days())["calculation"]
    assert [day["amount"] for day in result["days"]] == ["14.00", "22.40", "8.40"]
    assert result["total"] == "44.80"


@pytest.mark.parametrize("day", [0, 2])
def test_arrival_or_departure_day_never_below_zero(calculate, day):
    meals = [(NONE,), (NONE,), (NONE,)]
    meals[day] = ALL_MEALS
    assert calculate(three_days(meals))["calculation"]["days"][day]["amount"] == "0.00"


def test_full_day_with_all_meals_is_zero(calculate):
    result = calculate(three_days(((NONE,), ALL_MEALS, (NONE,))))["calculation"]
    assert result["days"][1]["amount"] == "0.00"
    assert result["total"] == "28.00"


def test_overnight_needs_no_minimum_absence(total):
    meals = {"2027-03-09": [NONE], "2027-03-10": [NONE]}
    assert (
        total(make_request("2027-03-09 22:00", "2027-03-10 02:00", meals, overnight=True)) == "28.00"
    )


@pytest.mark.parametrize(
    ("start", "end", "amounts"),
    [
        ("19:30", "06:00", ["0.00", "14.00"]),
        ("17:00", "01:30", ["14.00", "0.00"]),
        ("20:00", "04:00", ["0.00", "0.00"]),
        ("20:00", "04:01", ["0.00", "14.00"]),
        ("19:00", "05:00", ["14.00", "0.00"]),  # Gleichstand: erster Tag
        ("15:00", "10:00", ["0.00", "14.00"]),  # beide Tage > 8 h: trotzdem nur einmal
    ],
)
def test_night_without_stay(calculate, start, end, amounts):
    meals = {"2027-03-09": [NONE], "2027-03-10": [NONE]}
    result = calculate(make_request(f"2027-03-09 {start}", f"2027-03-10 {end}", meals))
    assert [day["amount"] for day in result["calculation"]["days"]] == amounts


def test_night_without_stay_is_reduced_by_meal_of_other_day(total):
    """BMF-Schreiben vom 25.11.2020, Beispiel 49."""
    meals = {"2027-03-09": [DINNER], "2027-03-10": [NONE]}
    assert total(make_request("2027-03-09 20:00", "2027-03-10 04:30", meals)) == "2.80"


@pytest.mark.parametrize(
    ("day_before", "day", "end", "expected"),
    [
        # 23:00 bis 07:30 Ortszeit sind 7:30 h bzw. 9:30 h.
        ("2027-03-27", "2027-03-28", "07:30", "0.00"),
        ("2027-10-30", "2027-10-31", "06:30", "14.00"),
    ],
)
def test_clock_change_counts_real_hours(total, day_before, day, end, expected):
    meals = {day_before: [NONE], day: [NONE]}
    assert total(make_request(f"{day_before} 23:00", f"{day} {end}", meals)) == expected


@pytest.mark.parametrize("day", ["2027-03-28", "2027-10-31"])
def test_ambiguous_or_missing_local_time(codes, day):
    request = make_request(f"{day} 02:30", f"{day} 18:00", {day: [NONE]})
    assert codes(request) == ("rueckfrage", {"uhrzeit_nicht_eindeutig"})


@pytest.mark.parametrize(
    ("transport", "kilometers", "expected"),
    [
        ("Privater Pkw", 240, "72.00"),
        ("Motorrad/Roller (privat)", 240, "48.00"),
        ("Privater Pkw", 0.05, "0.02"),  # 1,5 Cent, kaufmännisch gerundet
        ("Privater Pkw", 123.45, "37.04"),
    ],
)
def test_mileage(calculate, transport, kilometers, expected):
    result = calculate(day_trip("10:00", transport=transport, kilometers=kilometers))
    assert result["calculation"]["mileage"]["amount"] == expected
    assert result["calculation"]["total"] == expected


@pytest.mark.parametrize("field", ["purpose", "destination", "country", "transport", "traveler"])
@pytest.mark.parametrize("value", [None, "  "])
def test_missing_text_leads_to_query(codes, field, value):
    status, found = codes(day_trip(**{field: value}))
    assert status == "rueckfrage"
    assert found <= {"angabe_fehlt", "ungueltige_daten"}


@pytest.mark.parametrize("field", ["start", "end"])
@pytest.mark.parametrize("part", ["date", "time"])
def test_missing_time_leads_to_query(codes, field, part):
    request = three_days()
    request["trip"][field][part] = None
    assert codes(request) == ("rueckfrage", {"angabe_fehlt"})


def test_missing_meals_lead_to_query(codes):
    request = three_days()
    request["trip"]["meals"].pop()
    assert codes(request) == ("rueckfrage", {"angabe_fehlt"})
    assert codes(three_days(((NONE,), (), (NONE,)))) == ("rueckfrage", {"angabe_fehlt"})


def test_missing_overnight_or_kilometers(codes):
    assert codes(three_days(overnight=None)) == ("rueckfrage", {"angabe_fehlt"})
    assert codes(day_trip(transport="Privater Pkw")) == ("rueckfrage", {"angabe_fehlt"})


@pytest.mark.parametrize(
    "request_data",
    [
        day_trip("08:00"),
        day_trip("07:00"),
        day_trip(overnight=True),
        day_trip(provided=(NONE, LUNCH)),
        day_trip(provided=(LUNCH, LUNCH)),
        day_trip(kilometers=50),
        day_trip(transport="Privater Pkw", kilometers=0),
        day_trip(transport="Privater Pkw", kilometers=-5),
        three_days(overnight=False),
    ],
)
def test_contradictions_lead_to_query(codes, request_data):
    assert codes(request_data) == ("rueckfrage", {"widerspruch"})


def test_foreign_trip_is_rejected(codes):
    assert codes(day_trip(country="Ausland")) == ("abgelehnt", {"ausland"})


@pytest.mark.parametrize("year", [2026, 2028])
def test_unknown_year_is_rejected(codes, year):
    day = f"{year}-03-09"
    request = make_request(f"{day} 08:00", f"{day} 18:00", {day: [NONE]})
    assert codes(request) == ("abgelehnt", {"jahr_ohne_saetze"})


def test_trip_into_unknown_year_is_rejected(codes):
    meals = {"2027-12-31": [NONE], "2028-01-01": [NONE]}
    request = make_request("2027-12-31 08:00", "2028-01-01 18:00", meals, overnight=True)
    assert codes(request) == ("abgelehnt", {"jahr_ohne_saetze"})


def test_more_than_three_months(codes):
    request = make_request("2027-01-10 08:00", "2027-04-10 18:00", {}, overnight=True)
    assert codes(request) == ("rueckfrage", {"dreimonatsfrist"})


def test_result_names_rules_and_timezone(calculate):
    result = calculate(day_trip())["calculation"]
    assert result["start"] == "2027-03-09T08:00:00+01:00"
    assert result["rules"][0]["year"] == 2027
    assert len(result["rules"][0]["sha256"]) == 64
