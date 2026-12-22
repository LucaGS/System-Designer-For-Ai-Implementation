# Entwurf: Link-Sammlung

- **Ziel:** Links an einem Ort speichern und in Sekunden wiederfinden.
- **Für wen:** Eine einzelne Person auf dem eigenen Rechner.
- **Nicht enthalten:** Anmeldung, Browser-Erweiterung, Bearbeiten und Löschen von Links.
- **Stack:** Node.js 22, TypeScript, Hono, better-sqlite3, Vitest, Playwright.

## Anforderungen

### REQ-1 Links speichern

- **AC-1.1** Ein Link mit gültiger http- oder https-URL und Titel wird gespeichert und steht danach oben in der Liste.
- **AC-1.2** `ftp://example.com`, `kein-link` und ein Titel aus Leerzeichen ergeben jeweils `400 invalid_input`, und es wird nichts gespeichert.
- **AC-1.3** Dieselbe URL lässt sich nicht zweimal speichern: `https://example.com` und danach `https://example.com/` ergeben `201` und `409 duplicate_url`.

### REQ-2 Mit Tags ordnen

- **AC-2.1** Ein Link kann beim Speichern beliebig viele Tags bekommen. `Rust`, ` rust ` und `RUST` ergeben denselben Tag.
- **AC-2.2** Die Liste lässt sich auf einen Tag einschränken.

### REQ-3 Suchen

- **AC-3.1** Die Suche findet Teilwörter in Titel und URL ohne Rücksicht auf Groß- und Kleinschreibung, auch bei Umlauten.
- **AC-3.2** Suche und Tag-Filter lassen sich kombinieren.

### REQ-4 Im Browser bedienen

- **AC-4.1** Speichern, Filtern und Suchen funktionieren im Browser, ohne dass die Seite neu lädt.
- **AC-4.2** Fehlermeldungen der API stehen sichtbar am Formular, und die Eingaben bleiben erhalten.

## Diagramm

```mermaid
flowchart LR
  EL-1(["Nutzer"])
  EL-2["Weboberfläche"]
  EL-3["API-Server"]
  EL-4[("SQLite-Datei")]
  EL-1 -->|"bedient"| EL-2
  EL-2 -->|"HTTP und JSON"| EL-3
  EL-3 -->|"liest und schreibt"| EL-4
```

```mermaid
erDiagram
  EL-5["Link"] {
    integer id
    string url
    string title
    string[] tags
    string createdAt
  }
  EL-6["Tag"] {
    string name
  }
  EL-5 }o--o{ EL-6 : "hat"
```

## Bausteine

### EL-1 Nutzer (Akteur)

Speichert und sucht Links.

Verbindungen:

- EL-1 Nutzer → EL-2 Weboberfläche: bedient

### EL-2 Weboberfläche (Oberfläche)

Eine Seite mit Formular, Suchfeld, Tag-Auswahl und Liste. Erfüllt REQ-4.

Verbindungen:

- EL-1 Nutzer → EL-2 Weboberfläche: bedient
- EL-2 Weboberfläche → EL-3 API-Server: HTTP und JSON

### EL-3 API-Server (Dienst)

Prüft Eingaben, speichert Links und liefert die Weboberfläche aus. Erfüllt REQ-1, REQ-2 und REQ-3.

| ID | Operation | Eingabe | Erfolg | Fehler |
| --- | --- | --- | --- | --- |
| OP-3.1 | `POST /api/links` | { url, title, tags?: string[] } | 201 mit Link | `400 invalid_input`, `409 duplicate_url` |
| OP-3.2 | `GET /api/links` | Query tag?, q? | 200 mit Link[], neueste zuerst |  |
| OP-3.3 | `GET /api/tags` |  | 200 mit string[], alphabetisch |  |

- OP-3.1: Eingabe `url` (F-5.2), `title` (F-5.3), `tags` (optional, F-5.4). Ausgabe `id` (F-5.1), `url` (F-5.2), `title` (F-5.3), `tags` (F-5.4), `createdAt` (F-5.5).
- OP-3.2: Eingabe `tag` (optional, F-6.1), `q` (optional, string, Teilwort in Titel oder URL). Ausgabe `id` (F-5.1), `url` (F-5.2), `title` (F-5.3), `tags` (F-5.4), `createdAt` (F-5.5).
- OP-3.3: Ausgabe `name` (F-6.1).

Verbindungen:

- EL-2 Weboberfläche → EL-3 API-Server: HTTP und JSON
- EL-3 API-Server → EL-4 SQLite-Datei: liest und schreibt

### EL-4 SQLite-Datei (Datenspeicher)

Speichert alle Daten. Den Pfad gibt die Umgebungsvariable `DB_PATH` vor, sonst gilt `./data/links.db`. Erfüllt REQ-1, REQ-2 und REQ-3.

Verbindungen:

- EL-3 API-Server → EL-4 SQLite-Datei: liest und schreibt

### EL-5 Link (Datenobjekt)

Ein gespeicherter Link. Liegt in EL-4 SQLite-Datei. Erfüllt REQ-1.

| ID | Feld | Typ | Regel |
| --- | --- | --- | --- |
| F-5.1 | `id` | integer | Primärschlüssel |
| F-5.2 | `url` | string | normalisiert mit `new URL(url).href`, eindeutig |
| F-5.3 | `title` | string | ohne Leerraum am Rand, 1 bis 200 Zeichen |
| F-5.4 | `tags` | string[] | Namen der zugeordneten Tags, alphabetisch |
| F-5.5 | `createdAt` | string | ISO 8601 in UTC |

Verbindungen:

- EL-5 Link → EL-6 Tag: hat

### EL-6 Tag (Datenobjekt)

Ein Schlagwort, das mehrere Links teilen können. Liegt in EL-4 SQLite-Datei. Erfüllt REQ-2.

| ID | Feld | Typ | Regel |
| --- | --- | --- | --- |
| F-6.1 | `name` | string | ohne Leerraum am Rand, kleingeschrieben, 1 bis 40 Zeichen, eindeutig |

Verbindungen:

- EL-5 Link → EL-6 Tag: hat

## Geklärte Fragen

- **Q-1** Soll die Suche nach „übung“ auch „Übung“ finden? **Ja.** Daraus wurde DEC-3.
