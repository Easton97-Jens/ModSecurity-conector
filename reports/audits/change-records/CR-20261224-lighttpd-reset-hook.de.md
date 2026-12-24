# Change Record: CR-20261224-lighttpd-reset-hook

**Sprache:** [English](CR-20261224-lighttpd-reset-hook.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261224-lighttpd-reset-hook |
| Datum (UTC) | 2026-12-24 |
| Basis-Revision | `87d2ba3212f7c21bb7d7ab8c0c213da9d33dc2ef` |

## Motivation und Problemstellung

Eine Prüfung meldete ein Stabilitätsproblem im gepatchten lighttpd-Host. Es wurde vor dieser Änderung mit dem Modul von `master` lokal nachgestellt.

lighttpd beendet seine Reset-Hooks beim ersten Ergebnis ungleich `HANDLER_GO_ON`. Der Connector gab dort nach manchen Anfragen einen Fehler zurück, sodass der Reset anderer Module ausblieb.

## Akzeptanzkriterien

- Der Reset-Hook des Connectors verhindert nie den Reset anderer lighttpd-Module.
- Fehler beim Reset bleiben im Log oder im Event der Transaktion sichtbar.
- Kein bestehender Test verliert sein Ergebnis.

## Implementierungsentscheidung und Begründung

Der neue Hook `mod_msconnector_request_reset_hook()` ruft die vorhandene Reset-Funktion auf und gibt immer `HANDLER_GO_ON` zurück. Die vorhandene Funktion behält ihr Ergebnis, weil Tests es verwenden.

Die Prüfung vermutete den Core-Patch in `gw_backend.c` als Ursache. Die Nachstellung hat das nicht bestätigt, der Patch bleibt deshalb unverändert.

Dieselbe Korrektur für `ModSecurity-conectoren` gehört zu Pull Request 599. Dieser Pull Request korrigiert auch das Traefik-Plugin, das `master` nicht mehr enthält.

## Geänderte Dateien

- `connectors/lighttpd/module/mod_msconnector.c`
- Dieses Change-Record-Paar

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| Modul-Build mit `-Wall -Wextra -Werror` und AddressSanitizer gegen lighttpd 1.4.85 | Exit 0 |
| Gepatchter lighttpd auf 127.0.0.1 mit AddressSanitizer, zwei Lastfälle zu je 15 Sekunden, rund 19.000 Requests mit dem korrigierten Modul | Keine Sanitizer-Meldung. Das Modul von `master` scheiterte in beiden Fällen |
| Aktive Testgruppen `common`, `inventory`, `lighttpd`, `native-unit` und `null-guard` sowie die Inventarprüfung | Exit 0 |
| 36 archivierte lighttpd-Testmodule und Adaptertests | Dieselben Fehlfälle wie auf der Basisrevision |
| 44 Prüfskripte des Repositorys für Common, Connectoren und Dokumentation | Gleiches Ergebnis je Skript wie auf der Basisrevision |

## Security-Auswirkung

Die Änderung verbessert die Verfügbarkeit. Keine Regelprüfung, Grenze oder Schwärzung wird schwächer.

## Runtime-Evidence

Die lokalen Läufe sind Entwicklungsprüfungen. Es wurde keine laufbezogene Runtime-Evidence erhoben oder beansprucht.

## Bekannte Einschränkungen

Noch deckt kein dauerhafter Regressionstest diesen Fall ab. Er braucht einen gepatchten lighttpd-Host unter Last, der nicht zu den aktiven Testgruppen gehört.

## Verbleibende Risiken

Außer dem fehlenden dauerhaften Regressionstest sind keine bekannt.

## Nicht ausgeführte Prüfungen mit Begründung

- Vollständige Host- und CRS-Kampagnen: Die Runtime-Workflows laufen in der CI des Pull Requests.
- Lokaler Sonar-Secrets-Scan: Der Scanner-Host war nicht erreichbar. Stattdessen hat `gitleaks` die Änderung geprüft.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde geprüft. Die Änderung wird als Draft-Pull-Request für CI und SonarQube Cloud geliefert.
