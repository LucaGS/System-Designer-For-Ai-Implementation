# Link-Sammlung

Web-App, in der eine einzelne Person Links speichert, verschlagwortet und wiederfindet.

Der Entwurf steht in `docs/entwurf.md`, die Begründungen in `docs/entscheidungen.md`. IDs wie `REQ-1` oder `DEC-2` verweisen dorthin.

## Befehle

- Alles prüfen: `npm run check` (Typprüfung und Tests)
- Eine Testdatei: `npx vitest run test/links.test.ts`
- Starten: `npm run dev`, danach http://localhost:3000

## Übergreifende Entscheidungen

- SQLite ist Absicht, keine Übergangslösung (DEC-1).
- Das Frontend hat keinen Build-Schritt und kein Framework (DEC-2).
- Fehler der API haben immer die Form `{ "error": { "code": string, "message": string } }` (DEC-4).

## Abweichungen

Wenn eine Vorgabe im Entwurf nicht umsetzbar ist oder sich widerspricht, halte an und frage nach. Ändere den Entwurf nicht selbst.
