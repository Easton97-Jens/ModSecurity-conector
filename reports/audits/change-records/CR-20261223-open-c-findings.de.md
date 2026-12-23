# Change Record: CR-20261223-open-c-findings

**Sprache:** [English](CR-20261223-open-c-findings.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261223-open-c-findings |
| Datum (UTC) | 2026-12-23 |
| Basis-Revision | `496aab3f0560d25d3bdea3b9d56c116e5c29db29` |

## Motivation und Problemstellung

`CR-20261222-common-c-findings` ließ S1 (NGINX und HAProxy), S3, K1, K23, W1, W10 und W19 offen, weil die Framework-Tests das bisherige Verhalten verlangten. Die Framework-Änderung `CR-20261223-connector-correction-contracts` akzeptiert jetzt auch das korrigierte Verhalten. Diese Änderung nimmt die Korrekturen vor.

## Akzeptanzkriterien

- Jeder der sieben Befunde ist korrigiert.
- Die Common-Unit-Tests bestehen als optimierter Build und mit ASan/UBSan. Die Komponenten aller Connectoren bauen ohne Projektwarnungen.
- Kein aktiver oder archivierter Testfall verliert gegenüber der Basisrevision sein Ergebnis.
- `ModSecurity-conectoren` behält jeden Connector.

## Implementierungsentscheidung und Begründung

| Befund | Korrektur |
| --- | --- |
| S1 | NGINX und HAProxy verwenden denselben Common-Helfer wie Apache und die Common-Runtime. Ist der Nachrichtentext mehrdeutig, fragt der Helfer libModSecurity ab 3.0.18 nach der Regel-ID. Bei einer älteren Bibliothek bleibt das bisherige Ergebnis. |
| S3 | JSON schreibt ein Byte, das kein gültiges UTF-8 ist, als sichtbaren Text `\\xHH`. Bisher sah es aus wie das gültige Zeichen mit derselben Nummer. |
| K1 | Eine Weiterleitung behält nur die Statuswerte 301, 302, 303, 307 und 308. Jeder andere Status wird zu 302, weil Clients `Location` dort nicht folgen. |
| K23 | Die Korrelations-Registry antwortet einem Aufrufer mit anderem Connector oder Host mit `CORRELATION_MISSING`, als gäbe es den Eintrag nicht. |
| W1 | Das ungenutzte Makro `MSCONNECTOR_RESPONSE_BODY_LIMIT_REJECTION_LOG` ist entfernt. |
| W10 | Das ungenutzte Modul `rule_event` ist aus den Quellen und den HAProxy-Build-Listen entfernt. |
| W19 | Die Überlaufprüfung für Request-Bodys liest `bytes_inspected` nicht mehr, das dort immer 0 ist. Die dokumentierte Bedeutung „unbekannt“ bleibt. |

## Geänderte Dateien

- `common/include/msconnector/intervention.h`, `common/include/msconnector/transaction_contract.h`, `common/src/json_escape.c`, `common/src/transaction_state.c`, `common/runtime/msconnector_runtime_transaction.c`
- Entfernt: `common/include/msconnector/rule_event.h`, `common/src/rule_event.c`
- `connectors/nginx/src/ngx_http_modsecurity_module.c`, `connectors/haproxy/src/haproxy_modsecurity_binding.c`
- `connectors/haproxy/Makefile`, `connectors/haproxy/htx-overlay/build-overlay.sh`, `connectors/haproxy/htx-overlay/haproxy-makefile.patch`
- Tests `common/tests/common_contract_test.c` und `common/tests/transaction_lifetime_test.c`
- Dieses Change-Record-Paar

## Ausgeführte Befehle

Die Framework-Tests liefen mit der Revision, die `CR-20261223-connector-correction-contracts` enthält. Sie vergleichen diese Änderung mit der Basisrevision.

| Befehl | Ergebnis |
| --- | --- |
| `common/tests/run-unit-tests.sh` mit `MODE=plain` und `MODE=asan` gegen libModSecurity 3.0.19 | Exit 0 |
| Zwölf Build-Skripte und Make-Ziele der Komponenten für Envoy, Traefik, HAProxy und lighttpd | Exit 0, keine Warnungen |
| Apache-2.4-Modul, dynamisches Modul für NGINX 1.31.8 und HAProxy 3.2.29 mit HTX-Overlay, gebaut gegen libModSecurity 3.0.19 | Exit 0, keine neuen Warnungen (die Build-Flags von HAProxy melden dieselben 9 Stilwarnungen wie zuvor), keine undefinierten Common-Symbole |
| Prüfskripte des Repositorys für Common, Connectoren und Dokumentation (44 Skripte) | 37 bestehen; die übrigen 7 scheitern oder sind blockiert wie auf der Basisrevision |
| 519 archivierte Testmodule des Frameworks (6884 Tests) | kein Fehlfall mehr als auf der Basisrevision |
| Aktive Testgruppen für Envoy, Traefik und lighttpd, 7 native Selbsttests und 4 Go-Module | Exit 0 |

## Security-Auswirkung

Events nennen die Regel zuverlässiger und zeigen ein ungültiges Byte nicht mehr als gültiges Zeichen. Die Registry verrät einem fremden Aufrufer weniger. Keine Prüfung, kein Limit und keine Redaktion wird schwächer.

## Runtime-Evidence

Es wurde keine Runtime-Evidence gesammelt oder behauptet. Kein Webserver hat mit dieser Änderung eine Anfrage verarbeitet.

## Bekannte Einschränkungen

- Programme, die die Events lesen, müssen `\\xHH` in Textfeldern akzeptieren. Eine Anfrage, die genau diesen Text enthält, erzeugt dieselbe Ausgabe; beide Fälle sind nicht zu unterscheiden.
- Eine Regel, die den Redirect-Status 399 setzt, führt jetzt zu 302.
- Externer Code, der `rule_event.h` einbindet oder das entfernte Makro verwendet, baut nicht mehr. In diesem Repository hat keine Datei sie verwendet.

## Verbleibende Risiken

Das Framework akzeptiert auch das ältere Verhalten noch. Bis eine spätere Framework-Änderung diese Alternativen entfernt, würden seine Tests eine Rückkehr zum älteren Verhalten nicht bemerken. Die Common-Unit-Tests dieses Repositorys bemerken sie bei S3, K1 und K23.

## Nicht ausgeführte Prüfungen mit Begründung

- Host- und Runtime-Läufe: Sie brauchen eine eigene Freigabe.
- Lokaler Sonar-Secrets-Scan: Der Scanner-Host war nicht erreichbar. Stattdessen hat `gitleaks` die Commits geprüft.
- Secret-Scan, CodeQL und OSV in der CI: Diese Workflows laufen nur für Pull Requests gegen `master`, nicht gegen `ModSecurity-conectoren`.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde gegen die sieben Befunde geprüft. Die Änderung wird als Draft-Pull-Request für CI und SonarQube Cloud geliefert.
