"""Lädt die versionierten Satzdateien (eine je Kalenderjahr)."""

import hashlib
import tomllib
from decimal import Decimal
from pathlib import Path
from typing import Annotated

from pydantic import BaseModel, ConfigDict, Field

RATES_DIR = Path(__file__).resolve().parent.parent / "rates"

# Nicht strikt: TOML liefert Text, daraus soll exakt ein Decimal werden.
Rate = Annotated[Decimal, Field(ge=0, decimal_places=2)]


class _RatesModel(BaseModel):
    model_config = ConfigDict(extra="forbid", frozen=True)


class PerDiemRates(_RatesModel):
    partial_day: Rate
    full_day: Rate
    threshold_hours: int


class MealReductions(_RatesModel):
    breakfast: Rate
    lunch: Rate
    dinner: Rate


class MileageRates(_RatesModel):
    car: Rate
    motorcycle: Rate


class YearRates(_RatesModel):
    year: int
    version: str
    as_of: str
    source: str
    per_diem: PerDiemRates
    meal_reduction: MealReductions
    mileage: MileageRates
    sha256: str


def load_rates(directory: Path = RATES_DIR) -> dict[int, YearRates]:
    rates: dict[int, YearRates] = {}
    for path in sorted(directory.glob("*.toml")):
        raw = path.read_bytes()
        entry = YearRates(**tomllib.loads(raw.decode()), sha256=hashlib.sha256(raw).hexdigest())
        if path.stem != str(entry.year):
            raise ValueError(f"{path.name}: Dateiname und year={entry.year} passen nicht zusammen")
        rates[entry.year] = entry
    if not rates:
        raise ValueError(f"Keine Satzdateien in {directory}")
    return rates
