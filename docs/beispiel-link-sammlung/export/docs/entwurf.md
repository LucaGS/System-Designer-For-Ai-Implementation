# Entwurf: Link-Sammlung

**Ziel:** Links an einem Ort speichern und in Sekunden wiederfinden.
**Für wen:** eine einzelne Person auf dem eigenen Rechner.
**Nicht enthalten:** Anmeldung, Browser-Erweiterung, Bearbeiten und Löschen von Links.
**Stack:** Node.js 22, TypeScript, Hono, better-sqlite3, Vitest.

## Anforderungen

### REQ-1 Links speichern

- **AC-1.1** Ein Link mit gültiger http- oder https-URL und Titel wird gespeichert und steht danach oben in der Liste.
- **AC-1.2** Bei ungültiger URL oder leerem Titel wird nichts gespeichert, und die Antwort nennt den Grund.
- **AC-1.3** Dieselbe URL lässt sich nicht zweimal speichern.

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
  EL-1([Nutzer]) -->|bedient| EL-2[Weboberfläche]
  EL-2 -->|HTTP und JSON| EL-3[API-Server]
  EL-3 -->|liest und schreibt| EL-4[(SQLite-Datei)]
```

```mermaid
erDiagram
  LINK }o--o{ TAG : "hat"
  LINK {
    integer id
    text url
    text title
    text createdAt
  }
  TAG {
    text name
  }
```

## Bausteine

### EL-1 Nutzer (`actor`)

Speichert und sucht Links.

### EL-2 Weboberfläche (`ui`)

Eine Seite mit Formular, Suchfeld, Tag-Auswahl und Liste. Erfüllt REQ-4.

### EL-3 API-Server (`service`)

Prüft Eingaben, speichert Links und liefert die Weboberfläche aus. Erfüllt REQ-1, REQ-2 und REQ-3.

| Operation | Eingabe | Erfolg | Fehler |
| --- | --- | --- | --- |
| `POST /api/links` | `{ url, title, tags?: string[] }` | `201` mit Link | `400 invalid_input`, `409 duplicate_url` |
| `GET /api/links` | Query `tag?`, `q?` | `200` mit `Link[]`, neueste zuerst | |
| `GET /api/tags` | | `200` mit `string[]`, alphabetisch | |

### EL-4 SQLite-Datei (`datastore`)

Speichert alle Daten. Den Pfad gibt die Umgebungsvariable `DB_PATH` vor, sonst gilt `./data/links.db`.

### EL-5 Link (`entity`)

| Feld | Typ | Regel |
| --- | --- | --- |
| `id` | integer | Primärschlüssel |
| `url` | string | normalisiert mit `new URL(url).href`, eindeutig |
| `title` | string | ohne Leerraum am Rand, 1 bis 200 Zeichen |
| `tags` | string[] | Namen der zugeordneten Tags, alphabetisch |
| `createdAt` | string | ISO 8601 in UTC |

### EL-6 Tag (`entity`)

| Feld | Typ | Regel |
| --- | --- | --- |
| `name` | string | ohne Leerraum am Rand, kleingeschrieben, 1 bis 40 Zeichen, eindeutig |

## Geklärte Fragen

- **Q-1** Soll die Suche nach `übung` auch `Übung` finden? **Ja.** Daraus wurde DEC-3.
