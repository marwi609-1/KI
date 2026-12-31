"""Die Beschreibung für /docs muss vollständig und in sich schlüssig sein."""

import json
import re

from app.main import app
from app.models import CalculationRequest, ReportRequest

DOCUMENT = app.openapi()
SCHEMAS = DOCUMENT["components"]["schemas"]


def test_all_references_resolve():
    refs = set(re.findall(r'"\$ref": "([^"]+)"', json.dumps(DOCUMENT)))
    assert refs
    assert {ref for ref in refs if ref.removeprefix("#/components/schemas/") not in SCHEMAS} == set()


def test_post_bodies_describe_the_real_models():
    for path, model in (
        ("/validate", CalculationRequest),
        ("/calculate", CalculationRequest),
        ("/report", ReportRequest),
    ):
        body = DOCUMENT["paths"][path]["post"]["requestBody"]["content"]["application/json"]
        assert body["schema"] == {"$ref": f"#/components/schemas/{model.__name__}"}
        assert set(SCHEMAS[model.__name__]["properties"]) == set(model.model_fields)


def test_input_models_do_not_clash_with_response_models():
    own = CalculationRequest.model_json_schema(ref_template="#/components/schemas/{model}")
    for name, schema in own["$defs"].items():
        assert SCHEMAS[name] == schema, name


def test_report_describes_pdf_and_errors():
    responses = DOCUMENT["paths"]["/report"]["post"]["responses"]
    assert set(responses["200"]["content"]) == {"application/pdf"}
    assert {"409", "422"} <= set(responses)
