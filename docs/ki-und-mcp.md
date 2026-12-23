# KI und MCP

Eine KI kann einen Entwurf auf zwei Wegen bauen: im Editor mit Gemini oder von außen mit einem Programm wie Claude Code. Beide benutzen dieselben Werkzeuge und können deshalb dasselbe.

| Werkzeug | Wirkung |
| --- | --- |
| `read_design` | Liest den Entwurf mit allen IDs und den eigenen Regeln |
| `check_design` | Nennt, was vor dem Export fehlt |
| `read_export` | Liest die erzeugten Dateien für Claude Code |
| `update_project` | Ziel, Zielgruppe, Stack, Befehle |
| `save_requirements`, `save_elements`, `save_relations`, `save_decisions`, `save_questions`, `save_tasks` | Legen Einträge an oder ändern sie |
| `remove_items` | Löscht Einträge samt Verweisen |

Jeder Aufruf ändert nur, was er nennt. Enthält er einen Fehler, ändert er nichts, und die KI erfährt den Grund. Die eigenen [Regeln](eigene-regeln.md) kann keine KI ändern.

## KI im Editor

Die KI arbeitet an einer Kopie. Danach zeigt der Editor alle Änderungen, und der Nutzer übernimmt sie oder lehnt sie ab. Das Übernehmen ist ein Schritt und lässt sich rückgängig machen. Fragen der KI und die Antworten darauf stehen danach im Plan des Entwurfs. Das Gespräch selbst wird nicht gespeichert.

- **Einrichten:** `GEMINI_API_KEY` auf dem Server setzen. Mit `GEMINI_MODEL` lässt sich ein anderes Modell wählen.
- **Wer sie nutzen darf:** alle Konten, die den Entwurf bearbeiten dürfen, je Konto 30 Anfragen in 24 Stunden (`AI_DAILY_LIMIT`). Eine Anfrage kann viele Schritte umfassen. Die verbrauchten Tokens stehen in der Tabelle `ai_requests`.
- **Datenschutz:** Nachricht, Entwurf und Regeln gehen an Google. Ohne aktivierte Abrechnung [darf Google die Inhalte zur Verbesserung seiner Produkte nutzen](https://ai.google.dev/gemini-api/docs/pricing).
- **Grenze:** Entwürfe über 400 KB lehnt die KI ab, weil jeder Schritt den ganzen Entwurf mitschickt.

### Wenn die KI nicht antwortet

Der Editor zeigt den Grund an, und die Nachricht bleibt im Eingabefeld stehen. Am Entwurf ändert sich dabei nichts, auch wenn die KI schon mehrere Schritte gemacht hatte.

| Meldung | Was hilft |
| --- | --- |
| Der Schlüssel ist ungültig oder gesperrt | `GEMINI_API_KEY` auf dem Server prüfen |
| Das Modell gibt es nicht | `GEMINI_MODEL` prüfen oder entfernen |
| Das Kontingent ist ausgeschöpft | Später noch einmal versuchen oder bei Google die Abrechnung aktivieren |
| Die KI ist nicht erreichbar | Gleich noch einmal versuchen. Die App hat es dann schon dreimal in zwölf Sekunden versucht, ebenso beim Kontingent. |
| Die Anfrage wurde nicht angenommen | Der Grund steht im Protokoll des Servers |
| Die Antwort wurde zu lang, oder die KI ist nicht fertig geworden | Einen kleineren Teil des Entwurfs bearbeiten lassen |
| Die KI hat die Anfrage abgelehnt | Anders formulieren |
| Keine verwendbare Antwort | Noch einmal versuchen |

## MCP-Server

Der Server steht unter `/mcp` und spricht Streamable HTTP. Unter „Mein Konto“ erstellt man einen Schlüssel und bekommt den fertigen Befehl für Claude Code:

```sh
claude mcp add --transport http system-designer https://…/mcp --header "Authorization: Bearer sysd_…"
```

Zusätzlich zu den Werkzeugen oben gibt es dort `list_designs` und `create_design`. Ein Schlüssel hat die Rechte seines Kontos und lässt sich auf einen Entwurf begrenzen. Gespeichert wird nur sein Hash.

Änderungen über MCP gelten sofort. Ist der Entwurf im Editor offen und dort nichts ungespeichert, erscheinen sie nach wenigen Sekunden, und „Rückgängig“ stellt den vorigen Stand wieder her. Bei geschlossenem Editor gibt es kein Zurück.

## Warum der Server JavaScript ausführt

Prüfregeln, Export und Werkzeuge braucht der Editor im Browser und die KI auf dem Server. Damit es nur eine Fassung gibt, sind sie in TypeScript geschrieben (`web/src/lib`), und der Server führt sie mit der eingebetteten Engine QuickJS aus. Sie bekommt dort nur den Entwurf und den Aufruf, keinen Zugriff auf Netz oder Dateien.
