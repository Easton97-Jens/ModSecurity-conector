# ModSecurity Connector

**Sprache:** [English](README.md) | Deutsch

libModSecurity direkt mit Apache, NGINX, HAProxy und lighttpd verbinden.
Dieses Repository enthält C/C++-Hostintegrationen, eine gemeinsame Runtime,
Konfigurationsbeispiele, Build-Steuerung und Werkzeuge zur Verhaltensprüfung.
Die Engine wertet Regeln aus; der native Connector liefert die Hostdaten und
übersetzt eine Entscheidung in eine Hostaktion.

## Status je Connector

Stand: 25.12.2026. Alle vier Connectoren haben die lokalen Live-Tests bestanden:
Phase 1 bis 4, die drei Phase-4-Modi und das OWASP CRS. Für den Produktivbetrieb
ist noch keiner freigegeben. [ADR-006](docs/decisions/ADR-006-production-readiness-criteria.de.md)
nennt die Kriterien, die ein Connector dafür erst erfüllen muss.

| Connector | Status | Getesteter Server und Protokolle | Nächste offene Arbeit |
| --- | --- | --- | --- |
| Apache | Funktioniert | 2.4.72: HTTP/1.1, HTTP/2 | Nur die unten genannten Punkte für alle vier ([TODO](connectors/apache/TODO.de.md)) |
| NGINX | Funktioniert | 1.31.11: HTTP/1.1, HTTP/2, HTTP/3 | Die HTTP/2- und HTTP/3-Tests über das Framework ausführen ([TODO](connectors/nginx/TODO.de.md)) |
| HAProxy | Funktioniert, braucht den gepatchten Build | 3.2.28: HTTP/1.1, HTTP/2, HTTP/3 | Regeln direkt in der HAProxy-Konfiguration annehmen ([TODO](connectors/haproxy/TODO.de.md)) |
| lighttpd | Funktioniert, braucht den gepatchten Build | 1.4.85: HTTP/1.1, HTTP/2 | Nur die unten genannten Punkte für alle vier ([TODO](connectors/lighttpd/TODO.de.md)) |

Bei allen vier fehlen ein aufgezeichneter Nachweislauf, Lasttests und
Capability-Flags für Audit-Log und Neuladen. Die Einzelheiten stehen unter
[Was jeder Connector kann](#was-jeder-connector-kann).

**Neu im Projekt?** Mit [Einstieg](docs/getting-started.de.md) beginnen und danach
unter [Beispiele](examples/README.de.md) einen Host wählen. Für eine vorhandene
Installation vor der Wiederverwendung der Konfiguration die
[Migration](docs/migration.de.md) lesen.

## Native Hostintegration wählen

| Host | Verbleibendes Profil | Integration |
| --- | --- | --- |
| Apache | `apache` | [Natives HTTPD-Modul](docs/connectors/apache.de.md) |
| NGINX | `nginx` | [Natives NGINX-HTTP-Modul](docs/connectors/nginx.de.md) |
| HAProxy | `haproxy-htx` | [In einen gepatchten Host einkompilierter HTX-Filter](docs/connectors/haproxy.de.md) |
| lighttpd | `lighttpd-patched` | [Natives Modul mit gepatchtem Host](docs/connectors/lighttpd.de.md) |

Der [Connector-Index](docs/connectors/README.de.md) beschreibt die Build-Grenze
jedes Wegs. Quellcode und Build-Erfolg belegen kein Host-Laufzeitverhalten;
dafür die [Body-Inspection-Matrix](docs/body-inspection-review-matrix.de.md)
und aktuelle Laufnachweise heranziehen.

## Was jeder Connector kann

Stand: 25.12.2026. Alle vier Connectoren wurden an einem laufenden Server mit
libModSecurity 3.0.18 getestet. „Ja“ heißt: Der Test war in den Modi `safe`,
`strict` und `off` erfolgreich.

| Fähigkeit | Apache | NGINX | HAProxy | lighttpd |
| --- | --- | --- | --- | --- |
| Getestete Serverversion | 2.4.72 | 1.31.11 | 3.2.28, gepatchter Build | 1.4.85, gepatchter Build |
| Erlauben, Sperren und Umleiten in Phase 1 bis 4 | Ja | Ja | Ja | Ja |
| [Antworten bis 64 KiB warten auf Phase 4](docs/phase4-response-result.de.md) | Ja | Ja | Ja, mit `tune.bufsize 81920` | Ja |
| Ein später Treffer wird protokolliert (`safe`) oder bricht die Antwort ab (`strict`, `off`) | Ja | Ja | Ja | Ja |
| Das Backend bekommt den Request-Body erst nach Phase 2 | [Ja](connectors/apache/README.de.md#request-body-zurückhalten) | Ja | Ja, mit [zwei Einstellungen](connectors/haproxy/README.de.md#phase-4-ergebnis-je-antworttyp) | Ja |
| [HTTP/2](docs/protocol-parity.de.md) mit und ohne TLS | Ja | Ja | Ja | Ja; TLS braucht eine Build-Option |
| [HTTP/3](docs/protocol-parity.de.md) | Kann der Server nicht | Ja | Ja, mit einer Build-Option | Kann der Server nicht |
| Der Server komprimiert Antworten (gzip) | Ja | Ja | Ja | Ja; Backend-Antworten über 64 KiB bleiben teils unkomprimiert |
| OWASP CRS 4.30.0 | Ja | Ja | Ja | Ja |
| Audit-Log und Neuladen ohne fehlgeschlagene Anfrage | Ja | Ja | Ja | Ja |
| Der Server lehnt eine fehlerhafte Regeldatei beim Start und beim Neuladen ab | Ja | Ja | Ja | Ja |
| Offene Arbeiten | [TODO](connectors/apache/TODO.de.md) | [TODO](connectors/nginx/TODO.de.md) | [TODO](connectors/haproxy/TODO.de.md) | [TODO](connectors/lighttpd/TODO.de.md) |

Auf keinem Server abgedeckt:

- Hat das Backend eine Antwort bereits komprimiert, sehen die Regeln ihren Text
  nicht. `Accept-Encoding` aus der Anfrage an das Backend entfernen und den
  Server komprimieren lassen.
- Das Laden von Regeln über eine URL ist abgeschaltet.
- Es waren lokale Tests. Es gibt keinen signierten Nachweislauf, keinen Lasttest
  und keine Freigabe für den Produktivbetrieb. In den Capability-Dateien steht
  deshalb `implemented_not_asserted` und nicht `verified`.

Die Server bereiten eine Anfrage unterschiedlich auf, bevor die Regeln sie
sehen. Die Unterschiede stehen im
[Connector-Index](docs/connectors/README.de.md#was-die-regeln-sehen).

## Schnellstart

Git, Make und die im [Build-Guide](docs/build/README.de.md) beschriebenen
Voraussetzungen verwenden. Toolchain- und Framework-Revisionen folgen dem
eingecheckten [Vertrag für Versions-Pins](docs/reference/version-pins.de.md),
nicht der zufällig neuesten Version auf dem Rechner.

```sh
git clone --recurse-submodules https://github.com/Easton97-Jens/ModSecurity-conector.git
cd ModSecurity-conector
make check-framework
make check-active-inventory
make quick-check
```

Bei einem vorhandenen Clone ohne Submodule zuerst
`git submodule update --init --recursive` ausführen. `FRAMEWORK_ROOT` zeigt
normalerweise auf `modules/ModSecurity-test-Framework`; nur mit einem
vertrauenswürdigen passenden Checkout überschreiben.

`make check-active-inventory` prüft das gesamte ausgewählte Testinventar,
ohne Tests zu starten. `make quick-check` führt statische Prüfungen und
zugelassene funktionale Teilmengen aus. Keiner der Befehle qualifiziert jeden
Host und jedes Profil für den Betrieb. `make test` führt die aktive Auswahl
aus und benötigt deren tatsächliche Compiler-, SDK- und Hostvoraussetzungen.
Fehlende Voraussetzungen dürfen nicht als Erfolg dargestellt werden.

## Befehle nach Aufgabe

Befehle im Repository-Hauptverzeichnis ausführen. Das Root-`Makefile` ist die
Befehlsreferenz; die verlinkten Guides beschreiben Voraussetzungen und Ausgaben.

| Aufgabe | Befehl oder Guide | Aussage des Ergebnisses |
| --- | --- | --- |
| Checkout prüfen | `make quick-check` | Statische Verträge und ausgewählte funktionale Teilmengen |
| Testauswahl ohne Ausführung prüfen | `make check-active-inventory` | Zulässigkeit des vollständigen aktiven Inventars |
| Standard-Testauswahl ausführen | `make test` | Ergebnisse der tatsächlich ausgewählten und ausgeführten Fälle |
| Eine Integration bauen | `make build-nginx` | Build-Erfolg dieser Route, kein Traffic-Verhalten |
| Hostkonfiguration validieren | `make check-config-apache` | Laden der Konfiguration, kein P1–P4-Laufzeitnachweis |
| Dokumentationspaare und Links prüfen | `make check-bilingual-docs` / `make check-doc-links` | Konsistenz der Dokumentation |
| Einen aufgezeichneten Lauf einordnen | [Tests und Nachweise](docs/testing-and-evidence.de.md) | Exaktes Profil, Regeln, Run-ID, Artefakte und Einschränkungen |

Normale lokale und CI-Tests verwenden eine gemeinsame maßgebliche Auswahl:
[config/testing/active-cases.json](modules/ModSecurity-test-Framework/connector_suite/config/testing/active-cases.json). Die
Kerngrenze von 100 Fällen und die getrennt autorisierte geschützte
Offline-Python-Ausnahme werden getrennt gezählt; die Ausnahme ergänzt keine
Connector-E2E-Fälle. Für Fallzahlen das Inventar und dessen Prüfausgabe
verwenden, statt aus einem Befehlsnamen vollständige Abdeckung abzuleiten.

Full-Lifecycle-Kampagnen sind Spezialarbeit und nicht der automatische nächste
Schritt. Sie benötigen einen gesonderten aktuellen Auftrag und
`ON_DEMAND_TESTS=1`. Das Flag ist keine allgemeine Umgehung und eröffnet keine
abgeschlossene I12-Arbeit erneut. Geschützte NGINX-Hostprüfungen behalten ihren
separat kontrollierten Ausführungsweg für den exakten Commit.

## Body-Inspection und Phase 4

| Phase | An die Engine gelieferte Daten |
| --- | --- |
| P1 | Request-Header |
| P2 | Request-Body |
| P3 | Response-Header |
| P4 | Response-Body |

**Body-Inspection-Limits gehören zu libModSecurity.** Request-Policy mit
`SecRequestBodyLimit`, `SecRequestBodyNoFilesLimit` und
`SecRequestBodyLimitAction` konfigurieren; Response-Policy mit
`SecResponseBodyLimit` und `SecResponseBodyLimitAction`. Body-Zugriff und
Response-MIME-Auswahl bleiben ebenfalls Engine-Einstellungen. Ohne explizite
Engine-Direktiven gilt die native Engine-Semantik; der Connector darf keine
Ersatzstandards einfügen oder Eingaben auf einen selbst gewählten
Inspection-Präfix kürzen.

| Phase-4-Modus | Bedeutung | Bedeutet nicht |
| --- | --- | --- |
| `off` | Native Interventions-/Fehlerbehandlung ohne zusätzliche Safe-/Strict-Late-Action-Policy | Engine oder Response-Inspection sind deaktiviert |
| `safe` | Unterstützte vorsichtige Behandlung einer Entscheidung nach Beginn der Response-Ausgabe | Native Reject-Ergebnisse oder echte Verarbeitungsfehler dürfen ignoriert werden |
| `strict` | Unterstützte strikte späte Hostaktion des ausgewählten Profils | Jedes Profil kann eine bereits begonnene Response abbrechen |

`all` ist ein Beispiellayout und kein vierter Phase-4-Modus. Eine
Strict-Konfiguration kann bereits beim Start abgewiesen werden, wenn dem
Profil die benötigte Hostaktion fehlt. Modi wählen niemals ein
Body-Größenlimit oder eine Engine-Limitaktion.

Alte Einstellungen wie `request_body_limit`, `response_body_limit`,
`body_limit_action` und `modsecurity_phase4_body_limit` wurden entfernt und
werden nicht stillschweigend als Kompatibilitätsoptionen akzeptiert. Den
[Migrationsguide](docs/migration.de.md) und den maßgeblichen
[Body-Limit-Vertrag](docs/phase4-mode-budget.de.md) beachten.
Arbeitsbuffer, einzelne Frames/Nachrichten, Metadaten, Timeouts, Dateiprüfungen
und die dokumentierten Host-Autorisierungslimits bleiben getrennte
Sicherheitsgrenzen.

## Repository-Übersicht

| Pfad | Inhalt |
| --- | --- |
| `common/` | Connector-neutrale Runtime-Verträge und gemeinsame Unterstützung |
| `connectors/` | Hostspezifischer Source, Integration, Metadaten und Harnesses |
| `docs/` | Nutzeranleitungen, Architektur, Verträge, Betrieb und Referenzen |
| `examples/` | Anzupassende und zu validierende Host-/Profilkonfigurationen |
| `ci/` und `tests/` | Parent-Prüfungen, Steuerung und Regressionstests |
| `reports/` | Laufbezogene Berichte, aktuelle Zusammenfassungen und historische Aufzeichnungen |
| `licenses/` | Externe Herkunft, Source-Basen und aufbewahrte Upstream-Hinweise |
| `modules/ModSecurity-test-Framework/` | Unabhängiges Framework-Submodule mit wiederverwendbaren Fällen, Schemas, Runnern und Normalizern |

Generierte Builds, Cache, Runtime, Logs und Nachweise außerhalb des Checkouts
halten. Dokumentierte Pfade wie `BUILD_ROOT` und `EVIDENCE_ROOT` sowie nicht
geheime, dateisystemsichere Run-IDs verwenden. Credentials oder sensible
Traffic-Bodies gehören niemals in versionierte Beispiele oder Review-Artefakte.

## Ergebnisse, Sicherheit und Herkunft

Ein erfolgreicher Build, Konfigurationscheck, eine Capability-Deklaration, ein
Smoke-Test oder Scanner belegt nur seinen eigenen Umfang. Diese README
behauptet keine Produktionsreife, CRS-Vollständigkeit, vollständige HTTP/2-
oder HTTP/3-Abdeckung, vollständige Matrix oder Strict-Unterstützung aller
Profile. [Reports](reports/README.de.md) beschreiben aufgezeichnete Läufe;
[Betrieb und Sicherheit](docs/operations-and-security.de.md) behandelt
Deployment-Entscheidungen. Schwachstellen gemäß [SECURITY.de.md](SECURITY.de.md)
melden.

### Lizenz

Projekteigene Inhalte stehen unter der [Apache License, Version 2.0](LICENSE).
Für Inhalte Dritter gelten die jeweiligen Lizenzbedingungen. Die
[Drittquellenhinweise](licenses/README.de.md) dokumentieren die Upstream-Quellen,
lokale Anpassungen und die aufbewahrten Hinweise. Die Herkunft einzelner
Dateien ist in den passenden `ORIGIN.md`- und `SOURCE_MAP.json`-Dateien beschrieben.

## Dokumentation

Der [Dokumentationsindex](docs/README.de.md) verlinkt aktuelle Konfigurations-
und Body-Inspection-Verträge, Compiler-Guides, aktive Tests, Versions-Pins,
CI-/Sonar-Analyse, Evidence-Abschlüsse und Betriebshinweise. Englisch und
Deutsch werden gemeinsam gepflegt. Generierte Referenzen müssen über ihre
Quelle bzw. ihren Generator geändert werden, nicht isoliert von Hand.
