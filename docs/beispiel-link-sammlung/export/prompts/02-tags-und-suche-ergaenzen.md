---
task: TASK-2
dependsOn: [TASK-1]
builds: [EL-3, EL-4, EL-5, EL-6]
criteria: [AC-2.1, AC-2.2, AC-3.1, AC-3.2]
decisions: [DEC-1, DEC-3, DEC-4]
---

# Tags und Suche ergänzen

## Ziel

Links lassen sich mit Tags speichern, nach einem Tag filtern und durchsuchen.

## Vorher lesen

- `docs/entwurf.md`: REQ-2, REQ-3, EL-3, EL-4, EL-5, EL-6
- `docs/entscheidungen.md`: DEC-1, DEC-3, DEC-4

## Vorgaben

- Diese Aufgabe baut EL-6 Tag und erweitert EL-3 API-Server, EL-4 SQLite-Datei und EL-5 Link. Namen, Ein- und Ausgaben, Felder und Regeln stehen im Entwurf. Schränkt ein Punkt unten sie für diese Aufgabe ein, gilt der Punkt.
- Erweitere `POST /api/links` um `tags` und `GET /api/links` um `tag` und `q`. Ergänze `GET /api/tags` (EL-3).
- Link und Tags werden zusammen gespeichert oder gar nicht (EL-4).
- Die Suche nutzt die Spalte `search_text`. `%` und `_` in der Eingabe sind normale Zeichen. Auch eine Adresse mit kodierten Zeichen, die aus der Liste kopiert ist, findet ihren Link (AC-3.1).
- Links aus einer Datenbank von TASK-1 bleiben erhalten und sind danach auffindbar (EL-4).

## Nicht Teil dieser Aufgabe

Die Weboberfläche (TASK-3). Tags lassen sich nachträglich weder ändern noch löschen.

## Fertig, wenn

Prüfe jeden Punkt mit einem Test, der die ID im Namen trägt, zum Beispiel `AC-2.1` oder, wo das nicht geht, `ac_2_1`. Wo kein automatischer Test möglich ist, beschreibe, wie du ihn geprüft hast.

- [ ] **AC-2.1** Ein Link kann beim Speichern beliebig viele Tags bekommen. `Rust`, ` rust ` und `RUST` ergeben denselben Tag.
- [ ] **AC-2.2** Die Liste lässt sich auf einen Tag einschränken.
- [ ] **AC-3.1** Die Suche findet Teilwörter in Titel und URL ohne Rücksicht auf Groß- und Kleinschreibung, auch bei Umlauten.
- [ ] **AC-3.2** Suche und Tag-Filter lassen sich kombinieren.

## Nachweis

Führe `npm run check` aus und zeige die Ausgabe. An den Tests aus TASK-1 ändert sich nur, dass `tags` in den Antworten dazukommt.
