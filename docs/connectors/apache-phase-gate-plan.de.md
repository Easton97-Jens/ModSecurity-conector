# Apache: Freigabe vor Weitergabe

**Sprache:** [English](apache-phase-gate-plan.md) | Deutsch

Dies ist ein historischer Entwurf für den C-Pfad und ein Rust-Abnahmeziel,
kein Ergebnis für das aktuelle native Apache-Crate. Der [Rust-Apache-Lebenszyklus](../../modsecurity-connectors/apache/README.de.md#direktiven-und-lebenszyklus)
nutzt bereits einen privaten APR-Body-Spool mit Replay; GETLINE, die vollständige
Filtermodus-Matrix und die vollständige Profilabnahme bleiben offen. Kein
Rust-Profil ist vollständig abgenommen (0/10).

Im Stand `b74a6c56` schließen die [Request-Fixups](../../connectors/apache/src/mod_security3.c) P2 nur bei Anfragen ohne Body vorzeitig ab. Sonst gibt `MODSECURITY_IN` geprüfte Buckets an seinen Aufrufer weiter und entscheidet P2 am Datenende. Der [Ausgabefilter](../../connectors/apache/src/msc_filters.c) prüft die Antwort-Header vor der Verarbeitung der Antwortbrigade. Das ist ein Befund aus dem Quellcode, kein Host-Nachweis.

## Begrenzte Umsetzung

- Einen ausdrücklich wählbaren Modus ergänzen; den bisherigen Streaming-Standard beibehalten.
- Im Hauptrequest nach P1 und vor dem konsumierenden Handler den Body durch Apaches Framing-Filter in begrenzten privaten Speicher lesen. Die bestehenden Engine-Limits erhalten. Eine zusätzliche Speicherobergrenze darf nie dazu führen, dass nur ein Präfix geprüft und der Rest freigegeben wird. Bei Lese-, Limit- oder Engine-Fehler nichts an den Handler geben.
- Den vorhandenen P2-Abschluss genau einmal ausführen und erst nach Freigabe das Replay ermöglichen. Metadaten, Body-Bytes, blockierende und nicht konsumierende Abfragen, EOS und Aufräumen am Request-Pool erhalten. GETLINE, SPECULATIVE und partielle Lesevorgänge prüfen. Den Schutz für Subrequests und interne Redirects beibehalten und Replay nicht erneut prüfen.
- `KeptBodySize` ist kein Nachweis: [Apaches mod_request](https://github.com/apache/httpd/blob/2.4.x/modules/filters/mod_request.c) hält Daten per Filter vor; sein Replay bedient READBYTES und GETLINE. Das allein liefert weder ein P2-Urteil vor dem Handler noch alle benötigten Lesevarianten.
- P3 vor Ausgabe von Anwendungs-Headern oder -Body entscheiden. P4 beim Streamen prüfen, ohne die vollständige Antwort zurückzuhalten. Die bestehende Behandlung später Treffer beibehalten; gesendete Bytes lassen sich nicht zurückholen.

## Host-Abnahme

Den [Rust-Apache-Pfad und seine begrenzten Host-Nachweise](../../modsecurity-connectors/apache/README.de.md#beobachtete-prüfung-und-offene-arbeit)
und einen isolierten Handler verwenden, der Aufruf und Body-Eingang protokolliert.
Eine erlaubte Anfrage muss unverändert ankommen; eine harmlose P2-Testablehnung
sowie Eingabe- und Limitfehler dürfen den Handler nicht aufrufen. Anfragen ohne
Body, feste Länge, Chunked, Keep-alive und unterstützte Lesemodi abdecken. Bei
P3-Ablehnung dürfen keine Anwendungs-Header oder -Bytes ankommen. Bei P4 muss
der erste geflushte Teil ankommen, während der nächste Teil noch aussteht.
Versionen, Konfiguration, Client-Ergebnis, WAF-Urteil, Handler-Beobachtungen
und Timing festhalten. Der bisherige begrenzte Host-Lauf belegt diese
vollständige Abnahmematrix nicht.
