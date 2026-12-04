# Change Record: CR-20261204-b10-unit-tests-every-pr

**Sprache:** [English](CR-20261204-b10-unit-tests-every-pr.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261204-b10-unit-tests-every-pr |
| Datum (UTC) | 2026-12-04 |
| Basis-Revision | `017ba7ff6c94a99f6de7ee336976613bd44bda01` |

## Motivation und Problemstellung

Review-Punkt B10 stellte fest, dass die Common- und Connector-Unit-Tests, der
Nebenläufigkeits-Benchmark und der ThreadSanitizer-Lauf nur wöchentlich und
bei Pull-Requests starten, die die aufgeführten Pfade ändern. Ein
Pull-Request, der anderen Connector-Code, das gepinnte Framework oder
Build-Dateien ändert, startet sie nicht, obwohl die Tests Common- und
Connector-Quellen linken und in wenigen Minuten laufen.

## Akzeptanzkriterien

- `common-runtime-concurrency.yml` läuft bei jedem Pull-Request, ohne
  Pfadfilter; der wöchentliche Zeitplan und der manuelle Start bleiben.
- Job, Schritte, Berechtigungen und gepinnte Actions bleiben unverändert.
- Die Common-README (EN/DE) nennt den neuen Auslöser.

## Implementierungsentscheidung und Begründung

- Der Job dauerte an #505 etwa sieben Minuten: sechs für den Build der
  gepinnten libModSecurity, 33 Sekunden für die Unit-Tests (normal und
  ASan/UBSan) und neun Sekunden für Benchmark und ThreadSanitizer. Er läuft
  parallel zu den längeren Runtime-Jobs, verlängert die CI also nicht.
- Den Pfadfilter zu entfernen ist einfacher und weniger fehleranfällig, als
  die Unit-Tests in einen zweiten Job oder Workflow mit doppeltem
  Bereitstellungsschritt auszulagern. Eine Pfadliste müsste zudem mit jedem
  neuen Test wachsen.
- Die Concurrency-Gruppe mit `cancel-in-progress` hält einen Lauf je Branch.

## Geänderte Dateien

- `.github/workflows/common-runtime-concurrency.yml`
- `common/README.md`
- `common/README.de.md`
- `reports/audits/change-records/CR-20261204-b10-unit-tests-every-pr.md`
- `reports/audits/change-records/CR-20261204-b10-unit-tests-every-pr.de.md`

## Ausgeführte Befehle

- `actionlint` und `zizmor --offline` auf den Workflow: bestanden, keine
  Funde.
- `make check-ci-security-contract check-bilingual-docs check-doc-links
  check-repository-architecture`: bestanden.
- `ci/tools/new-change-record.py check`, `ci/tools/spdx-headers.py --check`,
  `git diff --check`: bestanden.
- `make check-python-version-contract`, das den Job dieses Workflows führt,
  schlägt an einem Shell-Anführungszeichen in
  `reusable-five-connectors-profile.yml` fehl, einer Datei, die diese Änderung
  nicht berührt.

## Security-Auswirkung

Keine auf das Produktverhalten. Der Workflow behält `permissions: {}` auf
oberster Ebene, `contents: read` für den Job, gepinnte Actions und
`persist-credentials: false`. Mehr Pull-Requests durchlaufen jetzt die
Sanitizer- und ThreadSanitizer-Builds.

## Runtime-Evidence

Keine; die Änderung betrifft nur, wann ein bestehender CI-Job läuft.

## Bekannte Einschränkungen

- Connector-Pfade, die nur die On-Demand-Tests des Frameworks abdecken
  (Framework-Punkt F1), bleiben außerhalb dieses Workflows.

## Verbleibende Risiken

Der Job kostet bei jedem Pull-Request Runner-Minuten; ein Fehler bei der
Bereitstellung der libModSecurity blockiert jetzt jeden Pull-Request, nicht
nur Common-Pull-Requests.

## Nicht ausgeführte Prüfungen mit Begründung

- Der Workflow lief noch nicht auf GitHub; er läuft an diesem Pull-Request.
- Lokales Sonar ist auf Anweisung des Betreibers ausgesetzt; es gilt
  SonarQube Cloud am Pull-Request.

## Finaler Diff- und Review-Status

Der eingegrenzte Parent-Diff wurde vor dem Commit Datei für Datei geprüft.
Pull-Request-CI, Review und das SonarQube-Cloud-Quality-Gate werden am
Pull-Request abgelesen; dieser Record trifft dazu keine Aussage.
