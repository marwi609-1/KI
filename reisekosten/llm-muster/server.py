"""Ersatz-LLM für Tests: spielt gespeicherte Antworten ab, erfindet nichts.

Spricht dieselbe Schnittstelle wie die echten Anbieter (POST /v1/chat/completions).
Die Antwort wird über die Belegnummer im Belegtext gefunden. Unbekannte Belege
bekommen einen Fehler statt einer ausgedachten Antwort.
"""

import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ANSWERS = [
    json.loads(path.read_text())
    for path in sorted((Path(__file__).resolve().parent / "answers").glob("*.json"))
]


def find_answer(body: dict) -> tuple[int, dict]:
    if body.get("response_format", {}).get("json_schema", {}).get("strict") is not True:
        return 400, {"error": {"message": "response_format json_schema mit strict fehlt"}}
    text = "\n".join(m["content"] for m in body["messages"] if m["role"] == "user")
    matches = [answer for answer in ANSWERS if answer["marker"] in text]
    if len(matches) != 1:
        return 404, {
            "error": {
                "message": "Keine gespeicherte Antwort für diesen Beleg. "
                "Für echte Belege LLM_BASE_URL, LLM_MODEL und LLM_API_KEY in .env setzen."
            }
        }
    content = json.dumps(matches[0]["content"], ensure_ascii=False)
    message = {"role": "assistant", "content": content}
    return 200, {
        "id": "muster",
        "object": "chat.completion",
        "model": "gespeicherte-antworten",
        "choices": [{"index": 0, "message": message, "finish_reason": "stop"}],
    }


class Handler(BaseHTTPRequestHandler):
    def _reply(self, status: int, payload: dict) -> None:
        body = json.dumps(payload, ensure_ascii=False).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self) -> None:
        self._reply(200, {"status": "ok", "answers": len(ANSWERS)})

    def do_POST(self) -> None:
        if self.path != "/v1/chat/completions":
            return self._reply(404, {"error": {"message": "Unbekannter Pfad"}})
        try:
            body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))))
            status, payload = find_answer(body)
        except (ValueError, KeyError, TypeError, AttributeError) as error:
            status, payload = 400, {"error": {"message": f"Ungültige Anfrage: {error!r}"}}
        self._reply(status, payload)


if __name__ == "__main__":
    ThreadingHTTPServer(("0.0.0.0", 8080), Handler).serve_forever()
