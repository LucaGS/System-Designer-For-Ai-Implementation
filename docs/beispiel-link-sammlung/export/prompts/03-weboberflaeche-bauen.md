---
task: TASK-3
dependsOn: [TASK-1, TASK-2]
builds: [EL-2]
criteria: [AC-4.1, AC-4.2]
decisions: [DEC-2, DEC-4]
---

# Weboberfläche bauen

## Ziel

Alle Funktionen der API sind auf einer Seite im Browser bedienbar.

## Vorher lesen

- `docs/entwurf.md`: REQ-4, EL-2, EL-3
- `docs/entscheidungen.md`: DEC-2, DEC-4

## Vorgaben

- Diese Aufgabe baut EL-2 Weboberfläche. Namen, Ein- und Ausgaben, Felder und Regeln stehen im Entwurf. Schränkt ein Punkt unten sie für diese Aufgabe ein, gilt der Punkt.
- Von EL-3 API-Server zählt hier nur die Schnittstelle.
- Der API-Server liefert die Seite unter `/` aus, ohne Framework und Build-Schritt (DEC-2).
- Die Seite enthält ein Formular für URL, Titel und Tags (mit Komma getrennt), ein Suchfeld, eine Tag-Auswahl und die Liste (EL-2).
- Titel, URLs und Tags werden als Text eingefügt, nie als HTML (EL-2).
- Trifft die Antwort auf eine ältere Suche verspätet ein, überschreibt sie das neuere Ergebnis nicht (AC-4.1).
- Die Seite ist mit der Tastatur bedienbar und auf 375 Pixel Breite ohne seitliches Scrollen nutzbar (EL-2).

## Nicht Teil dieser Aufgabe

Änderungen an der API. Falls eine nötig scheint, halte an und frage nach.

## Fertig, wenn

Prüfe jeden Punkt mit einem Test, der die ID im Namen trägt, zum Beispiel `AC-4.1` oder, wo das nicht geht, `ac_4_1`. Wo kein automatischer Test möglich ist, beschreibe, wie du ihn geprüft hast.

- [ ] **AC-4.1** Speichern, Filtern und Suchen funktionieren im Browser, ohne dass die Seite neu lädt.
- [ ] **AC-4.2** Fehlermeldungen der API stehen sichtbar am Formular, und die Eingaben bleiben erhalten.

## Nachweis

Führe `npm run check` aus und zeige die Ausgabe. Die Browser-Tests laufen mit Playwright darin mit. Zeige je einen Screenshot der Liste und der Fehlermeldung.
