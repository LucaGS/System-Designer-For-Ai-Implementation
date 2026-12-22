# Ausgabeformat

Der Export ist ein Ordner, dessen Inhalt man in ein leeres Repository legt. Nach einem Import kommt er in das bestehende Repository. Dort heißt die Datei `CLAUDE.md` dann `.claude/rules/entwurf.md`, damit sie eine vorhandene `CLAUDE.md` nicht ersetzt. Claude Code [lädt beide](https://code.claude.com/docs/en/memory). Ein vollständiges, von der App erzeugtes Beispiel steht in [`beispiel-link-sammlung/export`](beispiel-link-sammlung/export).

```text
CLAUDE.md                 lädt Claude Code in jeder Sitzung
.claude/rules/*.md       eigene Regeln, unverändert
docs/entwurf.md           Ziel, Anforderungen, Diagramm, Bausteine
docs/entscheidungen.md    Entscheidungen mit Begründung und Alternativen
prompts/01-….md           eine Datei je Aufgabe, in Reihenfolge
```

## Benutzung

Pro Prompt-Datei eine neue Claude-Code-Sitzung starten:

```text
Setze @prompts/01-links-speichern-und-auflisten.md um.
```

Nach jeder Aufgabe prüft man das Ergebnis und committet, bevor die nächste beginnt.

## Was in welche Datei gehört

**`CLAUDE.md`** enthält nur, was für jede Aufgabe gilt und nicht im Code steht: Befehle zum Prüfen, übergreifende Entscheidungen und den Verweis auf den Entwurf. Anthropic [empfiehlt höchstens 200 Zeilen](https://code.claude.com/docs/en/memory), weil die Datei in jeder Sitzung Kontext belegt. Den Entwurf nennt sie als Pfad in Backticks und bindet ihn nicht mit `@` ein, sonst würde er jedes Mal vollständig geladen.

**`docs/entwurf.md`** ist die lesbare Fassung des Entwurfs mit allen IDs.

**`docs/entscheidungen.md`** hält das Warum fest. Ohne diese Datei könnte Claude eine bewusste Entscheidung für ein Versehen halten.

**`prompts/NN-….md`** beschreibt genau eine Aufgabe.

## Aufbau einer Prompt-Datei

| Abschnitt | Inhalt | Quelle im Entwurf |
| --- | --- | --- |
| Kopfdaten | Aufgabe, Abhängigkeiten und alle verwendeten IDs | `tasks` |
| Ziel | Was danach funktioniert, in ein bis zwei Sätzen | `tasks.goal` |
| Vorher lesen | Betroffene Abschnitte im Entwurf | `tasks.builds`, `decisions.affects` |
| Vorgaben | Schnittstellen, Felder und Regeln mit ID, von Nachbarn nur die Schnittstelle | `elements`, `decisions` |
| Nicht Teil dieser Aufgabe | Was spätere Aufgaben übernehmen | `tasks.outOfScope` |
| Fertig, wenn | Kriterien, je Kriterium ein Test oder ein beschriebener Nachweis | `requirements.criteria` |
| Nachweis | Welche Befehle laufen und welche Ausgabe Claude zeigen soll | `tasks.verify` |

Die Kopfdaten sind für die App und für Menschen gedacht. Claude Code behandelt sie als normalen Text.

## Regeln für den Text

- Vorgaben beschreiben das Was und die Grenzen. Den Weg wählt Claude, außer eine Entscheidung legt ihn fest.
- Jede Vorgabe nennt ihre ID in Klammern.
- Jede Aufgabe hat eine Prüfung mit eindeutigem Ergebnis. [Anthropic empfiehlt das](https://code.claude.com/docs/en/best-practices), weil Claude Fehler dann selbst findet und behebt.
- Eine Aufgabe ist so groß, dass man ihr Ergebnis in einem Durchgang prüfen kann.
- Überschriften und feste Sätze sind Deutsch, alles andere steht in der Sprache des Entwurfs. Bezeichner im Code sind Englisch.
- Derselbe Entwurf ergibt immer denselben Text.
