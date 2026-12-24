# Change Record: CR-20261224-reset-hook-and-request-hold

**Sprache:** [English](CR-20261224-reset-hook-and-request-hold.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261224-reset-hook-and-request-hold |
| Datum (UTC) | 2026-12-24 |
| Basis-Revision | `f2eda8d42c62e61b16d08157ded885cd522ce441` |

## Motivation und Problemstellung

Eine Prüfung meldete ein Stabilitätsproblem im gepatchten lighttpd-Host und fehlende Antworten im Traefik-Plugin. Beides wurde vor dieser Änderung lokal nachgestellt.

- **lighttpd:** Der Server beendet seine Reset-Hooks beim ersten Ergebnis ungleich `HANDLER_GO_ON`. Der Connector gab dort nach manchen Anfragen einen Fehler zurück, sodass der Reset anderer Module ausblieb.
- **Traefik:** Das Plugin begrenzt gehaltene Requests mit einem gepufferten Kanal. Yaegi, der Go-Interpreter von Traefik für Plugins, blockiert, wenn ein `defer` eine gespeicherte Funktion ausführt, die aus einem Kanal empfängt. Die kompilierte Middleware hat dieses Problem nicht.

## Akzeptanzkriterien

- Der Reset-Hook des Connectors verhindert nie den Reset anderer lighttpd-Module.
- Fehler beim Reset bleiben im Log oder im Event der Transaktion sichtbar.
- Das Traefik-Plugin beantwortet abgelehnte Requests unter Yaegi mit dem konfigurierten Status.
- Die Grenze von acht gehaltenen Requests bleibt unverändert.
- Kein bestehender Test verliert sein Ergebnis.

## Implementierungsentscheidung und Begründung

| Bereich | Änderung |
| --- | --- |
| lighttpd | Der neue Hook `mod_msconnector_request_reset_hook()` ruft die vorhandene Reset-Funktion auf und gibt immer `HANDLER_GO_ON` zurück. Die vorhandene Funktion behält ihr Ergebnis, weil Tests es verwenden. |
| Traefik | Ein atomarer Zähler ersetzt den Kanal. `acquireHoldSlot()` und `releaseHoldSlot()` halten die Grenze ein, und jeder zugelassene Request gibt seinen Platz genau einmal frei. |

Die Prüfung vermutete den Core-Patch in `gw_backend.c` als Ursache des lighttpd-Problems. Die Nachstellung hat das nicht bestätigt, der Patch bleibt deshalb unverändert.

## Geänderte Dateien

- `connectors/lighttpd/module/mod_msconnector.c`
- `connectors/traefik/native_middleware/middleware.go`
- Dieses Change-Record-Paar

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| Modul-Build mit `-Wall -Wextra -Werror` und AddressSanitizer gegen lighttpd 1.4.85 | Exit 0 |
| Gepatchter lighttpd auf 127.0.0.1 mit AddressSanitizer, rund 89.000 Requests mit dem korrigierten Modul | Keine Sanitizer-Meldung. Das Modul vor der Änderung scheiterte unter derselben Last |
| Plugin-Quelltext unter Yaegi v0.16.3 mit dem echten Engine-Dienst | Abgelehnte Requests erhalten 403, saubere 200, im Hold-Verzeichnis bleibt keine Datei. Vor der Änderung erhielten abgelehnte Requests keine Antwort |
| Aktive Testgruppen für Envoy, Traefik und lighttpd sowie 4 Go-Module | Exit 0 |
| Archivierte lighttpd-Testmodule und Adaptertests | Kein Fehlfall mehr als auf der Basisrevision |
| 44 Prüfskripte des Repositorys für Common, Connectoren und Dokumentation | Gleiches Ergebnis je Skript wie auf der Basisrevision |

## Security-Auswirkung

Die Änderung verbessert die Verfügbarkeit. Keine Regelprüfung, Grenze oder Schwärzung wird schwächer.

## Runtime-Evidence

Die lokalen Läufe sind Entwicklungsprüfungen. Es wurde keine laufbezogene Runtime-Evidence erhoben oder beansprucht. Traefik selbst wurde nicht gestartet; die Prüfung nutzte direkt dessen Interpreter-Version.

## Bekannte Einschränkungen

Noch deckt kein dauerhafter Regressionstest die beiden Fälle ab. Der eine braucht einen gepatchten lighttpd-Host, der andere Yaegi, und beides gehört nicht zu den aktiven Testgruppen.

## Verbleibende Risiken

Eine spätere Änderung könnte wieder einen Kanal-Empfang in eine gespeicherte und per `defer` ausgeführte Funktion bringen. Ein Codekommentar erklärt, warum der Zähler verwendet wird.

## Nicht ausgeführte Prüfungen mit Begründung

- Traefik-Host-Kampagne: Sie braucht eine eigene Freigabe.
- Lokaler Sonar-Secrets-Scan: Der Scanner-Host war nicht erreichbar. Stattdessen hat `gitleaks` die Änderung geprüft.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde geprüft. Die Änderung wird als Draft-Pull-Request für CI und SonarQube Cloud geliefert.
