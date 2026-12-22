---
task: TASK-1
dependsOn: []
builds: [EL-3, EL-4, EL-5]
criteria: [AC-1.1, AC-1.2, AC-1.3]
decisions: [DEC-1, DEC-4]
---

# Links speichern und auflisten

## Ziel

Das Projekt ist eingerichtet, und über die API lassen sich Links speichern und auflisten.

## Vorher lesen

- `docs/entwurf.md`: REQ-1, EL-3, EL-4, EL-5
- `docs/entscheidungen.md`: DEC-1, DEC-4

## Vorgaben

- Richte das Projekt mit dem Stack aus dem Entwurf ein. `npm run check` und `npm run dev` funktionieren wie in `CLAUDE.md` beschrieben.
- Setze `POST /api/links` und `GET /api/links` um, vorerst ohne `tags`, `tag` und `q` (EL-3).
- Die Datenbankdatei und ihr Ordner entstehen beim ersten Start von selbst. Tests nutzen eine Datenbank im Speicher (EL-4).
- Die Eindeutigkeit der URL sichert die Datenbank, nicht nur eine Abfrage vor dem Speichern (AC-1.3).
- Haben zwei Links denselben Zeitstempel, steht der mit der höheren `id` zuerst (AC-1.1).

## Nicht Teil dieser Aufgabe

Tags und Suche (TASK-2) sowie die Weboberfläche (TASK-3).

## Fertig, wenn

Zu jedem Punkt gibt es einen Test, der die API über HTTP-Anfragen prüft und die ID im Namen trägt.

- [ ] **AC-1.1** Ein gespeicherter Link steht oben in `GET /api/links`.
- [ ] **AC-1.2** `ftp://example.com`, `kein-link` und ein Titel aus Leerzeichen ergeben jeweils `400 invalid_input`, und die Liste bleibt leer.
- [ ] **AC-1.3** `https://example.com` und `https://example.com/` nacheinander ergeben `201` und `409 duplicate_url`.

## Nachweis

Führe `npm run check` aus und zeige die Ausgabe. Starte danach den Server, speichere mit `curl` einen Link und zeige die Antwort.
