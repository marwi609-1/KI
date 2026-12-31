#!/bin/sh
# Läuft vor n8n: richtet die Ablage ein, legt die Zugangsdaten aus .env verschlüsselt in
# n8n an und spielt den Workflow aus dem Repo ein. Der Workflow im Repo ist maßgeblich.
set -eu

FILES=/home/node/.n8n-files
mkdir -p "$FILES/belege" "$FILES/berichte"
chown -R node:node /home/node/.n8n "$FILES"

umask 077
node -e '
const { POSTGRES_USER, POSTGRES_PASSWORD, POSTGRES_DB, LLM_API_KEY } = process.env;
process.stdout.write(JSON.stringify([
  { id: "reisekostenPgCred", name: "Reisekosten PostgreSQL", type: "postgres",
    data: { host: "db", port: 5432, database: POSTGRES_DB, user: POSTGRES_USER,
            password: POSTGRES_PASSWORD, ssl: "disable" } },
  { id: "reisekostenLlmCr", name: "Reisekosten LLM", type: "httpHeaderAuth",
    data: { name: "Authorization", value: `Bearer ${LLM_API_KEY || "nicht-gesetzt"}` } },
]));' > /tmp/credentials.json
chown node:node /tmp/credentials.json

su node -s /bin/sh -c '
  set -e
  export HOME=/home/node
  n8n import:credentials --input=/tmp/credentials.json
  n8n import:workflow --input=/import/workflow.json
  n8n publish:workflow --id=reisekostenEingang'
rm -f /tmp/credentials.json
