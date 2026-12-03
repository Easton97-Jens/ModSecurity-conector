# Change Record: CR-20261203-nginx-p2-limit-evidence

**Sprache:** [English](CR-20261203-nginx-p2-limit-evidence.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261203-nginx-p2-limit-evidence |
| Datum (UTC) | 2026-12-03 |
| Basis-Revision | `64e198501445ca79316d21b627a3018a46070286` |

## Motivation und Problemstellung

In den nativen NGINX-Ereignissen für Requestbodys fehlten die von der Engine behaltene Bytezahl und das beobachtete ProcessPartial-Ergebnis. Beim Überschreiten der aggregierten H1-Headergrenze erhielt der Client einen internen Fehlerstatus.

## Akzeptanzkriterien

Ein natives P2-Abschlussereignis enthält die angebotenen und behaltenen Bytezahlen. Ein tatsächliches Engine-Reject behält seinen Clientstatus und ein einzelnes Ablehnungsereignis. Pro Transaktion bleibt ein Cleanup. H1-Requests an der Anzahl- und Bytegrenze werden angenommen. Oberhalb einer der beiden Grenzen antwortet der Connector mit HTTP 431.

## Implementierungsentscheidung und Begründung

Nach der P2-Verarbeitung wird die von der Engine behaltene Länge abgefragt. Der Rückgabewert und die Anzahl der Append-Aufrufe werden erfasst. Der bestehende optionale Ereignispfad erhält einen begrenzten Abschlusseintrag. Das vorhandene terminale Fehlerereignis bleibt der Ablehnungseintrag. Vor dem Mapping werden ungültige Header und überschrittene H1-Gesamtgrenzen unterschieden.

Nacharbeit für SonarQube Cloud: Die drei P2-Evidenzfelder liegen in der verschachtelten Struktur `request_body_evidence`, sodass der Kontext unter der Feldgrenze bleibt. Das Abschlussereignis erhält einen `const`-Kontext und wählt das Grenzergebnis mit einer `if`/`else`-Kette.

## Geänderte Dateien

`connectors/nginx/src/ngx_http_modsecurity_access.c` und `connectors/nginx/src/ngx_http_modsecurity_common.h`.

## Ausgeführte Befehle

Der native Compilercheck `check-nginx-c17` und das Linken des Entwicklungsmoduls bestanden. Drei isolierte H1-Requests und ihre legitimen Kontrollen bestanden mit dem Entwicklungsmodul aus `f5fde830`. Die vier nativen H1-Headerfälle und eine Kontrolle bestanden mit dem Entwicklungsmodul aus `32200f22`.

Nach der Sonar-Nacharbeit bestand `make check-nginx-c17` erneut. Mit Framework-PR #234 bestanden `check-nginx-common-adoption.py` (77 PASS), `test_nginx_common_adoption` (125 Tests OK) und `test_nginx_request_native_results` (einschließlich dreier Evidenzfälle) gegen diesen Head.

## Security-Auswirkung

Die Ereignisse enthalten begrenzte Zähler und die vorhandenen redigierten Request-Metadaten. Die Engine bleibt für Verarbeitung und Durchsetzung ihrer Requestbody-Regeln zuständig.

## Runtime-Evidence

Beim Engine-Limit von 16 Bytes ergaben 16 Bytes HTTP 200 und 16 behaltene Bytes. Ein Reject bei 17 Bytes ergab HTTP 403, ein Ablehnungsereignis und keinen Request am Upstream. Ein ProcessPartial bei 17 Bytes ergab HTTP 200 und 16 behaltene Bytes. Die Kontrollen und das Cleanup bestanden in jedem Fall. Bei 256 Feldern und 65.536 Name-/Wertbytes ergab sich HTTP 200. Bei 257 Feldern und 65.537 Name-/Wertbytes ergab sich HTTP 431. Jeder Headerfall schrieb genau ein Cleanup-Ereignis.

## Bekannte Einschränkungen

Die native NGINX-P2-Verarbeitung startet nach der Body-Sammlung des Hosts. Für die kanonische Framework-Abnahme sind die gebundenen H1-Runner und ein exakt gepinnter Build erforderlich.

## Verbleibende Risiken

Weitere Engine-Konfigurationen und dateibasierte Requestbodys lagen außerhalb des beobachteten Entwicklungslaufs.

## Nicht ausgeführte Prüfungen mit Begründung

Die vollständige Lifecycle-Matrix erfordert die kanonische P2-Runner-Anbindung. Die nativen Beobachtungen wurden mit gezielten Eingaben geprüft.

## Finaler Diff- und Review-Status

Die native Änderung wurde mit den bestehenden Annahme-, Ablehnungs- und Cleanup-Pfaden abgeglichen. GitHub prüft den veröffentlichten PR-Head. Dieser PR hängt von Framework #234 ab und wartet auf den separaten Submodul-Update-PR; er enthält keine Gitlink-Änderung.
