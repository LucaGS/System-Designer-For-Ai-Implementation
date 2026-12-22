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

- Der API-Server liefert die Seite unter `/` aus, ohne Framework und Build-Schritt (DEC-2).
- Die Seite enthält ein Formular für URL, Titel und Tags (mit Komma getrennt), ein Suchfeld, eine Tag-Auswahl und die Liste (EL-2).
- Titel, URLs und Tags werden als Text eingefügt, nie als HTML (EL-2).
- Trifft die Antwort auf eine ältere Suche verspätet ein, überschreibt sie das neuere Ergebnis nicht (AC-4.1).
- Die Seite ist mit der Tastatur bedienbar und auf 375 Pixel Breite ohne seitliches Scrollen nutzbar (EL-2).

## Nicht Teil dieser Aufgabe

Änderungen an der API. Falls eine nötig scheint, halte an und frage nach.

## Fertig, wenn

Prüfe diese Punkte im laufenden Browser.

- [ ] **AC-4.1** Ein neuer Link erscheint sofort oben, sein Tag in der Auswahl, und Suche und Filter ändern die Liste, jeweils ohne Neuladen.
- [ ] **AC-4.2** Beim Speichern einer vorhandenen URL steht die Meldung der API am Formular, und die Eingaben sind noch da.
- [ ] Ein Link mit dem Titel `<img src=x onerror=alert(1)>` erscheint als Text (EL-2).

## Nachweis

Führe `npm run check` aus und zeige die Ausgabe. Zeige je einen Screenshot der Liste und der Fehlermeldung. Wenn du keinen Browser steuern kannst, sag das und beschreibe, was von Hand zu prüfen ist.
