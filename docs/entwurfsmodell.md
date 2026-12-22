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
| `rules` | Welche eigenen Vorgaben gelten, etwa für Design oder Code-Stil? | `RULE-1` |

Operationen und Felder haben eigene IDs, die den Baustein nennen, in dem sie entstanden sind: `OP-3.1` und `F-5.3`. Entscheidungen können damit auch ein einzelnes Feld betreffen.

IDs bleiben stabil: Beim Umbenennen ändern sie sich nicht, und nach dem Löschen wird keine neu vergeben. Dafür merkt sich `counters` die zuletzt vergebene Nummer je Präfix. Deshalb steckt die Art eines Bausteins in `kind` und nicht in der ID.

## Bausteine

| `kind` | Bedeutung | Besondere Angaben |
| --- | --- | --- |
| `actor` | Person oder Rolle, die das System nutzt | |
| `ui` | Oberfläche | |
| `service` | Laufender Teil mit eigener Logik | `operations` |
| `datastore` | Datenbank oder Dateispeicher | |
| `external` | Fremdes System | `operations` |
| `module` | Teil eines Dienstes oder einer Oberfläche | `operations` |
| `entity` | Fachliches Objekt mit Daten | `fields` |

Beziehungen haben die Art `uses`, `calls`, `reads`, `writes` oder `references`. Bei `references` zwischen zwei `entity`-Bausteinen gibt `cardinality` die Anzahl an.

`from` und `to` nennen einen Baustein oder `SYSTEM`. `SYSTEM` steht für die ganze Software, wenn noch nicht feststeht, welcher Teil gemeint ist.

## Ebenen

Derselbe Entwurf lässt sich unterschiedlich genau betrachten. Man öffnet einen Baustein per Doppelklick und geht über die Pfadzeile zurück.

| Ebene | Zeigt |
| --- | --- |
| 1 Kontext | Die Software als ein Kasten, dazu Akteure und Fremdsysteme |
| 2 Bausteine | Oberflächen, Dienste und Datenspeicher |
| 3 Innenleben | Module und Operationen eines Dienstes, Bereiche einer Oberfläche, Datenobjekte eines Speichers |
| 4 Datenfelder | Felder eines Datenobjekts, Ein- und Ausgaben einer Operation |

Gespeichert wird nur, worin ein Baustein liegt: `parent` nennt bei einem `module` den Dienst oder die Oberfläche und bei einer `entity` den Datenspeicher. Alle anderen Bausteine liegen direkt in der Software. Fehlt `parent` bei einem `module` oder einer `entity`, ist der Baustein noch nicht zugeordnet. Module enthalten keine weiteren Module.

Liegen die Enden einer Beziehung tiefer als die gezeigte Ebene, zeichnet der Editor eine gestrichelte Linie zwischen den Bausteinen, in denen sie liegen. Diese Linien werden berechnet und nicht gespeichert.

Eine Ansicht mit `scope` hält fest, wie eine Ebene oder das Innere eines Bausteins angeordnet ist. Ohne `scope` ist sie eine freie Zusammenstellung quer über die Ebenen.

## Ein- und Ausgaben

`input` und `output` beschreiben eine Operation in Worten. `inputs` und `outputs` führen die einzelnen Werte auf. Verweist ein Wert mit `field` auf ein Feld, gelten dessen Typ und Regel, so stehen sie nur einmal im Entwurf. Aus diesen Verweisen folgt auch, welche Operationen eine Änderung an einem Feld betrifft.

## Ältere Entwürfe

Entwürfe mit `schemaVersion: 1` stellt der Editor beim Öffnen um. Aus der früheren Beziehung `stores` wird `parent`, und Operationen und Felder erhalten IDs. Gespeichert wird die neue Fassung mit der ersten Änderung.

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
4. Jeder Baustein außer `actor` und `external` wird von mindestens einer Aufgabe gebaut. Bausteine mit `origin` gibt es im Code schon, sie brauchen nur bei einer Änderung eine Aufgabe. Module gelten als gebaut, wenn der Baustein um sie herum gebaut wird.
5. Die Abhängigkeiten der Aufgaben enthalten keinen Kreis.
6. Es gibt keine offene Frage mit `blocking: true`.
7. Namen, Ziele, Begründungen, Kriterien und Nachweise sind ausgefüllt, und es gibt mindestens eine Aufgabe.

**Warnungen, der Export bleibt möglich:**

- Ein Baustein ohne `origin` erfüllt keine Anforderung, bei einem Modul auch nicht der Baustein, in dem es liegt.
- Eine Entscheidung nennt keine Alternativen.
- Eine Frage ist offen, blockiert aber nicht.
