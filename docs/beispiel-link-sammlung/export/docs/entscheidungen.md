# Entscheidungen

## DEC-1 SQLite als Datenbank

- **Betrifft:** EL-4 SQLite-Datei
- **Grund:** Es gibt nur eine Person und einen Prozess. Eine Datei lässt sich ohne weiteren Dienst betreiben und sichern.
- **Verworfen:** Postgres. Weil es einen zweiten Dienst ohne Nutzen für diesen Fall bedeutet.

## DEC-2 Frontend ohne Framework und Build-Schritt

- **Betrifft:** EL-2 Weboberfläche
- **Grund:** Die Oberfläche besteht aus einer Seite. HTML, CSS und ein JavaScript-Modul reichen dafür aus.
- **Verworfen:** Svelte und React. Weil Werkzeuge und Abhängigkeiten den Umfang der Seite übersteigen.

## DEC-3 Eigene Suchspalte statt `LIKE` auf dem Titel

- **Betrifft:** EL-3 API-Server, EL-4 SQLite-Datei
- **Entstanden aus:** Q-1
- **Grund:** `LIKE` ignoriert in SQLite die Groß- und Kleinschreibung nur bei ASCII-Zeichen und findet `Übung` deshalb nicht mit `übung`. Der Server speichert Titel und URL zusätzlich mit `toLowerCase()` in einer Spalte `search_text` und sucht darin. Die URL steht dort in lesbarer Form, also `übung` statt `%C3%BCbung`, denn im Feld `url` ist sie kodiert.
- **Verworfen:** Volltextsuche mit FTS5. Weil die übliche Zerlegung in Wörter keine beliebigen Teilwörter findet.

## DEC-4 Einheitliches Fehlerformat

- **Betrifft:** EL-2 Weboberfläche, EL-3 API-Server
- **Grund:** Die Oberfläche zeigt jeden Fehler auf dieselbe Weise an. Die Form ist `{ "error": { "code": string, "message": string } }`, `message` ist Deutsch und für Nutzer lesbar.
- **Verworfen:** Nur Statuscodes. Weil die Oberfläche dann eigene Texte pflegen müsste.
