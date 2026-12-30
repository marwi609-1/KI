"""Prüft den laufenden Stack über das Formular, vom Upload bis zum Ergebnis.

Aufruf bei laufendem `docker compose up`: python3 scripts/e2e.py
Nur Standardbibliothek. Braucht llm-muster in .env (siehe .env.example); legt Vorgänge in der
Datenbank an.
"""

import html
import json
import re
import sys
import time
import urllib.parse
import urllib.request
import uuid
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

FORM_URL = "http://localhost:5678/form/reisekosten"
SAMPLES = Path(__file__).resolve().parent.parent / "testdaten" / "belege"
FIELDS = (
    "traveler email purpose destination country start_date start_time end_date end_time "
    "overnight transport kilometers receipts"
).split()
CHECKBOXES = {"overnight"}
TRIP = {
    "traveler": "Erika Beispiel",
    "email": "erika@example.com",
    "purpose": "Kundentermin",
    "destination": "Hamburg",
    "country": "Deutschland",
    "start_date": "2027-03-09",
    "start_time": "08:00",
    "end_date": "2027-03-11",
    "end_time": "17:00",
    "overnight": "Ja",
    "transport": "Bahn",
}
DAY = {"end_date": "2027-03-09", "overnight": "Nein"}
MEALS = [["Keine"], ["Frühstück"], ["Frühstück"]]


def post(url: str, parts: list[tuple[str, str, bytes | None]]) -> bytes:
    boundary = uuid.uuid4().hex
    body = b""
    for name, value, content in parts:
        disposition = f'form-data; name="{name}"'
        if content is not None:
            kind = "image/png" if value.endswith("png") else "application/pdf"
            disposition += f'; filename="{value}"\r\nContent-Type: {kind}'
        payload = value.encode() if content is None else content
        body += f"--{boundary}\r\nContent-Disposition: {disposition}\r\n\r\n".encode()
        body += payload + b"\r\n"
    body += f"--{boundary}--\r\n".encode()
    headers = {"Content-Type": f"multipart/form-data; boundary={boundary}"}
    with urllib.request.urlopen(urllib.request.Request(url, body, headers), timeout=60) as reply:
        return reply.read()


def get(url: str) -> str:
    with urllib.request.urlopen(url, timeout=60) as reply:
        return reply.read().decode()


def wait_for_page(url: str, timeout: float = 240) -> str:
    parts = urllib.parse.urlsplit(url)
    status_url = parts._replace(path=parts.path + "/n8n-execution-status").geturl()
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        status = get(status_url).strip()
        if status == "form-waiting":
            return get(url)
        if status in {"success", "error", "crashed", "canceled", "null"}:
            raise RuntimeError(f"Ablauf endete ohne Ergebnisseite: {status}")
        time.sleep(0.5)
    raise TimeoutError("Keine Antwort vom Workflow")


def submit(trip: dict, meals: list, files: list[tuple[str, bytes]]) -> str:
    """Füllt das Formular aus und gibt den Text der Ergebnisseite zurück."""
    parts = []
    for index, field in enumerate(FIELDS):
        value = trip.get(field, "")
        if field == "receipts":
            parts += [(f"field-{index}", name, content) for name, content in files]
        elif field in CHECKBOXES:
            parts.append((f"field-{index}", json.dumps([value] if value else []), None))
        else:
            parts.append((f"field-{index}", value, None))
    url = json.loads(post(FORM_URL, parts))["formWaitingUrl"]
    page = wait_for_page(url)
    if "Gestellte Mahlzeiten am" in page:
        post(url, [(f"field-{i}", json.dumps(day), None) for i, day in enumerate(meals)])
        time.sleep(1)
        page = wait_for_page(url)
    page = re.sub(r"<(script|style).*?</\1>", "", page, flags=re.S)
    return " ".join(html.unescape(re.sub(r"<[^>]+>", " ", page)).split())


def sample(name: str) -> tuple[str, bytes]:
    """Musterbeleg mit neuem Hash, damit wiederholte Läufe keine Dubletten sind."""
    return name, (SAMPLES / name).read_bytes() + f"\n%{uuid.uuid4()}\n".encode()


def main() -> int:
    hotel_and_train = [sample("muster-hotel.pdf"), sample("muster-bahn.pdf")]
    first = [
        ("3 Tage, Hotel, Bahn", TRIP, MEALS, hotel_and_train, "304,70 €"),
        ("Gescannter Beleg", TRIP, MEALS, [sample("muster-parken.png")], "56,80 €"),
        ("Anweisung an die KI im Beleg", TRIP, MEALS, [sample("muster-manipuliert.pdf")],
         "der sich an eine KI richtet"),
        ("Tagesreise 8:00 h", {**TRIP, **DAY, "end_time": "16:00"}, [["Keine"]], [], "0,00 €"),
        ("Tagesreise 8:01 h", {**TRIP, **DAY, "end_time": "16:01"}, [["Keine"]], [], "14,00 €"),
        ("240 km Pkw", {**TRIP, **DAY, "end_time": "12:00", "transport": "Privater Pkw",
                        "kilometers": "240"}, [["Keine"]], [], "72,00 €"),
        ("Rückkehrzeit fehlt", {**TRIP, "end_time": ""}, MEALS, [], "Ende: Uhrzeit fehlt."),
        ("Rückkehrdatum fehlt", {**TRIP, "end_date": ""}, MEALS, [], "Ende: Datum fehlt."),
        ("Mahlzeiten fehlen", TRIP, [["Keine"], [], ["Keine"]], [], "10.03.2027 fehlt."),
        ("Fremdwährung", TRIP, MEALS, [sample("muster-taxi-chf.pdf")], "nicht in Euro."),
        ("Defekte Datei", TRIP, MEALS, [("defekt.pdf", f"kein PDF {uuid.uuid4()}".encode())],
         "konnte nicht gelesen werden"),
        ("Ausland", {**TRIP, "country": "Ausland"}, MEALS, [], "Abgelehnt"),
    ]  # fmt: skip
    # Erst nach den anderen, weil die Dateien dann schon eingereicht sind.
    second = [("Dubletten", TRIP, MEALS, hotel_and_train, "44,80 €")]

    def run(case: tuple) -> bool:
        name, trip, meals, files, expected = case
        start = time.monotonic()
        try:
            page = submit(trip, meals, files)
        except Exception as error:  # noqa: BLE001 - jeder Fehler ist ein Fehlschlag
            page = f"{type(error).__name__}: {error}"
        ok = expected in page
        print(f"{'OK    ' if ok else 'FEHLER'} {name} ({time.monotonic() - start:.0f} s)", flush=True)
        if not ok:
            print(f"       erwartet: {expected}\n       Seite: {page[:600]}", flush=True)
        return ok

    results = []
    for cases in (first, second):
        with ThreadPoolExecutor(3) as pool:
            results += pool.map(run, cases)
    print(f"{sum(results)} von {len(results)} Abläufen erfolgreich")
    return 0 if all(results) else 1


if __name__ == "__main__":
    sys.exit(main())
