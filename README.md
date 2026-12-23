# System Designer for AI Implementation

Web-App, mit der man Software als Diagramm entwirft und von Claude Code bauen lässt. Jede Aufgabe verweist auf die Anforderungen, Bausteine und Entscheidungen, aus denen sie entstanden ist.

**Stand:** Alle vier Schritte des [Plans](docs/plan.md) sind gebaut: Entwurfsmodell, Diagramm-Editor, KI mit Export und die Begleitung der Umsetzung.

## Von der Idee zur fertigen Software

1. **Anlegen.** In der Entwurfsliste einen Namen eingeben oder ein [bestehendes Repository importieren](docs/github-import.md).
2. **Regeln festlegen.** Unter „Regeln“ eigene `.md`-Dateien hinzufügen, zum Beispiel für Design oder Clean Code. Sie gelten für die KI und für Claude Code.
3. **Entwerfen.** Unter „KI“ beschreiben, was entstehen soll, Rückfragen beantworten und die Vorschläge übernehmen. Oder selbst zeichnen: Ein Doppelklick auf einen Baustein öffnet sein Inneres.
4. **Planen.** Unter „Plan“ stehen Anforderungen, Entscheidungen, Fragen und Aufgaben. Was noch fehlt, zeigt „Export“.
5. **Umsetzen.** Unter „Umsetzung“ den Stand freigeben und den Befehl einmal im Projektordner ausführen. Danach genügt in Claude Code „Setze die nächste Aufgabe um.“
6. **Prüfen.** Dort stehen auch Rückfragen, Ergebnisse, Tests und Abweichungen zwischen Code und Entwurf.

Ohne Verbindung zur App geht es mit dem ZIP aus „Export“.

## Dokumentation

| Datei | Inhalt |
| --- | --- |
| [docs/plan.md](docs/plan.md) | Ziel, Schritte und Tech-Stack |
| [docs/entwurfsmodell.md](docs/entwurfsmodell.md) | Woraus ein Entwurf besteht |
| [schema/design.schema.json](schema/design.schema.json) | Dasselbe als JSON Schema |
| [docs/github-import.md](docs/github-import.md) | Wie aus einem bestehenden Repository ein Entwurf wird |
| [docs/benutzer-und-freigaben.md](docs/benutzer-und-freigaben.md) | Konten, Rechte und öffentliche Links |
| [docs/eigene-regeln.md](docs/eigene-regeln.md) | Eigene `.md`-Dateien als feste Vorgaben importieren |
| [docs/umsetzung.md](docs/umsetzung.md) | Wie Claude Code Aufgaben holt und Ergebnisse meldet und wie Tests sie nachweisen |
| [docs/ki-und-mcp.md](docs/ki-und-mcp.md) | Wie die KI in der App und andere KI-Programme Entwürfe bauen |
| [docs/ausgabeformat.md](docs/ausgabeformat.md) | Welche `.md`-Dateien entstehen und wie sie aufgebaut sind |
| [docs/beispiel-link-sammlung](docs/beispiel-link-sammlung) | Ein Entwurf und sein Export |

## Lokal starten

Voraussetzungen: Rust, Node.js 22 und Postgres.

```sh
cd web && npm ci && npm run build && cd ..
cd server
DATABASE_URL=postgres://localhost/designer APP_PASSWORD=mindestens-12-zeichen INSECURE_COOKIES=1 cargo run
```

Die App läuft dann auf http://localhost:8080. Melde dich als `admin` mit diesem Passwort an. Für die Arbeit am Frontend zusätzlich `npm run dev` in `web/` starten, Vite leitet `/api` an den Server weiter.

| Variable | Bedeutung |
| --- | --- |
| `DATABASE_URL` | Verbindung zu Postgres. Die Tabellen legt der Server beim Start an. |
| `APP_PASSWORD` | Erstes Passwort des Kontos `admin`, mindestens 12 Zeichen. Nur nötig, solange kein Admin ein Passwort hat. |
| `GITHUB_TOKEN` | Optional. Damit können Admins auch private Repositories importieren. Ein Token mit Lesezugriff auf die gewünschten Repositories genügt. |
| `GITHUB_ACTIONS_TOKEN` | Optional. Damit können Admins Claude Code per Knopf [auf GitHub starten](docs/umsetzung.md#aus-der-app-starten). |
| `GEMINI_API_KEY` | Optional. Schaltet die KI in der App ein. |
| `GEMINI_MODEL` | Modell der KI, ohne Angabe `gemini-3.8-flash` |
| `AI_DAILY_LIMIT` | KI-Anfragen je Konto in 24 Stunden, ohne Angabe 30 |
| `PORT` | Port des Servers, ohne Angabe 8080 |
| `WEB_DIR` | Ordner mit dem gebauten Frontend, ohne Angabe `../web/dist` |
| `ENGINE_FILE` | Prüfregeln, Export und Werkzeuge als JavaScript, ohne Angabe `../web/dist-engine/engine.js`. Entsteht mit `npm run build`. |
| `INSECURE_COOKIES` | `1` erlaubt die Anmeldung ohne HTTPS, nur für die lokale Entwicklung |

## Prüfen

```sh
cd web && npm run check      # Typen und Tests des Frontends
cd importer && cargo test    # Import aus Repositories
cd server && cargo test      # braucht DATABASE_URL und `npm run build` in web und legt eigene Test-Datenbanken an
cd web && APP_PASSWORD=… npm run bench   # misst einen Entwurf mit 1.000 Elementen, die App muss laufen
```

Für den Betrieb baut das `Dockerfile` Frontend und Server in ein Image. Der Healthcheck ist `/healthz`.
