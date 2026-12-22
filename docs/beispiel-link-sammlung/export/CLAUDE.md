# Link-Sammlung

Links an einem Ort speichern und in Sekunden wiederfinden.

Der Entwurf steht in `docs/entwurf.md`, die Begründungen in `docs/entscheidungen.md`. IDs wie `REQ-1` oder `TASK-1` verweisen dorthin oder auf die Aufgaben in `prompts/`.

## Befehle

- Alles prüfen (Typprüfung, Tests und Browser-Tests): `npm run check`
- Eine Testdatei prüfen: `npx vitest run test/links.test.ts`
- Starten, danach http://localhost:3000: `npm run dev`

## Entscheidungen

Das ist Absicht, auch wenn es anders ginge:

- SQLite als Datenbank (DEC-1)
- Frontend ohne Framework und Build-Schritt (DEC-2)
- Eigene Suchspalte statt `LIKE` auf dem Titel (DEC-3)
- Einheitliches Fehlerformat (DEC-4)

## Abweichungen

Wenn eine Vorgabe im Entwurf nicht umsetzbar ist oder sich widerspricht, halte an und frage nach. Ändere den Entwurf nicht selbst.
