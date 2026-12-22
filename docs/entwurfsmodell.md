# Entwurfsmodell

Ein Entwurf ist ein JSON-Dokument. Das Diagramm ist eine Ansicht darauf, die `.md`-Dateien sind ein Export daraus. Die genaue Form steht in [`schema/design.schema.json`](../schema/design.schema.json), ein vollständiges Beispiel in [`design.json`](beispiel-link-sammlung/design.json).

## Teile

| Teil | Frage, die er beantwortet | ID |
| --- | --- | --- |
| `project` | Was wird gebaut, für wen, womit und was ausdrücklich nicht? | keine |
| `requirements` | Was muss die Software können, und woran erkennt man das? | `REQ-1`, Kriterien `AC-1.1` |
| `elements` | Aus welchen Bausteinen besteht sie? | `EL-1` |
| `relations` | Wie hängen die Bausteine zusammen? | `REL-1` |
| `decisions` | Warum ist es so und nicht anders? | `DEC-1` |
| `questions` | Was ist noch offen, und was wurde geantwortet? | `Q-1` |
| `tasks` | In welchen Schritten setzt Claude es um? | `TASK-1` |
| `views` | Wo liegt welcher Baustein im Diagramm? | `VIEW-1` |

IDs bleiben stabil: Beim Umbenennen ändern sie sich nicht, und nach dem Löschen wird keine neu vergeben. Dafür merkt sich `counters` die zuletzt vergebene Nummer je Präfix. Deshalb steckt die Art eines Bausteins in `kind` und nicht in der ID.

## Bausteine

| `kind` | Bedeutung | Besondere Angaben |
| --- | --- | --- |
| `actor` | Person oder Rolle, die das System nutzt | |
| `ui` | Oberfläche | |
| `service` | Laufender Teil mit eigener Logik | `operations` |
| `datastore` | Datenbank oder Dateispeicher | |
| `external` | Fremdes System | `operations` |
| `entity` | Fachliches Objekt mit Daten | `fields` |

Beziehungen haben die Art `uses`, `calls`, `reads`, `writes`, `stores` oder `references`. Bei `references` zwischen zwei `entity`-Bausteinen gibt `cardinality` die Anzahl an.

## Herkunft aus bestehendem Code

Nach einem [Import](github-import.md) nennt `project.repository` das Repository und den Commit. `origin.files` nennt je Baustein die Dateien, aus denen er stammt. Fehlt `origin`, ist der Baustein neu und muss noch gebaut werden.

## Nachvollziehbarkeit

```mermaid
flowchart LR
  Q[Frage] -->|führt zu| D[Entscheidung]
  D -->|betrifft| E[Baustein]
  E -->|erfüllt| R[Anforderung]
  T[Aufgabe] -->|baut| E
  T -->|weist nach| A[Kriterium]
  R -->|hat| A
  T -->|wird zu| P[Prompt-Datei]
```

Von einer Prompt-Datei aus lässt sich so jede Vorgabe zurückverfolgen. In der Gegenrichtung zeigt die App bei einer Änderung, welche Prompts veraltet sind.

## Regeln vor dem Export

Das Schema prüft nur die Form und lässt leere Texte zu, damit sich ein unfertiger Entwurf speichern lässt. Diese Regeln prüft die App zusätzlich.

**Fehler, der Export ist gesperrt:**

1. Jede ID ist eindeutig, und jeder Verweis zeigt auf etwas Vorhandenes.
2. Jede Anforderung hat mindestens ein Kriterium.
3. Jedes Kriterium wird von mindestens einer Aufgabe nachgewiesen.
4. Jeder Baustein außer `actor` und `external` wird von mindestens einer Aufgabe gebaut. Bausteine mit `origin` gibt es im Code schon, sie brauchen nur bei einer Änderung eine Aufgabe.
5. Die Abhängigkeiten der Aufgaben enthalten keinen Kreis.
6. Es gibt keine offene Frage mit `blocking: true`.
7. Namen, Ziele, Begründungen und Kriterien sind ausgefüllt.

**Warnungen, der Export bleibt möglich:**

- Ein Baustein ohne `origin` erfüllt keine Anforderung.
- Eine Entscheidung nennt keine Alternativen.
- Eine Frage ist offen, blockiert aber nicht.
