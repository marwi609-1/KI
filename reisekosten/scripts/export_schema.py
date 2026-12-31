"""Schreibt das JSON-Schema der LLM-Extraktion aus dem Pydantic-Modell neu."""

import json
import sys
from pathlib import Path

ENGINE = Path(__file__).resolve().parent.parent / "engine"
sys.path.insert(0, str(ENGINE))

from app.models import ReceiptExtraction  # noqa: E402

target = ENGINE / "schema" / "receipt_extraction.schema.json"
target.write_text(
    json.dumps(ReceiptExtraction.model_json_schema(), ensure_ascii=False, indent=2) + "\n"
)
print(target)
