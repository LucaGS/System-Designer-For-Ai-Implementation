---
task: TASK-2
dependsOn: [TASK-1]
builds: [EL-3, EL-4, EL-6]
criteria: [AC-2.1, AC-2.2, AC-3.1, AC-3.2]
decisions: [DEC-3]
---

# Tags und Suche ergänzen

## Ziel

Links lassen sich mit Tags speichern, nach einem Tag filtern und durchsuchen.

## Vorher lesen

- `docs/entwurf.md`: REQ-2, REQ-3, EL-3, EL-5, EL-6
- `docs/entscheidungen.md`: DEC-3

## Vorgaben

- Erweitere `POST /api/links` um `tags` und `GET /api/links` um `tag` und `q`. Ergänze `GET /api/tags` (EL-3).
- Link und Tags werden zusammen gespeichert oder gar nicht (EL-4).
- Die Suche nutzt die Spalte `search_text` (DEC-3). `%` und `_` in der Eingabe sind normale Zeichen (AC-3.1).
- Links aus einer Datenbank von TASK-1 bleiben erhalten und sind danach auffindbar (EL-4).

## Nicht Teil dieser Aufgabe

Die Weboberfläche (TASK-3). Tags lassen sich nachträglich weder ändern noch löschen.

## Fertig, wenn

Zu jedem Punkt gibt es einen Test, der die ID im Namen trägt.

- [ ] **AC-2.1** `["Rust", " rust ", "RUST"]` ergibt am Link und in `GET /api/tags` genau einmal `rust`.
- [ ] **AC-2.2** `?tag=rust` liefert nur Links mit diesem Tag, und jeder zeigt weiterhin alle seine Tags.
- [ ] **AC-3.1** `?q=übung` findet den Titel `Übungen zu Rust`, und `?q=%25` findet nur Links, die ein Prozentzeichen enthalten.
- [ ] **AC-3.2** `?tag=rust&q=übung` liefert nur Links, auf die beides zutrifft.

## Nachweis

Führe `npm run check` aus und zeige die Ausgabe. Die Tests aus TASK-1 laufen unverändert weiter.
