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

Die vollständige archivierte Runner-Regression zeigte zusätzlich zwei Make-Eingabepfade: Die Traefik-Aufrufervariablen wurden erst eingefroren, nachdem die Revisionsabfrage bereits eine Shell-Umgebung aufgebaut hatte; Interpreterwerte wurden direkt in Traefik- und Root-Testrezepte eingesetzt. Aufrufertext mit Make-Funktionen oder Shell-Syntax konnte dadurch ausgewertet werden. Dieser Record umfasst die fokussierte Korrektur zum Abschluss dieser Regression.

## Akzeptanzkriterien

- `msconnector_error_code_name()` liefert für jeden vorhandenen Fehlercode dasselbe feste Label und für unbekannte Codes `internal`.
- Das Autorisierungslog bleibt bei einer feindlichen Callback-Quelle eine einzige begrenzte Klassifikationszeile; die vorhandene Regression mit echtem Callback und legitimes Common-Verhalten bestehen.
- Traefik-Aufrufervariablen bleiben vor der ersten Shell-Abfrage literal; Interpreterpfade bleiben in den Traefik- und Root-Framework-Testrezepten ein einzelnes ausführbares Argument. Alle 14 archivierten Selected-Runner-Tests bestehen mit erhaltenen Assertions für feindliche Eingaben.
- Die fokussierte C17-Prüfung mit Warnungen als Fehler und die Common-Unit-Suite bestehen. Aktuelle CI und alle fünf betroffenen Native-SonarCloud-Projektgates sind vor einem Qualitätsclaim zurückzulesen.

## Implementierungsentscheidung und Begründung

Nur die Namensauflösung in `common/src/error.c` wird durch einen geschlossenen `switch` mit Stringliteral-Rückgaben ersetzt. Die vorhandene Beschreibungstabelle für `msconnector_error_default_message()` bleibt erhalten; Status, Quellen-Allowlist, Konfiguration und Logformat bleiben unverändert. Damit wird die Grenze aus festen Literalen direkt an der öffentlichen Funktion sichtbar, ohne Suppression oder Gateänderung. Die Parität zwischen Tabelle und Switch wurde für alle 21 vorhandenen Code-/Namenpaare und den Fallback `internal` geprüft.

Traefik friert `PYTHON`, `TRAEFIK_BIN` und beide Socket-Parent-Variablen nun vor dem ersten `$(shell)`-Aufruf ein. Die öffentliche Deklaration von `ACTIVE_TEST_RUNNER` behält die exakte Framework-Delegationssignatur. Jedes der vier aufrufenden Ziele verwendet einen privaten Override, der den literal exportierten Interpreter über quotierte Shell-Umgebungsexpansion aufruft. Damit bleibt die gepinnte Architekturprüfung erfüllt und `PYTHON` für Voraussetzungen, nachfolgende Skripte und rekursive Make-Aufrufe unverändert. Der Override verhindert außerdem, dass Aufrufer diese Framework-Runnerbefehle ersetzen. Das Root-Makefile friert vom Aufrufer gesetztes `PYTHON` vor der Revisionsabfrage ein und hält den aufgelösten Interpreter im exportierten `PYTHON_EXEC` fest. Ein zielprivater Override expandiert `PYTHON` für die nativen und Go-Framework-Testeinstiege zur quotierten Shell-Umgebungsreferenz. Damit bleibt der Interpreterpfad ein einzelnes ausführbares Argument und das exakte, vom gepinnten Framework-Checker erwartete Delegationsrezept erhalten; der private Override erreicht keine Voraussetzungen. Repositoryeigene Interpreterdefaults bleiben auswertbar.

## Geänderte Dateien

- `common/src/error.c`
- `Makefile`
- `connectors/traefik/Makefile`
- `reports/audits/change-records/CR-20261211-native-sonar-error-code-labels.md`
- `reports/audits/change-records/CR-20261211-native-sonar-error-code-labels.de.md`

## Ausgeführte Befehle

- Manuelles `analyze secrets --stdin` über `rtk bypass /usr/local/bin/sonar-with-env`: Exit 0 für die geänderte Quelle und dieses Record-Paar nach dem Edit.
- `rtk bypass cc -std=c17 -Wall -Wextra -Werror -Wconversion -Icommon/include -fsyntax-only common/src/error.c`: Exit 0.
- `rtk bypass env ... make test-common-unit` mit externem libModSecurity-3.0.17-Header-/Bibliothekscache und externem `OUTPUT_ROOT`: Exit 0. Plain und ASan/UBSan bestanden jeweils Response-Companion-Kapazität, Autorisierungsrequest, Traefik-Engine-Protokoll und HAProxy-SPOP-Decoder.
- Nach der Kompatibilitätsänderung des Root-Rezepts endete `rtk bypass git diff --check` auf den aktuellen lokalen Änderungen mit Exit 0. Die frühere Staged-Diff-Prüfung endete ebenfalls mit Exit 0; eine Staged-Prüfung für den finalen Commit steht aus.
- Nach der Kompatibilitätsänderung des Root-Rezepts endeten die zweisprachige Parent-Dokumentationsprüfung, die Linkprüfung und `ci/tools/new-change-record.py check` auf den aktuellen lokalen Änderungen jeweils mit Exit 0. Aufgabenlauf `t07-resume-20261211` hält die Logs unter `final-local-current/` fest.
- `rtk bypass env ... python3 ci/tools/new-change-record.py check`: Exit 0 (Strukturprüfung). Framework-Record-Vertragstest: 4/4 PASS. Ein älterer im Traceability-Dokument genannter Parent-`tests.*`-Unit-Aufruf scheiterte beim Import, weil diese Module im aktuellen Parent-Checkout nicht existieren; der aktuelle Framework-Vertragstest bestand danach.
- Read-only-Sonar-CLI-Quality-Gate-Abfragen für die fünf expliziten Native-Projektkeys auf Basis-`master`-Revision `958c99a0c6641ec3e9e368204eab5083d2873b91`: jeweils ERROR bei `new_security_rating` (B) mit drei S5145-Pfaden. Dies sind Basisbefunde, kein Ergebnis für die neue Quelle.

- Vollständiges archiviertes Modul `test_no_crs_selected_runner_wiring` mit exaktem Python 3.15.2, expliziten Parent-/Framework-Wurzeln, `TEST_ROOT`, `PYTHONPATH` und `ON_DEMAND_TESTS=1`: Exit 0, 13/13 Tests nach den Make-Korrekturen bestanden. Aufgabenlauf `t07-resume-20261211`, artefaktrelatives Log `framework-tests/selected-runner-after-root-make-fix.log`; die zugehörige `.exit.json` hält Aufruf und Revisionsidentitäten fest. Beide Worktrees enthielten die beschriebenen lokalen Änderungen; dies ist noch kein Retest auf finalen Commits.
- Nach der Kompatibilitätsänderung des Root-Rezepts endete der gepinnte Remaining-Connectors-Build-Wiring-Checker mit Exit 0 (`parent-tests/checker-compatible/checker.log`). Das vollständige archivierte Modul `test_no_crs_selected_runner_wiring` bestand 14/14 Tests mit Exit 0 (`framework-tests/root-recipe/selected-full.log`), einschließlich beider Regressionen für das native und das Go-Root-Rezept. Diese Ergebnisse decken die aktuellen lokalen Änderungen ab und ersetzen keine CI- oder Hostbelege auf finalen Commits.
- PR-Head `00e13a753fc89c15dd911d7bfef3bfaff3850259` zeigte denselben Architekturprüfungsfehler in Lint, Common und NGINX: Die quotierte Traefik-Runnerdeklaration entsprach nicht der gepinnten öffentlichen Runnersignatur. Diese historischen CI-Läufe bleiben fehlgeschlagen. Nach der zielgebundenen Runnerkorrektur beobachtete der Hauptagent Exit 0 für den gepinnten Architekturchecker, alle 14 archivierten Selected-Runner-Tests, zweisprachige Parent-Dokumentation und Links sowie den Change-Record-Checker. Aufgabenlauf `t07-resume-20261211` hält `parent-architecture-fix/architecture.log`, `parent-architecture-fix/selected-runner.log`, `parent-architecture-fix/parent-documentation.log` und `parent-architecture-fix/parent-record.log` fest.
- Der Hauptagent rief außerdem den tatsächlichen Traefik-Runner `test-engine-service` mit einem feindlichen Interpreterpfad auf: Exit 0, exakte NUL-getrennte Argumente, kein Injection-Marker und Zurückweisung eines vom Aufrufer gesetzten Runner-Overrides. Die Belege liegen unter `parent-architecture-fix/actual-traefik-runner/probe.exit.json` und `parent-architecture-fix/actual-traefik-runner/probe.log` im selben Aufgabenlauf. Diese Prüfungen decken lokale Änderungen ab; finale CI-, SonarCloud- und Hostabnahme stehen aus.
- PR #516 hatte auf Head `149e9a6de88723594632e46566e46d94e4f07c34` 20/20 erfolgreiche PR-Workflows sowie Quality Gate OK mit 0 neuen OPEN/CONFIRMED-Issues und 0 Hotspots im Parent-Hauptprojekt und allen fünf betroffenen Native-Projekten. Diese Ergebnisse liegen vor den Make-Änderungen und bestätigen den finalen Head nicht.

## Security-Auswirkung

Das geprüfte Fehlerlog schreibt nur feste Connector-/Profilklassifikationen, das allowlistbegrenzte Quellenlabel und den Fehlercodenamen. Eine feindliche Callback-CR/LF-Quelle wurde bereits zu `unknown`; für die drei gemeldeten Pfade wurde keine Log-Injection-Schwachstelle validiert. Die Änderung bewahrt diese Invariante und macht die Abbildung des Fehlernamens auf feste Literale ausdrücklich sichtbar. Sie schwächt Redaction nicht ab und erlaubt weder Request-IDs, Header, Bodies noch Transaktionsbytes in der Diagnosezeile.

Die Make-Korrektur betrifft vom Aufrufer kontrollierte Build-Eingaben, keinen beobachteten Remote-Requestpfad. Sie verhindert frühe Make-Funktionsauswertung und Shell-Interpretation von Interpreterwerten; die Tests für feindliche Eingaben bleiben erhalten.

## Runtime-Evidence

Der Common-Unit-Test ruft den echten Autorisierungs-Completion-Callback auf und prüft eine einzige sichere stderr-Zeile sowie den unveränderten HTTP-Fehlerstatus. Das ist ein Unit-/Integrationsgrenztest, kein neuer Traefik- oder Envoy-Host-, Client-Wire-, CRS- oder H2-Beleg.

Native-H1-Safe-Kandidat `t07nativeh1safe20261211d` lief auf Parent `149e9a6de88723594632e46566e46d94e4f07c34` und Framework `6367946c0a43d20f0a17172a87fa1c8102b71028`. Seine Quellstage endete mit Exit 0; alle 11 ausgewählten Fälle bestanden mit verifiziertem Hostprozess, Readiness, Clientinteraktion und Cleanup. Das kanonische Ergebnis ist dennoch FAIL und der umschließende Befehl endete mit Exit 2, weil sich der Framework-Worktree während des Laufs änderte. Das Ergebnis bleibt ohne Hochstufung erhalten; ein sauberer Retake auf finalen Commits ist erforderlich. Aufgabenlauf `t07-resume-20261211` enthält die artefaktrelative Receipt `host-native-safe-candidate/native-run-d.exit.json` und das Ergebnis `host-native-safe-candidate/evidence/no-crs-evidence/traefik/t07nativeh1safe20261211d/result.json`.

Native-H1-Safe-Kandidat `t07nativeh1safe20261211e` lief auf den sauberen Ständen Parent `a285df1b62b834a24af3347a5542d102a45b245d` und Framework `67b093e5d4362f228598ea14d5fff579d65626b0`. Der umschließende Befehl endete mit Exit 0 und das kanonische Ergebnis ist PASS: 11/11 Fälle bestanden, mit 0 FAIL-, BLOCKED-, NOT_EXECUTED- oder UNSUPPORTED-Fällen. Hostprozess, Readiness, Clientinteraktion, Konfiguration, Ergebnis und Cleanup wurden mit Traefik 3.7.17 bestätigt. Aufgabenlauf `t07-resume-20261211` enthält die artefaktrelative Receipt `host-native-safe-candidate/native-run-e.exit.json` und das Ergebnis `host-native-safe-candidate/evidence/no-crs-evidence/traefik/t07nativeh1safe20261211e/result.json`. Dieses Ergebnis bestätigt ausschließlich diese Revisionen. Die spätere Kompatibilitätsänderung des Root-Rezepts erfordert einen weiteren sauberen Retake auf finalen Commits; der vollständige Chat-07-Abschluss steht weiter aus.

## Bekannte Einschränkungen

Der wiederverwendete externe SDK-Cache reichte für lokale Kompilierung und Unit-Ausführung, aber dieser Lauf baute libModSecurity nicht selbst aus der aktuellen Revision neu. Die frühere PR-Analyse prüfte den Literal-Label-Commit; aktuelle CI und SonarCloud müssen nach den Make-Änderungen erneut laufen. Der erfolgreiche Kandidat e liegt vor der Kompatibilitätsänderung des Root-Rezepts; der Host-Retake auf finalen Commits bleibt deshalb erforderlich.

## Verbleibende Risiken

Der Analyzer kann trotz des expliziten Switches noch einen oder mehrere Callback-Pfade melden. Dann müssen der aktuelle Flow und der tatsächliche Sink erneut geprüft werden, ohne Regelunterdrückung oder vorschnelle False-Positive-Einstufung. Der hier zitierte fehlgeschlagene Parent-Native-target-Workflow gehört zur Basis-`master`-Revision `958c99a0c6641ec3e9e368204eab5083d2873b91`; er belegt keinen Gatestatus der späteren `master`-Revision `981db3395832765d5a353e19408b1a51d7b0ba65`.

## Nicht ausgeführte Prüfungen mit Begründung

PR-/CI-/SonarCloud-Prüfungen auf dem finalen Head, ein sauberer Native-H1-Safe-Retake nach der Kompatibilitätsänderung des Root-Rezepts und die weiteren Chat-07-Host-/Abschlusspflichten stehen aus. Das lokale Ergebnis der 14 Tests ersetzt diese Prüfungen nicht.

## Finaler Diff- und Review-Status

Quelldiff und statische Tabellen-/Switch-Parität wurden lokal geprüft. Parent-Dokumentation, Links, Change-Record-Validierung, gepinnter Build-Wiring-Checker, alle 14 archivierten Selected-Runner-Tests und die lokale Diffprüfung bestanden nach der Kompatibilitätsänderung des Root-Rezepts. Die nachfolgende Traefik-Runnerkorrektur bestand außerdem den gepinnten Architekturchecker, alle 14 archivierten Selected-Runner-Tests, Dokumentations- und Record-Prüfungen sowie eine tatsächliche Runnerprobe mit feindlichem Interpreterpfad. Diese Prüfungen decken lokale Änderungen ab; Staged-Diff- und Review-Prüfungen auf finalen Commits, aktuelle CI und SonarCloud, Host-Retake und Merge stehen aus. PR #516 ist offen; dieser Record behauptet weder Merge noch vollständigen Chat-07-Abschluss.
