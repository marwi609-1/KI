#!/bin/sh
# Baut die Fassung für die Webseite, ohne Entwicklerwerkzeuge, als PWA.
# Aufruf aus mtb3d/:  sh tools/webseite.sh
# Ergebnis: Ordner dist/ zum Hochladen und derselbe Inhalt als dist-webseite.tar.gz.
set -e
trunk build --release --public-url ./ --dist dist
node tools/pwa/pack.mjs dist
# Die Budgets sind zweitrangig (Marco, 28.12.2026), sie halten das Paket nicht auf.
node e2e/size-check.mjs dist || echo "Hinweis: Größenbudget überschritten"
tar -czf dist-webseite.tar.gz -C dist .
echo "Fertig: dist/ und dist-webseite.tar.gz"
