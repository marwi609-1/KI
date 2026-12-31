# Reisekosten

Reisekostenabrechnung nach deutschem Recht, erste Stufe: Inlandsreisen 2027 vom Formular bis zum PDF-Bericht. Rückfragen per Mail, Freigabe und Auslandsreisen folgen später.

Grundsatz: Es rechnet nur die Regel-Engine. Das LLM überträgt einzelne Belege in ein festes Schema, n8n steuert den Ablauf. Fehlt etwas oder widerspricht sich etwas, wird der Vorgang zur Rückfrage und es gibt keinen Betrag.

Aufbau, Hintergründe und Übungen zum Lernen: [`docs/index.html`](docs/index.html) im Browser öffnen.

## Start

Voraussetzung: Docker mit Compose, etwa 25 GB Platz für Images und Modell, 16 GB RAM. Der erste Start lädt das Modell (4,7 GB) und dauert entsprechend.

```sh
cd reisekosten
cp .env.example .env
sed -i "s/^POSTGRES_PASSWORD=.*/POSTGRES_PASSWORD=$(openssl rand -hex 24)/" .env
docker compose up -d --build
```

| Adresse | Inhalt |
|---|---|
| <http://localhost:5678/form/reisekosten> | Formular |
| <http://localhost:5678> | n8n (beim ersten Aufruf Konto anlegen) |
| <http://localhost:8010/docs> | Schnittstelle der Engine |

Alle Ports hängen nur an `127.0.0.1`. Vom eigenen Rechner aus: `ssh -L 5678:localhost:5678 <server>`; der lokale Port muss 5678 bleiben, weil n8n seine Formularadressen damit bildet.

Zum Ausprobieren `testdaten/belege/muster-hotel.pdf` und `muster-bahn.pdf` hochladen, Reise vom 09.03.2027 08:00 bis 11.03.2027 17:00, mit Übernachtung, Frühstück an Tag 2 und 3. Ergebnis: 304,70 €. Ohne Grafikkarte dauert das knapp zwei Minuten.

## Ablauf

1. Formular mit den Reisedaten und Belegen, danach eine Seite mit den gestellten Mahlzeiten je Tag.
2. Jede Datei wird unter ihrem SHA-256 abgelegt und in PostgreSQL erfasst. Dubletten werden ab hier nicht weiter gelesen.
3. Docling wandelt den Beleg in Text, das LLM überträgt den Text in das Schema `engine/schema/receipt_extraction.schema.json`.
4. `/validate` prüft Reise und Belege, `/calculate` rechnet, `/report` erzeugt das PDF.
5. Ergebnisseite mit Betrag und PDF oder mit den Gründen für Rückfrage bzw. Ablehnung.

| Status | Bedeutung |
|---|---|
| `eingegangen` | in Arbeit; bleibt nur stehen, wenn n8n mittendrin beendet wurde |
| `berechnet` | Betrag und Bericht liegen vor, noch nicht freigegeben |
| `rueckfrage` | Angabe fehlt, ist ungültig oder widersprüchlich |
| `abgelehnt` | Ausland oder Jahr ohne hinterlegte Sätze |
| `fehler` | technischer Fehler, Ursache in `cases.error` |

Vorgänge ansehen und Dateien herausholen:

```sh
docker compose exec db psql -U reisekosten -c "SELECT id, status, total, issues, error FROM cases ORDER BY id"
docker compose cp n8n:/home/node/.n8n-files ./ausgabe
```

## Konfiguration

Alles in `.env`, Vorlage in `.env.example`. Nach einer Änderung `docker compose up -d`.

| Variable | Zweck |
|---|---|
| `POSTGRES_*` | Zugang zur Datenbank; das Passwort gilt ab dem ersten Start |
| `ARBEITGEBER_NAME` | Name wie auf Rechnungen; daran erkennt die Engine veranlasstes Hotelfrühstück |
| `LLM_BASE_URL`, `LLM_MODEL`, `LLM_API_KEY` | Anbieter und Modell |
| `COMPOSE_PROFILES` | `lokal` startet Ollama mit, leer lässt es weg |
| `LLM_PARAMETER` | zusätzliche Felder der LLM-Anfrage als JSON |

### LLM

Vorgabe ist ein lokales Modell: Ollama mit `qwen2.5:7b`, gestartet über `COMPOSE_PROFILES=lokal`. Es entstehen keine API-Kosten und Belege bleiben im Haus. Ein anderes Ollama-Modell braucht nur `LLM_MODEL` und `docker compose up -d`.

Zum Testen gibt es `llm-muster`. Der Dienst spielt gespeicherte Antworten für die Musterbelege ab und kennt keine anderen; echte Belege enden damit im Status `fehler`. Die Zeilen zum Umstellen stehen in `.env.example`.

Andere Anbieter gehen auch, wenn sie eine OpenAI-kompatible Schnittstelle (`/chat/completions`) mit strengem JSON-Schema haben. Dann `COMPOSE_PROFILES` leeren:

| Anbieter | `LLM_BASE_URL` | Hinweis |
|---|---|---|
| Anthropic | `https://api.anthropic.com/v1` | kostenpflichtig; aktuelle Modelle lehnen `temperature` ab, also `LLM_PARAMETER={}` |
| OpenAI | `https://api.openai.com/v1` | kostenpflichtig |

Getestet ist bisher nur Ollama mit `qwen2.5:7b` (etwa 45 s je Beleg ohne Grafikkarte): Hotel- und Bahnbeleg ergaben 304,70 €, beim manipulierten Musterbeleg übernahm das Modell den untergeschobenen Betrag, und erst die Engine fing das ab. Die beiden Cloud-Zeilen beruhen auf der Dokumentation. Bei einem externen Anbieter verlassen Belegtexte mit personenbezogenen Daten das Haus, das braucht vorher eine Auftragsverarbeitung.

Der Schlüssel geht nur an den Container `n8n-import`, der ihn verschlüsselt in n8n ablegt.

### Sätze

Eine Datei je Jahr in `engine/rates/`. Ein neues Jahr: `2027.toml` kopieren, Werte, `year` und `version` anpassen, `docker compose up -d --build engine`. Version und SHA-256 der Satzdatei stehen in jedem Ergebnis und im Bericht.

### Workflow

`n8n/workflow.json` ist maßgeblich und wird bei jedem `docker compose up` eingespielt; Änderungen in der Oberfläche gehen dabei verloren. Vorher sichern:

```sh
docker compose exec n8n n8n export:workflow --id=reisekostenEingang --pretty --output=/tmp/w.json
docker compose cp n8n:/tmp/w.json n8n/workflow.json   # Klammern [ ] um den Workflow sind in Ordnung
```

Nach einer Änderung an der Datei: `docker compose up -d && docker compose restart n8n`.

## Regeln, die nicht offensichtlich sind

- **Eingaben**: strikte Pydantic-Modelle, jedes Feld ist Pflicht, Unbekanntes muss `null` sein, Zusatzfelder sind verboten. Verstöße ergeben `rueckfrage`, auch bei `/calculate`.
- **Zeiten** sind Ortszeit Europe/Berlin. Die Abwesenheit ist die tatsächlich vergangene Zeit, auch über die Zeitumstellung. Uhrzeiten, die es dabei nicht oder doppelt gibt, führen zur Rückfrage.
- **Über Nacht ohne Übernachtung**: Eine gestellte Mahlzeit kürzt die eine Pauschale auch dann, wenn sie am anderen Kalendertag lag (BMF-Schreiben vom 25.11.2020, Beispiel 49).
- **Hotelfrühstück**: Weist die Rechnung Frühstück aus und ist sie auf den Arbeitgeber ausgestellt, wird jeder Morgen nach einer Nacht gekürzt, auch wenn das Formular „Keine“ sagt. Mit der Formularangabe zusammen zählt es nur einmal. Ist die Rechnung nicht erkennbar auf den Arbeitgeber ausgestellt und das Frühstück nicht im Formular angegeben, folgt eine Rückfrage.
- **Belegdatum**: Maßgeblich ist der Leistungszeitraum, weil Tickets oft vorher gekauft werden. Er muss in der Reise liegen.
- **Betrag**: Er muss wörtlich im Belegtext stehen und, wenn der Beleg einen Endbetrag nennt, in dieser Zeile. Sonst Rückfrage.
- **Anweisungen im Beleg**: Text, der sich an eine KI richtet, führt immer zur Rückfrage. Die Erkennung arbeitet mit typischen Formulierungen und ist nicht vollständig.
- **Verpflegungsbelege** werden nicht erstattet (mit der Pauschale abgegolten), ebenso **Tankbelege** bei Kilometerpauschale. Beide stehen mit 0 € in der Belegliste.
- **Dubletten** zählen gegenüber allen früheren Belegen, auch aus Vorgängen mit Rückfrage oder Ablehnung. Ausgenommen sind Vorgänge mit Status `fehler`, damit ein zweiter Versuch möglich ist.
- **Länger als drei Monate** (§ 9 Abs. 4a Satz 6 EStG): Rückfrage.

## Tests

Kein Test ruft einen kostenpflichtigen Dienst auf.

```sh
# Engine, gespeicherte LLM-Antworten, Workflow-Datei
cd engine && uv venv && uv pip install -r requirements-dev.txt && .venv/bin/python -m pytest

# Laufender Stack über das Formular, legt Vorgänge an; .env vorher auf llm-muster umstellen
python3 scripts/e2e.py
```

Die Musterbelege sind fiktiv und als Muster gekennzeichnet; `scripts/make_sample_receipts.py` erzeugt sie neu. Die Antworten in `llm-muster/answers/` sind von Hand geschrieben, nicht von einem Modell aufgezeichnet. Ändert sich `ReceiptExtraction`, danach `scripts/export_schema.py` ausführen.

## Offene Punkte

- **Rückfragen** lassen sich noch nicht beantworten. Wer neu einreicht, bekommt gleiche Dateien als Dublette mit 0 €. Muss mit der Mail-Rückfrage gelöst werden, die den vorhandenen Vorgang fortsetzt.
- **Lesequalität** des lokalen Modells ist nur an den Musterbelegen geprüft, nicht an echten Belegen.
- **Freigabe** fehlt. Bis dahin ist jeder Betrag ein Vorschlag, auch weil die Prüfungen gefälschte oder geschickt manipulierte Belege nicht erkennen.
- **Zugriffsschutz**: Das Formular hat keine Anmeldung, der Schutz ist allein die Bindung an `127.0.0.1`.
- **Ziel und Name** auf dem Beleg werden nicht mit dem Formular verglichen, nur Zeitraum, Übernachtung und Verkehrsmittel bei Tankbelegen.
- **Nicht abgebildet**: mehrere Reisen am selben Tag, Dreimonatsfrist über mehrere Reisen, Zuzahlung zu Mahlzeiten, Mahlzeiten über 60 €, Übernachtungspauschale, mehrere Verkehrsmittel je Reise, Vorsteuer.
- **Aufbewahrung und Löschung** von Belegen und personenbezogenen Daten ist nicht geregelt (GoBD, DSGVO).

## Quellen und Lizenzen

§ 9 Abs. 4a EStG und BMF-Schreiben vom 25.11.2020, Stand der Sätze 30.12.2026. Die Regeln wurden mit [david-loe/abrechnung](https://github.com/david-loe/abrechnung) (AGPL) abgeglichen, Code wurde nicht übernommen. Die Schrift DejaVu liegt mit Lizenz in `engine/fonts/`.
