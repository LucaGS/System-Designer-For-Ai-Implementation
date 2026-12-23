# Umsetzung mit Claude Code

Claude Code holt seine Aufgaben direkt aus der App und meldet dorthin zurück. Unter „Umsetzung“ sieht man, wie weit es ist.

## Ablauf

1. **Freigeben.** Die App hält den aktuellen Stand fest. Spätere Änderungen erreichen Claude Code erst mit der nächsten Freigabe. Fehler aus den [Regeln vor dem Export](entwurfsmodell.md#regeln-vor-dem-export) sperren die Freigabe.
2. **Verbinden.** Die App erzeugt einen Schlüssel und den Befehl, der Claude Code damit verbindet.
3. **Umsetzen.** „Setze die nächste Aufgabe um.“ genügt. Claude Code bekommt die Aufgabe zusammen mit dem Auszug aus dem Entwurf, den sie braucht.
4. **Antworten.** Rückfragen erscheinen bei der Aufgabe, die so lange wartet. Die Antwort steht danach auch bei den Fragen des Entwurfs.
5. **Abnehmen** oder noch einmal umsetzen lassen.
6. **Abgleichen.** Nach Änderungen von Hand zeigt der [Vergleich mit dem Code](github-import.md#code-und-entwurf-abgleichen), wo er vom Entwurf abweicht.

## Stand einer Aufgabe

| Stand | Bedeutung |
| --- | --- |
| Bereit | Freigegeben, und alle Aufgaben davor sind umgesetzt |
| In Arbeit | Claude Code hat sie geholt |
| Wartet auf deine Antwort | Eine Rückfrage ist offen |
| Gemeldet | Claude Code nennt für jedes Kriterium einen Nachweis |
| Tests schlagen fehl | Ein Test zu einem Kriterium der Aufgabe ist im letzten Testlauf rot |
| Abgenommen | Der Nutzer hat sie übernommen |

Eine gemeldete Aufgabe genügt, damit die nächste beginnen kann. So lassen sich mehrere am Stück umsetzen.

Zu jeder Aufgabe gehört eine Prüfsumme über alles, was sie betrifft: Ziel, Vorgaben, Kriterien, die gebauten Bausteine und die Entscheidungen dazu. Weicht sie vom heutigen Entwurf ab, weist die App darauf hin.

Der Stand liegt in eigenen Tabellen und nicht im Entwurf. „Rückgängig“ im Editor ändert ihn also nicht.

## Auf GitHub umsetzen lassen

Statt auf dem eigenen Rechner kann Claude Code in GitHub Actions arbeiten. Unter „Auf GitHub umsetzen lassen“ stehen die Schritte zum Einrichten und danach der Link zum Starten. Ist der Server dafür eingerichtet, startet ein Knopf in der App den Lauf und zeigt, wie weit er ist.

- Ein Lauf setzt genau eine Aufgabe um und öffnet einen Pull Request. Merged wird er vom Nutzer.
- Solange der Pull Request einer Aufgabe offen ist, startet kein weiterer Lauf, weil die nächste Aufgabe deren Code braucht.
- Rückfragen erscheinen wie sonst in der App. Nach der Antwort startet man den Ablauf noch einmal.
- Der Ablauf braucht die Claude-App für GitHub. Mit dem Token, das GitHub Actions selbst vergibt, würden für den Pull Request keine Tests laufen.
- Der Lauf bekommt den Schlüssel für Testergebnisse nicht. Dateien unter `.github/workflows` kann er nicht ändern, weil der Claude-App dieses Recht fehlt. Was die Tests prüfen, bestimmt er trotzdem selbst, deshalb gehören sie zur Durchsicht des Pull Requests.

### Aus der App starten

Dafür braucht der Server ein eigenes GitHub-Token:

1. Auf GitHub ein [Token mit einzelnen Rechten](https://github.com/settings/personal-access-tokens/new) anlegen. Unter „Repository access“ „Only select repositories“ wählen und nur die gewünschten Repositories ankreuzen.
2. Unter „Permissions“ für „Repositories“ das Recht „Actions“ auf „Read and write“ stellen. „Metadata“ kommt von selbst dazu, mehr ist nicht nötig.
3. Das Token auf dem Server als `GITHUB_ACTIONS_TOKEN` eintragen.

Danach steht unter „Umsetzung“ der Knopf „Claude starten“.

- Das Token kann in den gewählten Repositories Abläufe starten, abbrechen und ihre Protokolle lesen. Dateien im Repository liest oder ändert es nicht. Den Code ändert weiterhin nur die Claude-App für GitHub. Die App startet damit nur den Ablauf `claude-umsetzung.yml` auf dem Standard-Branch.
- Den Knopf sehen nur Admins, weil das Token dem Betreiber gehört. Sie müssen den Stand außerdem selbst freigegeben haben.
- Läuft schon eine Aufgabe, startet kein zweiter Lauf.
- Das Token steht nur in der Umgebung des Servers, nicht in der Datenbank. Ohne es bleibt der Start auf GitHub.

## Nachweise aus Tests

Was Claude Code meldet, prüft niemand. Deshalb kann GitHub Actions die Testergebnisse an die App schicken. Unter „Tests aus GitHub verbinden“ stehen der Befehl für den Schlüssel und ein Auftrag, mit dem Claude Code den Workflow einrichtet.

- Der Workflow schickt Berichte im Format JUnit-XML an `POST /api/test-report`. Fast jedes Testwerkzeug kann sie schreiben.
- Ein Test gehört zu einem Kriterium, wenn dessen ID in seinem Namen steht, als `AC-1.1` oder `ac_1_1`.
- Ein Kriterium ist erfüllt, wenn mindestens ein Test dazu bestanden ist und keiner fehlschlägt. Übersprungene Tests beweisen nichts.
- Es zählt der letzte Lauf, egal auf welchem Branch. Endet ein älterer Lauf später, ändert er nichts.
- Schlägt ein Test fehl, zeigt das Diagramm es an den Bausteinen, die das Kriterium erfüllen sollen, und an allem, worin sie liegen. „Noch einmal umsetzen“ gibt Claude Code die Namen der roten Tests mit.

Ob ein Test wirklich prüft, was das Kriterium verlangt, erkennt die App nicht.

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
- Der Schlüssel für Testergebnisse ist ein eigener und liegt als Secret in GitHub. Der Schlüssel von Claude Code kann keine Testergebnisse melden. Wer den Workflow ändern darf, kann sie trotzdem fälschen, Claude Code also auch, wenn es dort Schreibrechte hat.
- Aufgaben werden auf dem Rechner des Nutzers zu Anweisungen. Deshalb liefert der Server nur, was der Besitzer des Schlüssels selbst freigegeben hat, und nichts, was jemand anderes mit Zugriff auf den Entwurf freigibt. Aus demselben Grund beantwortet nur diese Person die Rückfragen, und Namen fehlgeschlagener Tests kommen nur aus Berichten, die mit ihrem Schlüssel gesendet wurden.
