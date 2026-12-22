# Eigene Regeln

Feste Vorgaben, zum Beispiel für Design oder Clean Code, importiert man als `.md`-Dateien. Der Knopf „Regeln“ in der Kopfzeile des Editors öffnet sie. Dort lassen sie sich auch umbenennen, bearbeiten, entfernen und aus einem anderen Entwurf kopieren.

## Gespeichert im Entwurf

Regeln stehen als `rules` im Entwurf, mit ID, Dateiname und Inhalt. Rückgängig, Speichern und Freigaben gelten deshalb auch für sie. Beim Kopieren aus einem anderen Entwurf entsteht eine eigene Fassung. Spätere Änderungen am Original wirken sich nicht aus, bis man erneut kopiert.

- Der Import übernimmt den Inhalt unverändert, auch Kopfdaten zwischen `---`.
- Eine Datei mit bekanntem Namen ersetzt den Inhalt der Regel. Die ID bleibt.
- Zeichen, die in Dateinamen Probleme machen, werden durch `-` ersetzt. `entwurf.md` ist für den Export reserviert und wird zu `entwurf-regeln.md`.
- Erlaubt sind 50 Regeln je Entwurf und 60.000 Zeichen je Regel, gespeichert als UTF-8.

## Wirkung

Sie gelten an zwei Stellen:

1. Die KI in der App und KI-Programme am [MCP-Server](ki-und-mcp.md) bekommen die Regeln beim Entwerfen. Widerspricht eine Regel dem Entwurf, sollen sie nachfragen. Ändern können sie keine Regel, dafür gibt es kein Werkzeug.
2. Der Export legt jede Regel unverändert unter `.claude/rules/` ab. [Claude Code lädt diesen Ordner von selbst](https://code.claude.com/docs/en/memory).

Ohne weitere Angabe gilt eine Regel immer. Mit `paths` in den Kopfdaten lädt Claude Code sie nur, wenn es mit passenden Dateien arbeitet:

```markdown
---
paths:
  - "web/**/*.svelte"
---

# Design

- Abstände sind Vielfache von 4 Pixeln.
```

## Wer sie sieht

Alle, die den Entwurf mit ihrem Konto lesen dürfen. Im öffentlichen Link fehlen die Regeln, weil sie intern sein können.
