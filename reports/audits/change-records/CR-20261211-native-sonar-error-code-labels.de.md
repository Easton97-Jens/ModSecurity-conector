# Change Record: CR-20261211-native-sonar-error-code-labels

**Sprache:** [English](CR-20261211-native-sonar-error-code-labels.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261211-native-sonar-error-code-labels |
| Datum (UTC) | 2026-12-11 |
| Basis-Revision | `958c99a0c6641ec3e9e368204eab5083d2873b91` |

## Motivation und Problemstellung

Der Native-target-SonarQube-Cloud-Workflow auf der Basisrevision scheitert an den Gates für Traefik Engine, Traefik forwardAuth und drei Envoy-Projekte. Jedes Projekt meldet drei New-Code-Pfade `csecurity:S5145` von vertrauenswürdigen Autorisierungs-Callbacks zum klassifizierten Fehlerlog. Die Quellenprüfung fand an diesem Sink keine beliebigen Callback-Bytes: Das Quellenlabel ist auf feste Werte begrenzt, der Fehlername stammt aus einer statischen Literaltabelle und Request-/Transaktionsdaten werden nicht ausgegeben. Der Tabellenzugriff über die Übersetzungseinheitsgrenze ist für den Analyzer möglicherweise nicht als geschlossene Literalzuordnung erkennbar.

## Akzeptanzkriterien

- `msconnector_error_code_name()` liefert für jeden vorhandenen Fehlercode dasselbe feste Label und für unbekannte Codes `internal`.
- Das Autorisierungslog bleibt bei einer feindlichen Callback-Quelle eine einzige begrenzte Klassifikationszeile; die vorhandene Regression mit echtem Callback und legitimes Common-Verhalten bestehen.
- Die fokussierte C17-Prüfung mit Warnungen als Fehler und die Common-Unit-Suite bestehen. Aktuelle CI und alle fünf betroffenen Native-SonarCloud-Projektgates sind vor einem Qualitätsclaim zurückzulesen.

## Implementierungsentscheidung und Begründung

Nur die Namensauflösung in `common/src/error.c` wird durch einen geschlossenen `switch` mit Stringliteral-Rückgaben ersetzt. Die vorhandene Beschreibungstabelle für `msconnector_error_default_message()` bleibt erhalten; Status, Quellen-Allowlist, Konfiguration und Logformat bleiben unverändert. Damit wird die Grenze aus festen Literalen direkt an der öffentlichen Funktion sichtbar, ohne Suppression oder Gateänderung. Die Parität zwischen Tabelle und Switch wurde für alle 21 vorhandenen Code-/Namenpaare und den Fallback `internal` geprüft.

## Geänderte Dateien

- `common/src/error.c`
- `reports/audits/change-records/CR-20261211-native-sonar-error-code-labels.md`
- `reports/audits/change-records/CR-20261211-native-sonar-error-code-labels.de.md`

## Ausgeführte Befehle

- Manuelles `analyze secrets --stdin` über `rtk bypass /usr/local/bin/sonar-with-env`: Exit 0 für die geänderte Quelle und dieses Record-Paar nach dem Edit.
- `rtk bypass cc -std=c17 -Wall -Wextra -Werror -Wconversion -Icommon/include -fsyntax-only common/src/error.c`: Exit 0.
- `rtk bypass env ... make test-common-unit` mit externem libModSecurity-3.0.17-Header-/Bibliothekscache und externem `OUTPUT_ROOT`: Exit 0. Plain und ASan/UBSan bestanden jeweils Response-Companion-Kapazität, Autorisierungsrequest, Traefik-Engine-Protokoll und HAProxy-SPOP-Decoder.
- `rtk bypass git diff --check`: Exit 0 nach dem Ausfüllen des Record-Paars; Staged-Diff-Prüfung Exit 0.
- `rtk bypass env FRAMEWORK_ROOT=<parent-worktree>/modules/ModSecurity-test-Framework ... make check-bilingual-docs` und `make check-doc-links`: jeweils Exit 0 auf dem gepinnten Framework `02db2e5f`.
- `rtk bypass env ... python3 ci/tools/new-change-record.py check`: Exit 0 (Strukturprüfung). Framework-Record-Vertragstest: 4/4 PASS. Ein älterer im Traceability-Dokument genannter Parent-`tests.*`-Unit-Aufruf scheiterte beim Import, weil diese Module im aktuellen Parent-Checkout nicht existieren; der aktuelle Framework-Vertragstest bestand danach.
- Read-only-Sonar-CLI-Quality-Gate-Abfragen für die fünf expliziten Native-Projektkeys auf Basis-`master`: jeweils ERROR bei `new_security_rating` (B) mit drei S5145-Pfaden. Dies sind Basisbefunde, kein Ergebnis für die neue Quelle.

## Security-Auswirkung

Das geprüfte Fehlerlog schreibt nur feste Connector-/Profilklassifikationen, das allowlistbegrenzte Quellenlabel und den Fehlercodenamen. Eine feindliche Callback-CR/LF-Quelle wurde bereits zu `unknown`; für die drei gemeldeten Pfade wurde keine Log-Injection-Schwachstelle validiert. Die Änderung bewahrt diese Invariante und macht die Abbildung des Fehlernamens auf feste Literale ausdrücklich sichtbar. Sie schwächt Redaction nicht ab und erlaubt weder Request-IDs, Header, Bodies noch Transaktionsbytes in der Diagnosezeile.

## Runtime-Evidence

Der Common-Unit-Test ruft den echten Autorisierungs-Completion-Callback auf und prüft eine einzige sichere stderr-Zeile sowie den unveränderten HTTP-Fehlerstatus. Das ist ein Unit-/Integrationsgrenztest, kein neuer Traefik- oder Envoy-Host-, Client-Wire-, CRS- oder H2-Beleg.

## Bekannte Einschränkungen

Der wiederverwendete externe SDK-Cache reichte für lokale Kompilierung und Unit-Ausführung, aber dieser Lauf baute libModSecurity nicht selbst aus der aktuellen Revision neu. SonarClouds CFamily-Analyzer und das aktuelle PR-Quality-Gate haben diese Änderung noch nicht geprüft. Ein direkter Host-Runtime-Retake gehört zur separaten Chat-07-Arbeit.

## Verbleibende Risiken

Der Analyzer kann trotz des expliziten Switches noch einen oder mehrere Callback-Pfade melden. Dann müssen der aktuelle Flow und der tatsächliche Sink erneut geprüft werden, ohne Regelunterdrückung oder vorschnelle False-Positive-Einstufung. Der Native-target-Workflow auf Parent-`master` bleibt bis zu einer separat geprüften Integration fehlgeschlagen.

## Nicht ausgeführte Prüfungen mit Begründung

Für diesen neuen Quellstand gibt es noch keinen PR-/CI-/SonarCloud-Lauf; Delivery und unabhängige Gates stehen aus. Ein neuer Traefik-/Envoy-Hostruntime-Lauf liegt außerhalb dieser fokussierten Quellklärung für die Logklassifikation und wird unter Chat 07 gesondert verfolgt.

## Finaler Diff- und Review-Status

Quelldiff und statische Tabellen-/Switch-Parität wurden lokal geprüft. Dokumentations- und lokale Diffprüfungen bestanden; Staged-Diff-Prüfung bestand; PR-Review, aktuelle CI und Merge stehen aus; dieser Record behauptet weder Merge noch vollständigen Chat-07-Abschluss.
