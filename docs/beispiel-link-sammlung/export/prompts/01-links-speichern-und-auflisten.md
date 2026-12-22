---
task: TASK-1
dependsOn: []
builds: [EL-3, EL-4, EL-5]
criteria: [AC-1.1, AC-1.2, AC-1.3]
decisions: [DEC-1, DEC-3, DEC-4]
---

# Links speichern und auflisten

## Ziel

Das Projekt ist eingerichtet, und über die API lassen sich Links speichern und auflisten.

## Vorher lesen

- `docs/entwurf.md`: REQ-1, EL-3, EL-4, EL-5, EL-2, EL-6
- `docs/entscheidungen.md`: DEC-1, DEC-3, DEC-4

## Vorgaben

- Diese Aufgabe baut EL-3 API-Server, EL-4 SQLite-Datei und EL-5 Link. Namen, Ein- und Ausgaben, Felder und Regeln stehen im Entwurf. Schränkt ein Punkt unten sie für diese Aufgabe ein, gilt der Punkt.
- Von EL-2 Weboberfläche und EL-6 Tag zählt hier nur die Schnittstelle.
- Richte das Projekt mit dem Stack aus dem Entwurf ein. `npm run check` und `npm run dev` funktionieren wie in `CLAUDE.md` beschrieben (Stack).
- Setze `POST /api/links` und `GET /api/links` um, vorerst ohne `tags`, `tag` und `q`. Auch die Antworten enthalten noch keine `tags` (EL-3).
- Die Datenbankdatei und ihr Ordner entstehen beim ersten Start von selbst. Tests nutzen eine Datenbank im Speicher (EL-4).
- Die Eindeutigkeit der URL sichert die Datenbank, nicht nur eine Abfrage vor dem Speichern (AC-1.3).
- Haben zwei Links denselben Zeitstempel, steht der mit der höheren `id` zuerst (AC-1.1).

## Nicht Teil dieser Aufgabe

Tags und Suche (TASK-2) sowie die Weboberfläche (TASK-3).

## Fertig, wenn

Prüfe jeden Punkt mit einem Test, der die ID im Namen trägt. Wo kein automatischer Test möglich ist, beschreibe, wie du ihn geprüft hast.

- [ ] **AC-1.1** Ein Link mit gültiger http- oder https-URL und Titel wird gespeichert und steht danach oben in der Liste.
- [ ] **AC-1.2** `ftp://example.com`, `kein-link` und ein Titel aus Leerzeichen ergeben jeweils `400 invalid_input`, und es wird nichts gespeichert.
- [ ] **AC-1.3** Dieselbe URL lässt sich nicht zweimal speichern: `https://example.com` und danach `https://example.com/` ergeben `201` und `409 duplicate_url`.

## Nachweis

Führe `npm run check` aus und zeige die Ausgabe. Starte danach den Server, speichere mit `curl` einen Link und zeige die Antwort.
