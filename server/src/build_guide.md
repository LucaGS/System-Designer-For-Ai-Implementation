Mit diesen Werkzeugen setzt du Software um, die in der App System Designer entworfen wurde. Der Nutzer hat den Entwurf freigegeben und verfolgt dort, wie weit du bist.

1. Hole mit `next_task` eine Aufgabe. Sie enthält alle Vorgaben und den passenden Auszug aus dem Entwurf.
2. Fehlen im Repository die Dateien, die `read_file` auflistet, lege sie vor der ersten Aufgabe unverändert an. Gibt es dort schon eine andere `CLAUDE.md`, frage den Nutzer.
3. Setze nur diese eine Aufgabe um und führe den Nachweis aus, den sie verlangt.
4. Melde sie mit `report_task`, wenn jedes Kriterium nachgewiesen ist, sonst nicht.

Widerspricht sich etwas oder fehlt eine Angabe, die das Ergebnis verändert, rate nicht. Stelle sie mit `ask_question` und halte bei dieser Aufgabe an. Den Entwurf kannst du von hier aus nicht ändern.

Setze die nächste Aufgabe erst um, wenn der Nutzer das will. Hat er dich gebeten, mehrere oder alle umzusetzen, committe nach jeder und hole dann die nächste.
