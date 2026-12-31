"""Bericht als PDF. Gleiche Eingabe ergibt byte-gleiche Ausgabe."""

import datetime as dt
from decimal import Decimal
from pathlib import Path

from fpdf import FPDF
from fpdf.fonts import FontFace

from .models import Calculation, ReportRequest
from .validation import BERLIN

FONT_DIR = Path(__file__).resolve().parent.parent / "fonts"
STATUS_LABELS = {
    "erstattet": "erstattet",
    "dublette": "Dublette",
    "nicht_erstattungsfaehig": "nicht erstattungsfähig",
}
HEAD_STYLE = FontFace(emphasis="BOLD", fill_color=(230, 234, 240))


def _number(value: Decimal, places: int = 2) -> str:
    return f"{value:,.{places}f}".translate(str.maketrans(",.", ".,"))


def euro(value: Decimal) -> str:
    return f"{_number(value)} €"


def _date(value: dt.date | None) -> str:
    return f"{value:%d.%m.%Y}" if value else "–"


def _clean(value: str | None) -> str:
    """Fremdtext ist nur Inhalt: Steuerzeichen raus, Länge begrenzen."""
    text = "".join(c if c.isprintable() else " " for c in value or "").strip()
    return (text[:197] + "…" if len(text) > 198 else text) or "–"


class _Report(FPDF):
    case_id = 0

    def footer(self) -> None:
        self.set_y(-12)
        self.set_font("DejaVu", size=7)
        self.cell(0, 5, f"Vorgang {self.case_id} · Seite {self.page_no()}/{{nb}}", align="C")


def _heading(pdf: FPDF, text: str) -> None:
    pdf.ln(4)
    pdf.set_font("DejaVu", "B", 11)
    pdf.cell(0, 7, text, new_x="LMARGIN", new_y="NEXT")
    pdf.set_font("DejaVu", size=8)


def _table(pdf: FPDF, rows: list[tuple], widths: tuple, align: tuple, head: bool = True) -> None:
    with pdf.table(
        col_widths=widths,
        text_align=align,
        line_height=4.5,
        padding=0.8,
        first_row_as_headings=head,
        headings_style=HEAD_STYLE,
    ) as table:
        for row in rows:
            table.row(row)


def render_report(data: ReportRequest, result: Calculation) -> bytes:
    trip = data.request.trip
    created = data.created_at
    if created.tzinfo is None:
        created = created.replace(tzinfo=BERLIN)
    created = created.astimezone(BERLIN)

    pdf = _Report(format="A4")
    pdf.case_id = data.case_id
    pdf.set_creation_date(created)
    pdf.set_title(f"Reisekostenabrechnung, Vorgang {data.case_id}")
    pdf.set_lang("de")
    pdf.add_font("DejaVu", fname=FONT_DIR / "DejaVuSans.ttf")
    pdf.add_font("DejaVu", "B", fname=FONT_DIR / "DejaVuSans-Bold.ttf")
    pdf.set_auto_page_break(True, margin=16)
    pdf.add_page()

    pdf.set_font("DejaVu", "B", 15)
    pdf.cell(0, 9, "Reisekostenabrechnung", new_x="LMARGIN", new_y="NEXT")
    pdf.set_font("DejaVu", size=8)
    pdf.cell(
        0,
        5,
        f"Vorgang {data.case_id} · erfasst am {created:%d.%m.%Y %H:%M} Uhr · noch nicht freigegeben",
        new_x="LMARGIN",
        new_y="NEXT",
    )

    _heading(pdf, "Reisedaten")
    kilometers = f", {_number(result.mileage.kilometers)} km" if result.mileage else ""
    _table(
        pdf,
        [
            ("Reisender", _clean(trip.traveler)),
            ("E-Mail", _clean(trip.email)),
            ("Arbeitgeber", _clean(data.request.employer)),
            ("Anlass", _clean(trip.purpose)),
            ("Ziel", f"{_clean(trip.destination)}, {_clean(trip.country)}"),
            ("Beginn", f"{result.start:%d.%m.%Y %H:%M} Uhr"),
            ("Ende", f"{result.end:%d.%m.%Y %H:%M} Uhr"),
            ("Übernachtung", "ja" if trip.overnight else "nein"),
            ("Verkehrsmittel", f"{trip.transport.value}{kilometers}"),
        ],
        (35, 155),
        ("LEFT", "LEFT"),
        head=False,
    )

    _heading(pdf, "Verpflegungspauschalen, Rechenweg je Tag")
    rows = [("Tag", "Grundlage", "Abwesend", "Pauschale", "Kürzung", "Ergebnis")]
    for day in result.days:
        cuts = "\n".join(
            f"{r.meal.value}"
            f"{f' am {r.meal_date:%d.%m.}' if r.meal_date != day.date else ''}"
            f" −{euro(r.amount)}\n({r.source})"
            for r in day.reductions
        )
        hours, minutes = divmod(day.absence_minutes, 60)
        rows.append(
            (
                _date(day.date),
                day.label,
                f"{hours}:{minutes:02d} h",
                euro(day.base),
                cuts or "–",
                euro(day.amount),
            )
        )
    rows.append(("Summe", "", "", "", "", euro(result.per_diem_total)))
    _table(
        pdf, rows, (22, 52, 20, 22, 52, 22), ("LEFT", "LEFT", "RIGHT", "RIGHT", "LEFT", "RIGHT")
    )

    if result.mileage:
        _heading(pdf, "Kilometerpauschale")
        pdf.cell(
            0,
            5,
            f"{result.mileage.vehicle.value}: {_number(result.mileage.kilometers)} km × "
            f"{euro(result.mileage.rate)}/km = {euro(result.mileage.amount)}",
            new_x="LMARGIN",
            new_y="NEXT",
        )

    _heading(pdf, "Belege")
    if result.receipts:
        rows = [("Nr.", "Datei / Aussteller", "Datum", "Art", "Betrag", "Erstattet", "Vermerk")]
        for receipt in result.receipts:
            status = STATUS_LABELS[receipt.status]
            rows.append(
                (
                    str(receipt.id),
                    f"{_clean(receipt.filename)}\n{_clean(receipt.issuer)}\n"
                    f"SHA-256 {receipt.sha256[:16]}…",
                    _date(receipt.date),
                    receipt.group.value if receipt.group else "–",
                    euro(receipt.amount) if receipt.amount is not None else "–",
                    euro(receipt.reimbursed),
                    f"{status}\n{receipt.note}" if receipt.note else status,
                )
            )
        _table(
            pdf,
            rows,
            (10, 54, 20, 24, 20, 20, 42),
            ("LEFT", "LEFT", "LEFT", "LEFT", "RIGHT", "RIGHT", "LEFT"),
        )
    else:
        pdf.cell(0, 5, "Keine Belege eingereicht.", new_x="LMARGIN", new_y="NEXT")

    _heading(pdf, "Summe")
    _table(
        pdf,
        [
            ("Position", "Betrag"),
            ("Verpflegungspauschalen", euro(result.per_diem_total)),
            ("Kilometerpauschale", euro(result.mileage.amount if result.mileage else Decimal(0))),
            ("Belege: Fahrt", euro(result.receipt_totals.travel)),
            ("Belege: Übernachtung", euro(result.receipt_totals.lodging)),
            ("Belege: Nebenkosten", euro(result.receipt_totals.incidental)),
        ],
        (150, 40),
        ("LEFT", "RIGHT"),
    )
    pdf.set_font("DejaVu", "B", 11)
    pdf.cell(150, 9, "Erstattungsbetrag")
    pdf.cell(40, 9, euro(result.total), align="R", new_x="LMARGIN", new_y="NEXT")

    pdf.ln(3)
    pdf.set_font("DejaVu", size=7)
    for rules in result.rules:
        pdf.multi_cell(
            0,
            4,
            f"Sätze {rules.year}, Version {rules.version}, SHA-256 {rules.sha256}\n{rules.source}",
            new_x="LMARGIN",
            new_y="NEXT",
        )
    return bytes(pdf.output())
