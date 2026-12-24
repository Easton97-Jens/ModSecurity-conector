# Change Record: CR-20261224-slow-clients

**Sprache:** [English](CR-20261224-slow-clients.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261224-slow-clients |
| Datum (UTC) | 2026-12-24 |
| Basis-Revision | `932dcb3b3f41564fbb73bdc748da5b7cf0213ce9` |

## Motivation und Problemstellung

Eine Prüfung meldete, dass langsame Clients die feste Zahl von Workern im Sidecar für ungepatchtes lighttpd und im Traefik-Engine-Dienst belegen können. Lokale Messungen haben das für beide bestätigt.

- **Sidecar:** Belegten langsame Clients alle 16 Worker, erhielten andere Clients bis zur Austausch-Deadline von 10 Sekunden `503`.
- **Traefik:** Ein Request behält seinen Engine-Worker bis zum Ende der Response. Waren alle 64 Worker belegt, scheiterten andere Requests mit `500`.
- **Traefik-Request-Hold:** Das `503` bei vollem Request-Hold kam nicht beim Client an. Die Engine lehnte den Abschluss des ungelesenen Requests ab, und die Middleware schloss daraufhin die Verbindung.

## Akzeptanzkriterien

- Ein langsamer Client blockiert andere Sidecar-Clients nicht mehr für die gesamte Austausch-Deadline.
- Solange ein Worker frei ist, ändert sich das Verhalten des Sidecars nicht.
- Die Grenze von 16 Workern und alle Optionen bleiben unverändert.
- Das `503` bei vollem Request-Hold erreicht den Client.
- Kein bestehender Test verliert sein Ergebnis.

## Implementierungsentscheidung und Begründung

| Bereich | Änderung |
| --- | --- |
| Sidecar | Nur wenn alle Worker belegt sind, trennt der Sidecar den Client, der am weitesten hinter einer Rate von 16 Byte je Millisekunde zurückliegt, sobald der Rückstand mindestens einer Sekunde Wartezeit entspricht. Wartezeit auf den Upstream oder die Engine zählt nicht. Der neue Client wartet höchstens 100 ms auf den Platz. |
| Traefik-Middleware | Ein Request, den der Hold nicht annimmt, wird vor dem Schreiben der Response als unvollständig markiert. Die Middleware lässt dann den Abschlussaufruf aus, den die Engine ablehnen würde. |
| Dokumentation | Die README-Dateien beschreiben das neue Verhalten, seine Grenzen und die Traefik-Einstellungen, die langsame Clients begrenzen. |

Eine konfigurierbare Worker-Grenze für den Sidecar kam nicht hinzu, weil sie zuerst eine Änderung im Framework braucht. In Traefik kann die Engine einen langsamen Client nicht von einem langsamen Upstream unterscheiden, und Traefik hat dafür eigene Einstellungen. Deshalb ändert sich dort nur die Dokumentation.

## Geänderte Dateien

- `connectors/lighttpd/stock_sidecar/stock_sidecar.c`
- `connectors/lighttpd/stock_sidecar/README.md` und `README.de.md`
- `connectors/traefik/native_middleware/middleware.go`
- `connectors/traefik/README.md` und `README.de.md`
- Dieses Change-Record-Paar

## Ausgeführte Befehle

Alle Dienste lauschten nur auf 127.0.0.1.

| Befehl | Ergebnis |
| --- | --- |
| Sidecar mit 16 langsamen Clients, die sich einmal verbinden, 15 Sekunden, vier Arten langsamer Clients | 96 % der normalen Requests gelingen, vor der Änderung 35 % |
| Dasselbe mit langsamen Clients, die sich sofort neu verbinden | 28 % bis 96 % gelingen, vor der Änderung 0 % bis 35 % |
| 16 parallele Uploads mit je 30 und 100 kB/s | Alle Uploads werden fertig |
| 16 parallele Uploads mit je 8 kB/s | 15 Uploads werden fertig, vor der Änderung 32; 114 von 153 normalen Requests gelingen, vor der Änderung 7 von 157 |
| Durchsatz mit 4 parallelen Clients, je zwei Läufe | Kein Verlust |
| Sidecar mit ThreadSanitizer und mit AddressSanitizer unter langsamen Clients | Keine Sanitizer-Meldung |
| Traefik-Middleware mit vollem Request-Hold, kompiliert und unter Yaegi v0.16.3 | Clients erhalten `503`; vor der Änderung schloss die Verbindung ohne Response |
| Aktive Testgruppen für Envoy, Traefik und lighttpd sowie 4 Go-Module | Exit 0 |
| Archivierte lighttpd-Adaptertests | Dieselben Fehlfälle wie auf der Basisrevision |
| 44 Prüfskripte des Repositorys für Common, Connectoren und Dokumentation | Gleiches Ergebnis je Skript wie auf der Basisrevision |

## Security-Auswirkung

Die Änderung verbessert die Verfügbarkeit. Keine Regelprüfung, Grenze oder Schwärzung wird schwächer. Ein getrennter Request erreicht den Upstream nie, sofern er nicht bereits vollständig war, und abgelehnte Requests bleiben abgelehnt.

## Runtime-Evidence

Die lokalen Läufe sind Entwicklungsprüfungen. Es wurde keine laufbezogene Runtime-Evidence erhoben oder beansprucht. Traefik selbst wurde nicht gestartet; die Prüfungen nutzten die Middleware mit dem echten Engine-Dienst.

## Bekannte Einschränkungen

- Clients, die sich sofort neu verbinden oder über der Rate bleiben, können weiterhin alle Sidecar-Worker belegen. Eine Verbindungsbegrenzung vor dem Sidecar bleibt nötig.
- Solange alle Worker belegt sind, können auch ehrliche Clients unter 16 kB/s getrennt werden.
- Die Traefik-Engine behält ihr Verhalten. Die Begrenzung muss in Traefik eingestellt werden.
- Noch deckt kein dauerhafter Regressionstest das neue Verhalten ab. Er gehört in das Framework.

## Verbleibende Risiken

Die Rate und die Wartezeit sind feste Werte. Eine Umgebung mit vielen sehr langsamen Clients kann andere Werte brauchen.

## Nicht ausgeführte Prüfungen mit Begründung

- Traefik-Host-Kampagne: Sie braucht eine eigene Freigabe.
- Lokaler Sonar-Secrets-Scan: Stattdessen hat `gitleaks` die Änderung geprüft.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde geprüft. Die Änderung wird als Draft-Pull-Request für CI und SonarQube Cloud geliefert.
