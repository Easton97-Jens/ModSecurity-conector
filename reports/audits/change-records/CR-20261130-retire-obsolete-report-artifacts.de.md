# Change Record: CR-20261130-retire-obsolete-report-artifacts

**Sprache:** [English](CR-20261130-retire-obsolete-report-artifacts.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261130-retire-obsolete-report-artifacts |
| Datum (UTC) | 2026-11-30 |
| Basis-Revision | `0c8252d118b40afe680eab7f5cc88913568b8ba7` |

## Motivation und Problemstellung

Das Repository entwickelt sich schneller als die eingecheckten Berichtssnapshots. Der bisherige Generated-Ordner enthielt 111 Dateien aus Juni oder Juli 2026 und drei Capability-Dateien aus November, die auf früheren Quellrevisionen basieren.

## Akzeptanzkriterien

Sieben UTC-Tage datierter Audit-Records im Checkout behalten, frühere Records als Historie verlinken und den gespeicherten Generated-Ordner entfernen. Ursprüngliche Blob-Identitäten und erforderliche Framework-Eingaben erhalten. Die reguläre Checkout-Governance muss das Archiv akzeptieren; Quellvalidierung und strikte Prüfung neuer Laufzeitberichte bleiben aktiv.

## Implementierungsentscheidung und Begründung

Die veröffentlichte Parent-Revision `0c8252d118b40afe680eab7f5cc88913568b8ba7` dient als historisches Archiv. Das Sieben-Tage-Fenster umfasst den 2026-11-24 bis einschließlich 2026-11-30. Erforderliche Audit-Fixtures behalten ihre Pfade und sind als historische Eingaben gekennzeichnet.

Die Nachbesserung integriert Parent-`master` bei `009e06809f0893249f87e8ce818b18d3abd19542` einschließlich Framework `9211c55c1f139e679537ba0dd92aafc1866f900d` aus Framework-PR #213. Der Merge erhält die neueren Dokumentationsentfernungen, Verschiebungen historischer Dokumente und aktuellen Change Records. Archivierte Oktober-Records bleiben in der unveränderlichen Archiv-Revision abrufbar; Links in neu verschobenen historischen Dokumenten zeigen ebenfalls dorthin.

Die CI des aktuellen Commits zeigte anschließend noch einen Orchestrierungsfehler: Die Quick-Check-Action erzeugte vor Lint einen Teilbaum von Matrixberichten. Dadurch endete der Archivmodus und verlangte den fehlenden Capability-Katalog. Framework-[PR #216](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/216) führt deshalb beide bestehenden Matrixziele in einem temporären Connector-Klon der exakten Revision aus und erhält den ursprünglichen Checkout für die Quick-Checks. Diese Parent-Nachbesserung wählt dessen veröffentlichten Commit `e967a2f7723c7fb99d0d35c59f49d23e868dcc7c`, ohne einen Default-Branch zusammenzuführen. Diese Revision fasst außerdem ein wiederholtes Git-Argument zusammen, um den einzelnen SonarQube-Cloud-Hinweis im Framework ohne Verhaltensänderung zu beheben.

## Geänderte Dateien

Der Checkout archiviert 448 Dateien, darunter 310 ältere Change-Record-Dateien, alle 114 generierten Ausgaben und die beiden alten generierten Indizes. Der zweisprachige Wochenindex enthält jetzt alle 15 Change-Record-Paare im Sieben-Tage-Fenster einschließlich beider Records, die der aktuelle `master` ergänzt hat. Das Testbericht-Archiv führt zu den Originalrevisionen. Die automatischen Report-Governance-Trigger entsprechen wieder `master`.

Die abschließende CI-Korrektur aktualisiert mit dem Repository-Synchronisierer den Framework-Gitlink und 61 aktuelle Revisionsverweise im zentralen Lock sowie in 22 Workflow-Dateien. Historische Broker- und Provenienzverweise, fremde Action-Pins, Komponentenversionen, Python-/Go-Versionen und der MRTS-Gitlink bleiben erhalten.

## Ausgeführte Befehle

Der frühere Lauf mit Framework `b8c1f7d68818d6ec539de239950f332688deb9ca` scheiterte an 105 fehlenden registrierten Ausgaben. Mit dem integrierten Framework bestanden folgende gezielte Prüfungen:

- `make check-active-inventory`: 100 aktive Fälle; Konsistenz des Testarchivs bestanden.
- `make report-governance`: alle vier Runtime-Pfadrichtlinienfälle bestanden; archivierte generierte Ausgaben übersprungen.
- `make check-no-crs-doc-consistency`: archivierten Katalog übersprungen; übrige Dokumentprüfungen bestanden.
- `connector_capabilities.py check`: sechs Connector-Manifeste und 60 Capabilities unabhängig von generierten Ausgaben bestanden.
- `make check-bilingual-docs check-doc-links check-variable-documentation` und `ci/tools/new-change-record.py check`: bestanden.
- `check-generated-report-layout.py` ohne `--governance-only`: erwarteter Exit 1 mit `registry output missing`; die strikte Ausgabeprüfung bleibt aktiv.
- `sync-framework-component-versions.py --validate`, `--sync`, `--check` und `--verify-primary`: exakter veröffentlichter Kandidat und feste Parent-Projektionen bestanden; alle Textänderungen außerhalb des Change Records ersetzen ausschließlich die Framework-SHA.
- `verify-framework-candidate-contract.py` vor und nach der Synchronisierung: mit den erhaltenen MRTS- und NGINX-Verträgen bestanden.
- Isolierte Framework-Matrixprüfung gegen Parent `7027395f18c5367b4f30cd37d8525506db9be2c2`: beide unveränderten Make-Ziele bestanden, alle zehn erwarteten Ausgaben blieben unter derselben privaten Lauf-ID bytegleich und beide ursprünglichen Checkouts blieben unverändert. Elf gezielte Framework-Tests und zwei vorhandene Archiv-Integritätskontrollen bestanden.
- SonarQube Cloud auf Parent `fedb0c63c62cca49e332d4044010d76085f62142`: Alle drei C++17/20/23-Projektanalysen bestanden ihre Gates mit null neuen Issues, akzeptierten Issues und Security Hotspots. Die aktualisierte Framework-Auswahl verlangt erneut die Prüfung des aktuellen Commits.

Diese lokalen Prüfungen nutzten das verfügbare Python 3.12.14 über explizites `PYTHON`, `PYTHON_ENV_AUTO=0` und `SECURITY_TOOLS_AUTO=0` sowie externe `RUNNER_TEMP`- und `TMPDIR`-Pfade. Die PR-Workflows behalten den gepinnten Python-3.15.2-Vertrag. Im zentralen Revisions-Lock ändert sich ausschließlich die Framework-SHA; Paket- und Toolchain-Versionen sowie Testauswahl bleiben unverändert.

## Security-Auswirkung

Das veröffentlichte Archiv erhält die dokumentierten Ergebnisse und ihre Herkunft. Der eigenständige Workflow `verified-report-governance` läuft wieder bei Pull Requests, Pushes auf `master` und manuellen Starts. Lint behält die unabhängige Capability-Manifestprüfung vor der archivfähigen Dokumentationsprüfung und ruft weiterhin Report-Governance auf. Die strikte Laufzeitevidenzprüfung bleibt unverändert.

## Runtime-Evidence

Die archivierten Reports dokumentieren ihre historischen Revisionen. Kein neuer lokaler Connector- oder historischer Matrixlauf hat Messungen erzeugt.

## Bekannte Einschränkungen

Die gezielten lokalen Prüfungen ersetzen nicht den vollständigen PR-CI-Lauf mit der gepinnten Toolchain. CI-Ergebnisse des aktuellen Commits gehören zu PR #462. Laut neuestem Nutzerauftrag muss SonarQube Cloud für die aktuelle PR-Revision ein bestandenes Quality Gate sowie null neue Issues, akzeptierte Issues und Security Hotspots zeigen. Der separate Workflow Native target Sonar security bleibt außerhalb der Abschlussbedingung. Alle Sonar-Workflows bleiben konfiguriert.

## Verbleibende Risiken

Neue Laufzeitnachweise benötigen weiterhin erzeugte Berichte und Belege. Die No-CRS-Dokumentationsprüfung ersetzt nicht die unabhängige Capability-Manifestvalidierung; Parent-Lint führt weiterhin beide aus. Historische Berichte belegen keine aktuelle Laufzeitunterstützung.

## Nicht ausgeführte Prüfungen mit Begründung

Für diese Archiv- und Orchestrierungskorrektur gab es keine vollständige lokale Runtime-Evidence-Prüfung und keine historische Runtime-Matrixkampagne. Matrixberichte wurden ausschließlich im temporären Prüfcheckout erzeugt. Der aktuelle SonarQube-Cloud-Nachweis ist erforderlich; nur der separate native Sonar-Workflow bleibt optional. Die obige Negativprüfung fehlender Ausgaben belegt deren Ablehnung, keinen abgeschlossenen Laufzeitlauf.

## Finaler Diff- und Review-Status

Die Nachbesserung löst die Konflikte zwischen PR-Head `4bfe6df3ad8fa8140a1712a978baea53a8fd479f` und Parent-`master` `009e06809f0893249f87e8ce818b18d3abd19542`. Der resultierende Diff erhält die Records vom 24.–30. November und die benötigten historischen Fixtures. GitHub-Prüfungen werden an Parent-PR #462 verfolgt; ein Merge nach `master` gehört nicht zu dieser Änderung.
