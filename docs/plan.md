# Plan

**Ziel der ersten Version:** Ein Entwickler zeichnet seine Software als Diagramm, die KI hilft beim Ausarbeiten, und am Ende lädt er `.md`-Dateien herunter, die Claude Code umsetzt. Zunächst gibt es nur einen Nutzer, eine spätere Veröffentlichung soll möglich bleiben.

## Schritte

1. **Entwurfsmodell und Ausgabeformat festlegen.** Ergebnis: dieses Verzeichnis und das Schema.
2. **Diagramm-Editor bauen.** Elemente anlegen, verbinden, beschreiben und speichern, noch ohne KI. Dazu ein einfacher Passwortschutz und ein Test mit 1.000 Elementen, der zeigt, ob der Editor flüssig läuft.
3. **KI und Export ergänzen.** Gemini baut am Entwurf, findet Lücken und stellt Rückfragen. Der Nutzer nimmt die Änderungen an oder lehnt sie ab. Danach erzeugt die App die `.md`-Dateien für Claude Code. Andere KI-Programme arbeiten über [MCP](ki-und-mcp.md) an denselben Entwürfen.
4. **Umsetzung begleiten.** Claude Code [holt freigegebene Aufgaben aus der App](umsetzung.md), stellt Rückfragen und meldet Ergebnisse. Tests aus GitHub Actions zeigen, welche Kriterien erfüllt sind, und der [Vergleich mit dem Code](github-import.md#code-und-entwurf-abgleichen), wo er abweicht.

Vor Schritt 3 bekommt der Editor vier [Ebenen](entwurfsmodell.md#ebenen), vom Gesamtbild bis zum einzelnen Datenfeld. KI und Export bauen darauf auf.

Dazu kommt der [Import aus einem GitHub-Repository](github-import.md), damit man auch bestehende Software weiter planen kann.

## Tech-Stack

| Teil | Wahl | Grund |
| --- | --- | --- |
| Frontend | Svelte 5, TypeScript, Svelte Flow | Gezielte Aktualisierung ohne virtuelles DOM; die Diagramm-Bibliothek stammt vom Team hinter React Flow |
| Backend | Rust mit Axum | Geringer Speicherbedarf und hohe Geschwindigkeit |
| KI | Gemini, Modell einstellbar | Eigener Schlüssel des Betreibers |
| Datenbank | Postgres | Trägt auch eine spätere Veröffentlichung mit vielen Nutzern |
| Betrieb | Railway, ein App-Dienst und ein Postgres-Dienst | Der Rust-Server liefert das gebaute Frontend mit aus |

Ein Entwurf wird als ein JSONB-Dokument gespeichert. Jeder Entwurf gehört einem Konto und lässt sich mit anderen teilen, siehe [Benutzer und Freigaben](benutzer-und-freigaben.md).

Svelte Flow reicht für große Entwürfe aus. In einem Test mit 1.000 Elementen und rund 1.900 Verbindungen, gemessen in einem Browser ohne Grafikkarte, lief der Editor herangezoomt mit 60 Bildern pro Sekunde und mit allen Elementen im Bild mit 33 bis 40. Eine eigene Darstellung per Canvas oder WebGL ist deshalb nicht nötig. Der Test lässt sich mit `npm run bench` wiederholen.

## Nicht in der ersten Version

Gleichzeitiges Bearbeiten in Echtzeit und das direkte Starten von Claude Code aus der App.
