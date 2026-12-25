# Change Record: CR-20261225-production-readiness-criteria

**Sprache:** [English](CR-20261225-production-readiness-criteria.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261225-production-readiness-criteria |
| Datum (UTC) | 2026-12-25 |
| Basis-Revision | `e35695dd826a294123a4d02a0d98241082f6f26a` |

## Motivation und Problemstellung

Alle vier Connectoren haben die lokalen Live-Tests bestanden, aber das Repository hat keine Regel dafür, wann ein Connector als produktionsreif gilt. Der Owner hat am 25.12.2026 entschieden, dass alle vier Connectoren, Apache, NGINX, HAProxy und lighttpd, produktionsreif werden sollen: Sie laufen, sind gehärtet, sprechen HTTP/1.1, HTTP/2 und HTTP/3, beherrschen Phase 1 bis 4 in jedem der Modi `off`, `safe` und `strict` und schreiben ihr eigenes Phase-4-Log, dessen Ziel der Betreiber wählt. Die Ziellast hat der Owner dieser Änderung überlassen.

## Akzeptanzkriterien

- Ein ADR nennt jedes Kriterium, das ein Connector erfüllen muss, bevor er als produktionsreif bezeichnet werden darf, jeweils mit einer messbaren Bedingung.
- Der Funktionsumfang des Owners ist das erste Kriterium, einschließlich der Wahl zwischen eigenem Log und allgemeinem Log des Hosts.
- Das ADR sagt, wie Apache und lighttpd, deren Hosts kein veröffentlichtes HTTP/3 haben, zu HTTP/3 kommen.
- Das ADR legt eine Ziellast mit Schwellen fest, die ein Lastlauf bestehen oder verfehlen kann.
- Das ADR deckt die Pflege der gepatchten Hosts HAProxy und lighttpd ab.
- Das ADR erklärt keinen Connector für reif und ändert keinen Capability-Status.
- Die README verlinkt die Kriterien in beiden Sprachen.
- NGINX schreibt eine Phase-4-Regelentscheidung in jedem Modus, auch in `off`, in sein eigenes Phase-4-Log.
- Apache schreibt jede Regelentscheidung in sein Fehlerlog, außer `modsecurity_use_error_log off` ist gesetzt.

## Implementierungsentscheidung und Begründung

- Neues ADR-006 mit acht Kriterien R1 bis R8: Funktionsumfang, aufgezeichneter Nachweis, Regressionstests in der CI, Ziellast, Speichersicherheit und Härtung, gepflegter Host-Build, Betriebsanleitung und Release.
- HTTP/3 für Apache und lighttpd läuft über einen dokumentierten QUIC-Vorsatz, der über HTTP/2 weitergibt. Am 25.12.2026 lag `mod_http3` nur im httpd-Trunk und war als experimentell markiert, und lighttpd hatte kein HTTP/3. Eine eigene Testspur bereitet natives HTTP/3 für Apache vor. Der Owner bestätigt diesen Weg noch.
- R5 nennt die Härtungs-Flags, die alle vier Builds verwenden müssen, weil heute nur die Apache-Anleitung sie erwähnt.
- Die Last-Schwellen vergleichen einen Host mit und ohne Connector auf derselben Maschine, weil absolute Zahlen von der Maschine abhängen. Nur eine niedrige absolute Untergrenze mit CRS bleibt.
- Die Bezeichnung kann entzogen werden, damit ein reifer Connector nicht unbemerkt hinter Sicherheitsreleases zurückfällt.
- Die ADR-Nummer 006 wird verwendet, weil der ADR-Index die Nummern 001, 002, 004 und 005 für andere Entscheidungen vorschlägt.
- Der erste R1-Matrixlauf zeigte, dass NGINX im Modus `off` keine Phase-4-Regel in `modsecurity_phase4_log` schrieb. Mit `modsecurity_use_error_log off` wurde eine solche Regel nirgends geloggt. Der Body-Filter schreibt die Entscheidung jetzt auch in `off` einmal. Die Weitergabe bleibt unverändert: Eine zurückgehaltene Response erhält den Status der Regel, und eine committete Response wird weiterhin vom nativen Fehlerpfad abgeschnitten, der auch `invalid_engine_response` aufzeichnet.
- Der Apache-Matrixlauf zeigte, dass Apache keine Regelentscheidung in sein Fehlerlog schrieb, gleich was `modsecurity_use_error_log` sagte; nur der Log-Callback kam dort an, und libModSecurity schickt eine disruptive Regel nur in der Intervention. Apache schreibt jetzt die Meldung der Intervention, wie es der NGINX-Connector tut.

## Geänderte Dateien

- `docs/decisions/ADR-006-production-readiness-criteria.md` und das deutsche Gegenstück
- `README.md` und `README.de.md`: Link auf die Kriterien im Statusabschnitt
- `connectors/nginx/src/ngx_http_modsecurity_body_filter.c`: Phase-4-Log-Ereignis im Modus `off`
- `connectors/nginx/README.md` und `connectors/nginx/README.de.md`: Logging in jedem Modus
- `connectors/apache/src/mod_security3.c`: Regelentscheidung im Fehlerlog
- `connectors/apache/README.md` und `connectors/apache/README.de.md`: was `modsecurity_use_error_log` steuert
- Dieses Change-Record-Paar

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| `make check-bilingual-docs` | Bestanden |
| `make check-doc-links` | Bestanden |
| `make check-variable-documentation` | Bestanden |
| `make report-governance` | Bestanden |
| `ci/tools/new-change-record.py check` | Bestanden |
| `git diff --check` | Bestanden |
| Framework `test_nginx_upstream_security_contract`, `test_nginx_phase4_mode_budget` (`ON_DEMAND_TESTS=1`) | Bestanden |
| Framework `test_nginx_late_error_results`, `test_nginx_native_intervention_chain` mit der angepassten Erwartung für `off` (`ON_DEMAND_TESTS=1`) | Bestanden |
| Framework `check-nginx-common-adoption.py` | Bestanden |
| Framework-Lebenszyklus-Matrix, NGINX gebaut mit `h1-h2-h3-quic`, alle Modi, Protokolle und Log-Ziele | 189 von 189 bestanden |
| Framework-Lebenszyklus-Matrix, Apache 2.4 mit `mod_http2`, HTTP/1.1, h2c, HTTP/2, alle Modi und Log-Ziele | 144 von 144 bestanden; 48 von 144 vor dem Fix |
| Framework-Apache-Tests `test_apache_event_sink_failures`, `test_apache_i09_filter_events`, `test_apache_native_lifecycle`, `test_apache_native_response_limit`, `test_apache_native_adoption`, `test_apache_phase4_response_regression_wiring`, `test_apache_intervention_cleanup`, `test_apache_request_transaction_cleanup`, `test_apache_fail_closed` (`ON_DEMAND_TESTS=1`) | Bestanden |

## Security-Auswirkung

Die NGINX-Änderung fügt im Modus `off` einen Log-Schreibvorgang pro Transaktion hinzu und ändert keine Weitergabe. Ein fehlgeschlagener Log-Schreibvorgang lässt die Anfrage wie in `safe` und `strict` fehlschlagen. Die Kriterien legen die Latte für die Bezeichnung produktionsreif höher: Speichersicherheit, einheitliche Härtungs-Flags, eine Frist von 14 Tagen für Sicherheitsreleases von Host, Engine und QUIC-Vorsatz und ein dokumentiertes Verhalten bei einem Fehler der Engine.

## Runtime-Evidence

Ein lokaler Lauf der Lebenszyklus-Matrix gegen NGINX 1.31.11 mit OpenSSL 4.1.0 bestand 189 von 189 Anfragen über HTTP/1.1, h2c, HTTP/2 und HTTP/3; ein Lauf gegen Apache bestand 144 von 144 über HTTP/1.1, h2c und HTTP/2. Keiner davon ist ein aufgezeichneter Nachweislauf, daher bleibt jeder Connector bei `implemented_not_asserted`.

## Bekannte Einschränkungen

- Die Last-Schwellen sind Startwerte, die ohne Messung festgelegt wurden. Der erste Lastlauf kann zeigen, dass eine Schwelle eine Entscheidung des Owners braucht.
- Die Kriterien R3, R4 und R5 brauchen Werkzeuge, die es noch nicht gibt: Framework-Fälle für die Live-Tests, ein Last-Harness und einen Sanitizer-Build.
- HAProxy hat noch keinen Schalter für das allgemeine Log, den R1 verlangt.
- Der HTTP/3-Weg für Apache und lighttpd wartet auf die Bestätigung des Owners.

## Verbleibende Risiken

- Die Referenzmaschine mit 4 CPU-Kernen entspricht vielleicht nicht den Maschinen eines Betreibers. Die relativen Schwellen begrenzen dieses Risiko.
- Der QUIC-Vorsatz für Apache und lighttpd ist eine weitere Komponente, die Anfragen vor dem Host verarbeitet.

## Nicht ausgeführte Prüfungen mit Begründung

- Kein vollständiger NGINX-Neubau über den Runtime-Komponenten-Cache; das Modul wurde aus den gecachten NGINX-Objekten neu gebaut.
- Kein Lauf für HAProxy oder lighttpd, weil sich deren Code nicht geändert hat. Das Apache-Modul wurde aus dem gecachten Build-Baum neu gebaut.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde gelesen. Links, die EN/DE-Paare und Leerzeichen wurden geprüft.
