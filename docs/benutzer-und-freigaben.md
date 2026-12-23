# Benutzer und Freigaben

## Konten

Konten legt ein Admin auf der Seite „Benutzer“ an. Eine offene Registrierung gibt es nicht. Beim Anlegen entsteht ein Link, mit dem die Person ihr Passwort wählt. Er gilt sieben Tage und nur einmal. Die App verschickt keine E-Mails, der Admin gibt den Link selbst weiter. Auf demselben Weg bekommt jemand ein neues Passwort.

Ein gesperrtes Konto kann sich nicht mehr anmelden. Entwürfe, Freigaben und öffentliche Links dieser Person bleiben erhalten. Das eigene Konto kann ein Admin weder sperren noch herabstufen, damit immer ein Admin übrig bleibt.

Nach zehn falschen Passwörtern in einer Minute muss die Adresse warten, von der sie kamen. Alle fremden Geräte zusammen haben je Name hundert Versuche. Ein Browser, in dem man sich schon einmal angemeldet hat, zählt für sich, deshalb können Fremde niemanden aussperren, der dort weiterarbeitet.

Das erste Konto heißt `admin` und bekommt beim Start das Passwort aus `APP_PASSWORD`. Danach zählt nur noch das Passwort in der Datenbank. Hat kein Admin mehr Zugang, setzt `update users set password_hash = null where is_admin` in der Datenbank zusammen mit einem Neustart das älteste Admin-Konto wieder auf `APP_PASSWORD`.

## Rechte an einem Entwurf

Jeder Entwurf gehört der Person, die ihn angelegt oder importiert hat. Admins sehen fremde Entwürfe nicht.

| | Lesen | Ändern | Teilen und öffentlicher Link | Löschen |
| --- | --- | --- | --- | --- |
| Nur lesen | ja | | | |
| Bearbeiten | ja | ja | | |
| Verwalten | ja | ja | ja | |
| Besitzer | ja | ja | ja | ja |

Der Server prüft diese Rechte bei jeder Anfrage. Wer keinen Zugriff hat, bekommt dieselbe Antwort wie bei einem Entwurf, den es nicht gibt.

## Öffentlicher Link

Mit dem Link kann jeder den Entwurf ohne Konto lesen. Abgeschaltete Links bleiben ungültig, ein neuer hat eine andere Adresse. Bei importierten Entwürfen fehlen in der öffentlichen Ansicht die Adresse des Repositories und die Dateipfade, weil das Repository privat sein kann. Auch [eigene Regeln](eigene-regeln.md) fehlen dort. Wer den Entwurf mit seinem Konto lesen darf, sieht sie.

## Import mit `GITHUB_TOKEN`

Das Token gehört dem Betreiber der App. Deshalb nutzen es nur Importe von Admins. Alle anderen können öffentliche Repositories importieren.

## KI und Schlüssel

Wer einen Entwurf bearbeiten darf, darf dafür auch die KI im Editor benutzen, begrenzt durch `AI_DAILY_LIMIT` je Konto. Mit einem Schlüssel aus „Mein Konto“ arbeiten Programme mit den Rechten dieses Kontos. Endet der Zugriff auf einen Entwurf, verfallen die Schlüssel, die nur für ihn galten. Mehr dazu in [KI und MCP](ki-und-mcp.md).
