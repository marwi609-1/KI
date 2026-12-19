# Snake

Klassisches Snake auf einem 20×20-Feld als einzelne HTML-Seite, ohne Abhängigkeiten und ohne Build.

## Starten

`public/index.html` im Browser öffnen.

## Steuerung

| Eingabe | Aktion |
|---|---|
| Pfeiltasten / WASD | Richtung ändern |
| Wischen auf dem Spielfeld | Richtung ändern (Touch) |
| Leertaste | Pause bzw. Start |

Jedes Futter bringt einen Punkt und macht die Schlange schneller (130 ms bis minimal 60 ms pro Schritt). Der Rekord wird im Browser gespeichert (`localStorage`, Schlüssel `snake-best`).

## Dateien

| Pfad | Zweck |
|---|---|
| `public/index.html` | das ganze Spiel (HTML, CSS, JavaScript) |
| `amplify.jsonc` | Hosting über AWS Amplify, App-Name `snake-game` |
| `CLAUDE.md` | Regeln für Claude bei AWS-Arbeit (AWS Agent Toolkit); gelten nur für dieses Projekt |
