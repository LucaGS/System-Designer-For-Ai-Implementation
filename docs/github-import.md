# Import aus einem GitHub-Repository

Aus einem bestehenden Repository entsteht ein Entwurf, den man im Editor weiterbearbeitet. Der Import zeigt, was es schon gibt. Was sich ändern soll, plant man danach.

## Ablauf

```mermaid
flowchart LR
  A[GitHub-Adresse] --> B[Commit bestimmen und Archiv laden]
  B --> C[Code auswerten]
  C --> D[Entwurf und Hinweise]
  D --> E[Im Editor bearbeiten]
```

1. **Laden.** Der Server holt das Archiv über die GitHub-API. Ein privates Repository braucht ein Token mit Lesezugriff.
2. **Auswerten.** Feste Regeln lesen Projektdateien und Quellcode. Dieselbe Version ergibt immer denselben Entwurf, ohne KI und ohne API-Kosten.
3. **Ergänzen.** Zweck, Anforderungen und Aufgaben kommen von Hand oder von einer [KI](ki-und-mcp.md) dazu. Die KI im Editor kennt nur den Entwurf. Claude Code kennt auch den Code, wenn man es im Ordner des Repositories über MCP verbindet.

## Was woher kommt

| Teil des Entwurfs | Quelle |
| --- | --- |
| Name und Ziel | Name des Repositories, erster Absatz der README |
| Oberflächen und Dienste | `package.json`, `*.csproj`, `pom.xml`, `build.gradle`, `pyproject.toml`, `requirements.txt`, `composer.json`, `Cargo.toml`, `go.mod` |
| Datenbanken und fremde Systeme | Bekannte Pakete und Images aus Compose-Dateien, bei Diensten auch Adressen wie `https://api.…` im Code |
| Seiten einer Oberfläche | Dateinamen in SvelteKit, Next.js und Nuxt, vollständige Pfade in React Router und Vue Router |
| Schnittstellen | Routen in ASP.NET Core, Spring, FastAPI, Flask, Symfony, Express, Fastify, Hono, Koa, NestJS und Axum |
| Fachliche Objekte | EF Core, JPA, Doctrine, Prisma, sonst `CREATE TABLE` in SQL-Dateien |
| Befehle | Skripte mit bekannten Namen aus `package.json` wie `check`, `test` und `dev`, dazu der übliche Testbefehl von Cargo, Go, Maven, Gradle, .NET, pytest und PHPUnit |
| Aufrufe zwischen Bausteinen | Pfade im Code des einen, die zu Schnittstellen des anderen passen |
| Offene Fragen | Alles, was der Code nicht beantwortet, zum Beispiel was als Nächstes gebaut werden soll |

Datenobjekte liegen in ihrer Datenbank. Hat ein Dienst mehr als zwölf Schnittstellen, kommen sie nach dem ersten Teil ihres Pfades in Module, zum Beispiel alles unter `/api/trees` in `trees`. Jede Seite ist ein Modul ihrer Oberfläche, ab 13 Seiten werden sie genauso zusammengefasst.

Anforderungen, Entscheidungen und Aufgaben bleiben leer. Sie stehen nicht im Code, und erfundene Angaben würden später als Vorgabe in den Prompts landen.

## Bestehendes und Neues unterscheiden

Jeder importierte Baustein trägt in `origin.files` die Dateien, aus denen er stammt. Daraus folgt für den Export:

- Ein Baustein mit `origin` braucht nur dann eine Aufgabe, wenn er sich ändert.
- Prompts können unter „Vorher lesen“ die echten Dateien nennen.
- Der Export muss eine vorhandene `CLAUDE.md` erhalten und ergänzen, statt sie zu ersetzen.

`project.repository` hält den Commit fest, der zuletzt importiert oder abgeglichen wurde.

## Code und Entwurf abgleichen

Unter „Umsetzung“ vergleicht die App ein Repository mit dem Entwurf. Sie liest den Code genauso wie beim Import, ändert am Entwurf aber nichts von selbst. Bei jedem Unterschied entscheidet der Nutzer:

- **In den Entwurf übernehmen** oder **Aus dem Entwurf löschen:** Der Code hat recht. Nur diese eine Stelle ändert sich.
- **Code anpassen lassen:** Der Entwurf hat recht. Der Unterschied kommt in die Aufgabe „Code an den Entwurf anpassen“, die Claude Code nach der nächsten Freigabe bekommt.
- **Dasselbe wie:** Ein Baustein heißt im Code anders. Er übernimmt die Dateien als `origin` und wird beim nächsten Mal wiedererkannt.

Verglichen werden Bausteine, Schnittstellen nach Methode und Pfad, Felder, bei importierten Datenobjekten auch deren Typen, und Verbindungen, die nur der Code hat. Bausteine erkennt die App am Namen, an ihren Dateien, an gemeinsamen Schnittstellen oder daran, dass es auf beiden Seiten nur einen dieser Art gibt.

Teile, deren Aufgabe noch nicht umgesetzt ist, zählen nicht als Unterschied. Ein Baustein, den noch kein Import gefunden hat, wird nur als Hinweis genannt, weil auch der Import ihn übersehen haben kann. Regeln, Ein- und Ausgaben sowie Beschreibungen vergleicht die App nicht.

## Sicherheit

- Der Code wird nur gelesen, nie ausgeführt und nie auf die Platte geschrieben.
- Geladen wird nur von GitHub. Besitzer, Name und Branch werden geprüft, bevor sie in eine Adresse gelangen.
- Es gelten Obergrenzen für Archivgröße, entpackte Größe, Anzahl und Größe der Dateien.
- Befehle landen später in der `CLAUDE.md`. Aus dem Repository kommen dafür nur Ordnernamen aus harmlosen Zeichen und bekannte Skriptnamen, nie der Inhalt eines Skripts.
- `.env`-Dateien werden nicht gelesen. Standardwerte aus dem Code übernimmt der Import nicht, weil sie Zugangsdaten enthalten können.

## Grenzen

- Die Erkennung nutzt Muster statt vollständiger Parser. Ungewöhnlich geschriebener Code kann durchrutschen. Findet der Import bei einem Dienst gar keine Schnittstellen oder kein Datenmodell, steht das in den Hinweisen.
- Noch nicht erkannt werden Routen in Django, Laravel, Next.js, SvelteKit und Go sowie Datenmodelle in SQLAlchemy, Django, TypeORM und Drizzle.
- Fremde Systeme ohne bekanntes Paket findet der Import nur, wenn ihre Adresse mit `api` beginnt oder er sie kennt. In Oberflächen zählen nur bekannte Adressen, weil dort sonst oft der eigene Dienst steht.
- Relative Pfade in React Router und Vue Router sowie Seiten in Angular, Remix und Astro fehlen.
- Den [Vergleich mit dem Code](#code-und-entwurf-abgleichen) betreffen Seiten nicht.
- Bei Axum fehlen Präfixe aus `nest`, wenn der eingebundene Router in einer anderen Funktion oder Datei steht.

## Benutzen

In der Entwurfsliste die Adresse des Repositories einfügen. Eine Adresse mit `/tree/<branch>` importiert diesen Branch. Hinweise zu nicht Erkanntem erscheinen vor dem Öffnen.

Ohne App geht es auf der Kommandozeile:

```sh
cd importer
cargo run -- https://github.com/<besitzer>/<name> > entwurf.json
```

Statt der Adresse geht auch ein lokaler Ordner. Für private Repositories die Umgebungsvariable `GITHUB_TOKEN` setzen.

## Nächste Schritte

1. Verbindung zu GitHub in der App, damit private Repositories ohne `GITHUB_TOKEN` am Server gehen
2. Ausgewählte Dateien des Repositories an die KI im Editor geben
