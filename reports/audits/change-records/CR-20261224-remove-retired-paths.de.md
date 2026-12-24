# Change Record: CR-20261224-remove-retired-paths

**Sprache:** [English](CR-20261224-remove-retired-paths.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261224-remove-retired-paths |
| Datum (UTC) | 2026-12-24 |
| Basis-Revision | `1f76da80311ddbeade218b1a69a914c37cac5079` |

## Motivation und Problemstellung

`master` enthält die vier nativen Connectoren Apache, NGINX, HAProxy (HTX) und lighttpd. Es lagen dort noch Dateien der eingestellten Wege Envoy, Traefik und HAProxy SPOE sowie Common-Module, die kein Connector erreicht. Der tägliche Parser-Fuzz-Job schlug seit dem 2026-12-21 fehl, weil er Quellen prüfte, die `master` nicht mehr enthält.

## Akzeptanzkriterien

- Keine Buildliste, kein Test, kein Workflow und keine Lizenzpflicht braucht eine entfernte Datei.
- Alle vier Hosts bauen und bestehen dieselben Anfragetests wie vorher.
- Jede entfernte Datei bleibt auf dem Branch `master_archiv_20261224` verfügbar.

## Implementierungsentscheidung und Begründung

Aus den Objektdateien der vier Host-Builds wurde berechnet, welche Common-Quellen ein Connector über Symbole erreicht, auch über mehrere Stufen. Makefiles, Skripte, Workflows, Tests und das aktive Testinventar wurden getrennt geprüft.

| Entfernt | Grund |
| --- | --- |
| `common/runtime/http_authorization_service.c/.h` | Der Dienst gehörte zu Envoy `ext_authz` und Traefik `forwardAuth`. Kein Connector erreicht ihn. |
| `common/tests/http_authorization_request_test.c` | Der Test bindet nur diesen Dienst ein und prüft nur ihn. |
| 15 Module in `common/src/` mit ihren Headern: `adapter`, `adapter_contract`, `artifact_layout`, `artifacts`, `blocking`, `build_contract`, `capability_matrix`, `connector_manifest`, `lifecycle_status`, `origin_governance`, `rule_error`, `rule_event`, `rule_merge`, `runtime_paths`, `runtime_report` | Kein Connector verwendet ein Symbol oder einen Header davon. HAProxy übersetzte fünf davon, ohne sie zu verwenden. |
| `connectors/haproxy/poc/spoe/` | Beispiele für den eingestellten SPOE-Weg. |
| `.codex/context/security/connectors/envoy.md`, `traefik.md` | Die Produkte liegen nicht auf `master`. |
| Job `connector-parser-fuzz` in `fuzz-common.yml` | Er prüfte die SPOP- und Autorisierungs-Parser. Der Header-Fuzz-Job bleibt. |
| Envoy- und Traefik-Abschnitte in der Fehlerpolicy, der Body-Hold-Policy, der Matrix zur Protokollparität und `common/README` | Sie beschrieben eingestellte Wege als aktuell. Datierte Verlaufsabschnitte bleiben. |
| 67 Change Records, zuletzt vor dem 2026-12-17 geändert | `reports/README.de.md` verlangt die Archivierung nach sieben Tagen. |

`common/runtime/response_companion_transport.c` bleibt. Der HAProxy-HTX-Filter bietet weiterhin `response-companion-socket` an, und diese Datei ist die einzige Gegenstelle seines Clients.

Pull Request 595 wurde gemergt, während dieser offen war. Er korrigierte `adapter.h` und `adapter_contract.c`, die diese Änderung entfernt. Die Löschung bleibt, weil nichts anderes sie nutzt. Die neuen Tests `common_contract_test` und `transaction_lifetime_test` bleiben in `run-unit-tests.sh`.

## Geänderte Dateien

- `common/`, `connectors/haproxy/`, `docs/`, `.codex/` und `.github/workflows/fuzz-common.yml` wie oben aufgeführt
- `reports/audits/change-records/README.de.md` mit der englischen Fassung
- `docs/AI-HANDOFF.de.md` mit der englischen Fassung
- Dieses Change-Record-Paar

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| `common/tests/run-unit-tests.sh`, normal und mit AddressSanitizer/UndefinedBehaviorSanitizer | exit 0, 2 Tests in beiden Modi |
| Build von Apache, NGINX, HAProxy-Overlay und gepatchtem lighttpd auf `1f76da80` und auf diesem Branch | alle bauen; keine neue Compilerwarnung |
| Echte HTTP/1.1-Anfragen an jeden der vier echten Hosts, beide Builds: Apache 83, NGINX 71, HAProxy 42, lighttpd 66 Prüfungen | gleiche Ergebnislisten vorher und nachher. Eine lighttpd-Antwort hängt vom Zeitverlauf ab und schwankt auf beiden Builds |
| 46 Teile von `make lint` mit dem neuen Framework | exit 0 für alle 46 |
| 12 Common-, HAProxy- und Connector-Prüfungen des Frameworks | exit 0 für alle 12 |
| Alle 412 verbliebenen Connector-Testmodule des Frameworks | kein neuer fehlschlagender Test gegenüber `87d2ba32`. 160 Module bestehen nicht, sie bestanden auch vorher nicht |
| `.codex`-Struktur- und Vererbungsprüfung mit 22 Tests | exit 0 |
| `make runtime-smoke-<host>` im Verzeichnisaufbau der CI, ein Lauf je Host | Apache 2 von 2, lighttpd 2 von 2 und HAProxy 10 von 10 Fällen bestehen. NGINX besteht 1 von 2, auf `87d2ba32` schlägt derselbe Fall aus demselben Grund fehl. NGINX endet deshalb mit exit 2. HAProxy und lighttpd enden mit exit 2 bei der Evidence-Prüfung. Beides geschieht auch ohne diese Änderung |
| Nach dem Merge mit `master` (595): Common-Unit-Tests, normal und mit Sanitizern | exit 0, 4 Tests in beiden Modi |
| Nach dem Merge: Build aller vier Hosts und echte HTTP/1.1-Anfragen (Apache 84, NGINX 72, HAProxy 43, lighttpd 67 Prüfungen) | alle bauen ohne Compilerwarnung; Ergebnislisten gleich wie bei Pull Request 595 allein. Vier lighttpd-Prüfungen mit fehlerhaften Chunks schlagen auf beiden fehl |
| Nach dem Merge: 46 Teile von `make lint` und alle 413 Connector-Testmodule, mit dem zusammengeführten Framework-Branch | exit 0 für alle 46 Teile; kein neuer fehlschlagender Test. 258 Module bestehen, 155 nicht, und diese 155 bestanden auch vorher nicht. Drei weitere Module in Unterpaketen, die in den früheren Läufen fehlten, zeigen nur Fehlschläge, die es auch auf `master` gibt |

## Security-Auswirkung

Das Verhalten der Connectoren ändert sich nicht. Der entfernte Code gehörte zu keinem Host-Build, abgesehen von fünf ungenutzten Objektdateien in HAProxy. Keine Prüfung, keine Grenze und keine Schwärzung wird schwächer.

## Runtime-Evidence

Die lokalen Host-Läufe sind Entwicklungsprüfungen. Es wurde keine laufbezogene Runtime-Evidence erhoben oder behauptet.

## Bekannte Einschränkungen

Die Änderung braucht die Framework-Revision, die die entfernten Dateien nicht mehr baut. Mit dem aktuellen Pin suchen die Framework-Prüfungen noch danach.

## Verbleibende Risiken

Ein externes Projekt, das die entfernten Header aus `common/include/msconnector/` verwendet hat, lässt sich nicht mehr übersetzen. Im Repository gibt es keinen solchen Nutzer.

## Nicht ausgeführte Prüfungen mit Begründung

- `make test-with-crs` und die MRTS-Kampagne: Die Pull-Request-CI führt den CRS-Workflow aus.
- HTTP/2- und HTTP/3-Verkehr: außerhalb des lokalen Testprofils.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde geprüft. Die Änderung wird als Draft-Pull-Request für CI und SonarQube Cloud ausgeliefert.
