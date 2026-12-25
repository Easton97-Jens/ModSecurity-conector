# Change Record: CR-20261225-service-robustness

**Sprache:** [English](CR-20261225-service-robustness.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261225-service-robustness |
| Datum (UTC) | 2026-12-25 |
| Basis-Revision | `5136ac3306efb88b144911b8e85c2a4ab993408b` |

## Motivation und Problemstellung

Vier Dienste beendeten sich, wenn `accept` einen vorübergehenden Fehler meldete, zum Beispiel weil kein Dateideskriptor frei war: der HAProxy-SPOP-Agent, die Traefik-Engine, der gemeinsame Autorisierungsdienst und der lighttpd-Stock-Sidecar. Außerdem übernahm die Common-Runtime jedes druckbare Zeichen in einer Transaktions-ID, die aus einer Anfrage stammt.

## Akzeptanzkriterien

- Die vier Dienste laufen während eines vorübergehenden Mangels weiter und nehmen danach wieder Verbindungen an.
- Ein dauerhafter Listener-Fehler beendet den Dienst weiterhin.
- Eine Transaktions-ID aus einer Anfrage enthält nur Zeichen, die in Dateinamen und Logzeilen einfacher Text sind. Sonst nutzt die Transaktion eine erzeugte ID.
- Regelentscheidungen und Limits ändern sich nicht.

## Implementierungsentscheidung und Begründung

- Ein kleiner Header der Common-Runtime ordnet die Fehler von `accept` ein, damit sich alle vier Dienste gleich verhalten. Nach einem Mangel warten sie 100 ms, weil die wartende Verbindung sonst eine Schleife ohne Pause auslösen würde.
- SPOP-Agent und Traefik-Engine behandeln einen fehlgeschlagenen Worker-Start genauso. Sie schließen nur diese Verbindung.
- Logzeilen zu einem Mangel sind auf etwa eine alle fünf Sekunden begrenzt.
- Eine ungeeignete Transaktions-ID wird nicht umgeschrieben, weil sonst aus zwei verschiedenen Werten dieselbe ID werden könnte. Die erzeugte ID ersetzt sie.
- Die Anfrage abzulehnen wurde erwogen. Das würde Clients sperren, deren ID bisher angenommen wurde.

## Geänderte Dateien

- `common/runtime/accept_retry.h`
- `common/src/transaction_id.c`
- `common/runtime/http_authorization_service.c`
- `connectors/haproxy/src/haproxy_spop_runtime_connections.c`
- `connectors/haproxy/src/haproxy_spop_runtime_internal.h`
- `connectors/traefik/src/traefik_engine_service.c`
- `connectors/lighttpd/stock_sidecar/stock_sidecar.c`
- `common/tests/common_contract_test.c`
- `docs/connectors/runtime-failure-policy.md` und `runtime-failure-policy.de.md`
- Dieses Change-Record-Paar

## Ausgeführte Befehle

Alle Dienste lauschten auf 127.0.0.1 oder auf einem privaten Unix-Socket.

| Befehl | Ergebnis |
| --- | --- |
| `make test-common-unit` mit libModSecurity 3.0.17, normal sowie mit AddressSanitizer und UndefinedBehaviorSanitizer | alle sieben Tests in beiden Modi bestanden |
| 40 parallele Verbindungen zu jedem der vier Dienste bei niedrigem Limit für Dateideskriptoren, danach eine neue Verbindung | vorher: kein Dienst nahm die neue Verbindung an; nachher: jeder Dienst lief weiter und nahm sie an |
| Gemeinsamer Autorisierungsdienst mit vier verschiedenen Anfrage-IDs und einer blockierenden Regel | vorher: drei Audit-Einträge; nachher: vier Audit-Einträge; alle Anfragen erhielten in beiden Fällen 403 |
| Aktive Testgruppen `inventory`, `supply-chain`, `common`, `protocol`, `haproxy`, `traefik` und `lighttpd` mit Python 3.13 | Exit 0 |
| Prüfungen für zweisprachige Dokumentation, SPDX, Readiness-Evidence, Konfigurationsreferenz und Common-SDK-Vertrag | Exit 0 |
| Archiviertes Testmodul `test_sonar_reliability_contract` (auf Anforderung) | 11 von 15 Tests bestanden, 3 Fehlschläge und 1 Fehler; ein Fehlschlag betrifft Traefik-Code, den diese Änderung nicht berührt, die anderen wurden nicht untersucht, und es gab keinen Vergleich mit der Basisrevision |

## Security-Auswirkung

Die Änderung verbessert Verfügbarkeit und Vollständigkeit der Audit-Logs. Sie ändert keine Regelentscheidung, keinen Standardwert der Konfiguration und kein Limit.

## Runtime-Evidence

Die lokalen Läufe sind Entwicklungsprüfungen. Es wurde keine run-bezogene Runtime-Evidence erhoben oder beansprucht.

## Bekannte Einschränkungen

- Während eines Mangels warten neue Verbindungen, bis Deskriptoren frei sind. Die Dienste erhöhen ihre eigenen Limits nicht.
- Ein Client kann weiterhin eine geeignete ID selbst wählen, und zwei Anfragen können dieselbe ID nutzen.
- NGINX und Apache nutzen eine ID nur, wenn der Betreiber eine konfiguriert. Ihre Prüfung dieses Werts wurde nicht geändert.

## Verbleibende Risiken

Keine über die genannten Einschränkungen hinaus.

## Nicht ausgeführte Prüfungen mit Begründung

- Host-Kampagnen des Frameworks mit HAProxy, Traefik und lighttpd: Sie laufen auf Anforderung.
- `make lint`: Es braucht Python 3.15, das in dieser Umgebung fehlt. Der Workflow führt es aus.
- Weitere archivierte Tests der geänderten Dienste: Sie laufen auf Anforderung.
- Lokaler Sonar-Secrets-Scan: Der Scanner steht in dieser Umgebung nicht zur Verfügung.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde geprüft. Die Änderung wird als Draft-Pull-Request für CI und SonarQube Cloud geliefert.
