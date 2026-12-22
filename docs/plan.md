# Plan

**Ziel der ersten Version:** Ein Entwickler zeichnet seine Software als Diagramm, die KI hilft beim Ausarbeiten, und am Ende lädt er `.md`-Dateien herunter, die Claude Code umsetzt. Zunächst gibt es nur einen Nutzer, eine spätere Veröffentlichung soll möglich bleiben.

## Schritte

1. **Entwurfsmodell und Ausgabeformat festlegen.** Ergebnis: dieses Verzeichnis und das Schema.
2. **Diagramm-Editor bauen.** Elemente anlegen, verbinden, beschreiben und speichern, noch ohne KI. Dazu ein einfacher Passwortschutz und ein Test mit 1.000 Elementen, der zeigt, ob der Editor flüssig läuft.
3. **KI und Export ergänzen.** Claude findet Lücken, stellt Rückfragen und schlägt Änderungen vor, die der Nutzer annimmt oder ablehnt. Danach erzeugt die App die `.md`-Dateien.

## Tech-Stack

| Teil | Wahl | Grund |
| --- | --- | --- |
| Frontend | Svelte 5, TypeScript, Svelte Flow | Gezielte Aktualisierung ohne virtuelles DOM; die Diagramm-Bibliothek stammt vom Team hinter React Flow |
| Backend | Rust mit Axum | Geringer Speicherbedarf und hohe Geschwindigkeit |
| Datenbank | Postgres | Trägt auch eine spätere Veröffentlichung mit vielen Nutzern |
| Betrieb | Railway, ein App-Dienst und ein Postgres-Dienst | Der Rust-Server liefert das gebaute Frontend mit aus |

Ein Entwurf wird als ein JSONB-Dokument gespeichert. Die Tabelle hat von Anfang an eine Besitzer-Spalte, damit Benutzerkonten später ohne Umbau der Daten möglich sind.

Läuft der Editor im Test mit 1.000 Elementen nicht flüssig, ersetzt eine Darstellung per Canvas oder WebGL die von Svelte Flow. Das Entwurfsmodell bleibt davon unberührt.

## Nicht in der ersten Version

Benutzerkonten, gemeinsames Bearbeiten, Import aus bestehendem Code und das direkte Starten von Claude Code aus der App.
