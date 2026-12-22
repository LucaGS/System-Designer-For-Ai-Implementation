# Umsetzung mit Claude Code

Claude Code holt seine Aufgaben direkt aus der App und meldet dorthin zurück. Unter „Umsetzung“ sieht man, wie weit es ist.

## Ablauf

1. **Freigeben.** Die App hält den aktuellen Stand fest. Spätere Änderungen erreichen Claude Code erst mit der nächsten Freigabe. Fehler aus den [Regeln vor dem Export](entwurfsmodell.md#regeln-vor-dem-export) sperren die Freigabe.
2. **Verbinden.** Die App erzeugt einen Schlüssel und den Befehl, der Claude Code damit verbindet.
3. **Umsetzen.** „Setze die nächste Aufgabe um.“ genügt. Claude Code bekommt die Aufgabe zusammen mit dem Auszug aus dem Entwurf, den sie braucht.
4. **Antworten.** Rückfragen erscheinen bei der Aufgabe, die so lange wartet. Die Antwort steht danach auch bei den Fragen des Entwurfs.
5. **Abnehmen** oder noch einmal umsetzen lassen.

## Stand einer Aufgabe

| Stand | Bedeutung |
| --- | --- |
| Bereit | Freigegeben, und alle Aufgaben davor sind umgesetzt |
| In Arbeit | Claude Code hat sie geholt |
| Wartet auf deine Antwort | Eine Rückfrage ist offen |
| Gemeldet | Claude Code nennt für jedes Kriterium einen Nachweis. Geprüft hat ihn niemand. |
| Abgenommen | Der Nutzer hat sie übernommen |

Eine gemeldete Aufgabe genügt, damit die nächste beginnen kann. So lassen sich mehrere am Stück umsetzen.

Zu jeder Aufgabe gehört eine Prüfsumme über alles, was sie betrifft: Ziel, Vorgaben, Kriterien, die gebauten Bausteine und die Entscheidungen dazu. Weicht sie vom heutigen Entwurf ab, weist die App darauf hin.

Der Stand liegt in eigenen Tabellen und nicht im Entwurf. „Rückgängig“ im Editor ändert ihn also nicht.

## Werkzeuge

Der Server steht unter `/mcp/build`, getrennt von dem zum [Entwerfen](ki-und-mcp.md).

| Werkzeug | Wirkung |
| --- | --- |
| `next_task` | Liefert die nächste Aufgabe und trägt sie als begonnen ein. Eine begonnene kommt zuerst, damit eine neue Sitzung dort weitermacht. |
| `read_file` | Liefert die Dateien, die für alle Aufgaben gelten, etwa `CLAUDE.md` und eigene Regeln |
| `report_task` | Meldet eine Aufgabe, mit einem Nachweis für jedes Kriterium |
| `ask_question` | Stellt eine Rückfrage |

Zwei Sitzungen gleichzeitig am selben Entwurf bekommen dieselbe begonnene Aufgabe.

## Sicherheit

- Ein Schlüssel zum Umsetzen reicht nur für die Aufgaben eines Entwurfs. Er kann den Entwurf nicht ändern, also auch kein Kriterium anpassen, statt es zu erfüllen.
- Aufgaben werden auf dem Rechner des Nutzers zu Anweisungen. Deshalb liefert der Server nur, was der Besitzer des Schlüssels selbst freigegeben hat, und nichts, was jemand anderes mit Zugriff auf den Entwurf freigibt.
