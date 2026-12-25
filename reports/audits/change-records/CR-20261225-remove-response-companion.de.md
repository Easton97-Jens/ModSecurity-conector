# Change Record: CR-20261225-remove-response-companion

**Sprache:** [English](CR-20261225-remove-response-companion.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261225-remove-response-companion |
| Datum (UTC) | 2026-12-25 |
| Basis-Revision | `b0bb1d7b5866d198a81343d66d42dfb3e4105174` |

## Motivation und Problemstellung

Der HAProxy-Filter bot die Option `response-companion-socket` an. Damit konnte ein externer Agent die Antwortphasen über einen Unix-Socket an den Filter übergeben. Die Agenten, die sie nutzten, wurden mit den eingestellten Connectoren entfernt. Die Option hatte also kein Gegenstück mehr. Transport, Client und Verzeichnis der Übergaben blieben aber in der gemeinsamen Runtime, die alle vier Connectoren bauen. Die Eigentümerseite hat die Entfernung am 24.12.2026 freigegeben.

## Akzeptanzkriterien

- Keine Produktdatei enthält den Companion mehr.
- HAProxy und die gemeinsame Runtime lehnen die entfernten Einstellungen mit einer Meldung ab.
- Alle vier Connectoren bauen und verhalten sich wie vorher.

## Implementierungsentscheidung und Begründung

- Der HAProxy-Filter hat nur noch einen Weg: Er prüft alle vier Phasen im eigenen Prozess.
- Der Transaktionsvertrag behält die Phasen, die ein Connector selbst ausführt. Die zweite Phasenmenge für einen Companion und die zugehörigen Zuordnungsnummern entfallen.
- Die drei Einstellungen `response_companion_pending_limit`, `response_companion_total_limit` und `response_companion_ttl` sind jetzt unbekannte Einstellungen.
- `docs/migration.de.md` nennt jede entfernte Einstellung und was stattdessen zu tun ist.

Den Code für einen möglichen späteren Agenten zu behalten, wurde verworfen. Ohne einen solchen Agenten kann ihn niemand testen, und er wertet Daten von einem Socket aus.

## Geänderte Dateien

- Gelöscht: `common/runtime/msconnector_runtime_companion.c`, `common/runtime/response_companion_client.c` und `.h`, `common/runtime/response_companion_transport.c` und `.h`, `common/runtime/response_companion_protocol.h` und `common/tests/runtime_companion_capacity_test.c`
- `common/include/msconnector/`, `common/src/`, `common/runtime/`, `common/tests/`
- `connectors/haproxy/htx-overlay/`, `connectors/haproxy/src/`, `connectors/profile_registry.c`
- `README.md`, `docs/`, `examples/`, `common/docs/`, die README- und TODO-Dateien der Connectoren und ihre deutschen Fassungen
- `reports/connector-configuration-inventory.json`, generiert
- Dieses Change-Record-Paar

`runtime_companion_capacity_test.c` prüfte nur das gelöschte Verzeichnis der Übergaben. Die Tests der übrigen Runtime-Teile bleiben.

Kein Build, kein Test, kein Workflow und keine Lizenz braucht die gelöschten Dateien:

- Die Buildlisten der vier Connectoren, die Unit-Tests und das HAProxy-Overlay nennen sie nicht mehr.
- Das Framework akzeptiert seit Revision `dfb33f43` einen Connector ohne sie.
- Sie wurden in diesem Repository geschrieben und tragen keine Lizenz eines anderen Projekts.

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| Build von Apache, NGINX, HAProxy und lighttpd mit libModSecurity 3.0.18 | bestanden, keine Compilerwarnungen |
| Live-Prüfungen über HTTP/1.1 und HTTP/2 ohne TLS in `safe`, `strict` und `off` | Apache 239, NGINX 221, HAProxy 171, lighttpd 227 Prüfungen je Modus, 0 Fehler |
| Live-Prüfungen über TLS in `safe`, `strict` und `off` | dieselben Zahlen, 0 Fehler |
| Live-Prüfungen über HTTP/3 in `safe`, `strict` und `off` | NGINX 268 Prüfungen je Modus und HAProxy 216 Prüfungen je Modus, 0 Fehler |
| Live-Prüfungen mit CRS v4.30.0 | 24 Prüfungen je Host, 0 Fehler |
| Live-Prüfungen von Start, Reload und Stopp | 8 Prüfungen je Host, lighttpd 7, 0 Fehler |
| Live-Prüfungen mit komprimierten Antworten | Apache 63, NGINX 63, HAProxy 40, 0 Fehler; lighttpd 63 mit 5 oder 6 bekannten Abweichungen von `mod_deflate`, genauso wie vor dieser Änderung |
| `haproxy -c` mit `response-companion-socket` | als unbekannte Option abgelehnt |
| lighttpd-Start mit jeder der drei entfernten Einstellungen | als unbekannter Konfigurationsschlüssel verweigert |
| `common/tests/run-unit-tests.sh`, ohne und mit AddressSanitizer und UndefinedBehaviorSanitizer | bestanden |
| `make quick-check` mit Framework `0cfd1963` | bestanden |
| Prüfungen für Change Record, Links, Pfade und SPDX | bestanden |

## Security-Auswirkung

Die Änderung entfernt einen Listener und einen Protokollparser. Die Angriffsfläche wird dadurch kleiner. Entscheidungen, Grenzen und Aufräumen der vier Connectoren ändern sich nicht.

## Runtime-Evidence

Die Läufe auf den Hosts waren lokale Entwicklungsprüfungen mit libModSecurity 3.0.18. Die Prüfungen über HTTP/1.1, HTTP/2 und TLS liefen nach dem Merge von Parent #613; HTTP/3, CRS, Reload und Kompression liefen davor. #613 ändert nur Apache. Ein kanonischer Nachweislauf wurde weder erhoben noch behauptet.

## Bekannte Einschränkungen

- Eine Konfiguration, die noch eine der entfernten Einstellungen nennt, lässt sich nicht laden.

## Verbleibende Risiken

- Code außerhalb dieses Repositories, der die Companion-Funktionen der gemeinsamen Runtime verwendet, lässt sich nicht mehr übersetzen.

## Nicht ausgeführte Prüfungen mit Begründung

- Ein kanonischer Nachweislauf. Er braucht nach dem Merge eine saubere Parent- und Framework-Revision.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde gelesen. Leerraum, Links und die EN/DE-Paare wurden geprüft.
