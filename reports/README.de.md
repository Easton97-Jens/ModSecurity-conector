# Berichte

**Sprache:** [English](README.md) | Deutsch

Berichte sind nach ihrer aktuellen Evidence-Rolle organisiert. Sie ersetzen
nicht die lauflokalen Artefakte, aus denen ein Claim validiert wurde.

| Bereich | Kanonische Quelle | Zweck |
| --- | --- | --- |
| Aktuelle Readiness | [current/readiness.de.md](current/readiness.de.md) | Aktueller Status, Grenzen und bewusst nicht erhobene Claims. |
| Architektur- und Evidence-Audit | [audits/architecture-and-evidence.de.md](audits/architecture-and-evidence.de.md) | Konsolidierter Architektur-, Runtime-Root-, Transport- und Evidence-Vertrag. |
| Change Records | [audits/change-records/README.de.md](audits/change-records/README.de.md) | Versionierte, manuell gepflegte Records für nicht triviale Änderungen. |
| Konfigurationsinventar | [connector-configuration-inventory.json](connector-configuration-inventory.json) | Generiertes quellenbasiertes Inventar für Connector-, Common-Runtime- und Engine-Optionen. |
| Historische Testberichte | [testing/ARCHIVE.de.md](testing/ARCHIVE.de.md) | Archivierte Ausgaben mit ihren jeweiligen Quellrevisionen. |

Die bisherigen Dateien unter `testing/generated/` sind als historische Berichte verlinkt. Die Versionen im Archiv dokumentieren ihre jeweiligen Quellrevisionen.

Erzeugte Testmatrix- und Laufzeitberichte werden nicht committet. Das
Repository ändert sich schneller, als ein erzeugter Stand aktuell bleibt. Ein
lokaler Generatorlauf schreibt weiterhin `testing/generated/`,
`testing/test-coverage-overview*.md` und
`testing/runtime-validation-snapshot.json`; `.gitignore` hält diese Ausgaben
aus Commits heraus. Der Framework-Check `check-connector-test-matrix.py`
erzeugt sie in einem privaten Klon und belegt so, dass die Erzeugung weiter
funktioniert.

Konfigurationsinventar und die zugehörigen Beispielreferenzen mit
`make generate-connector-config-reference` neu erzeugen; Source-/
Dokumentationsparität mit `make check-connector-config-reference` prüfen.

## Ein Record pro Pull Request

Ein Pull Request fügt `reports/` höchstens einen Bericht hinzu: seinen Change
Record in `audits/change-records/`, benannt `CR-<JJJJMMTT>-<thema>.md` mit der
deutschen Fassung `.de.md`. Beide Sprachfassungen sind ein Record. Spätere
Commits, Review-Runden und CI- oder SonarQube-Cloud-Ergebnisse desselben Pull
Requests aktualisieren diesen Record. Sie fügen keinen zweiten Record, kein
Audit und keine Evidence-Datei hinzu. Rohlogs und Laufnachweise bleiben in
CI-Artefakten oder im Run-Root; der Record verweist darauf.

## Archivierung nach sieben Tagen

Ein Bericht, dessen letzte Änderung auf `master` länger als sieben Tage
zurückliegt, wird aus dem Baum entfernt. Der
[Change-Record-Index](audits/change-records/README.de.md) nennt die Revision,
die ihn noch enthält. Dateien, die aktive Checks lesen, behalten ihren Pfad:
`current/`, das Konfigurationsinventar, das Architektur- und Evidence-Audit
und die unten genannten historischen Audit-Eingaben.

<a id="historische-i12-nachweise"></a>

## Historische Artefakte

Die historischen Laufartefakte und Berichte sind in ihrer ursprünglichen Git-Revision abrufbar.

- [Apache-I12-Prüfskript](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/apache-i12-20261015/rule-equivalence-probe.py)
- [lighttpd-I12-Snapshots](https://github.com/Easton97-Jens/ModSecurity-conector/tree/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/testing/lighttpd-i12-20261015)
- [Master-Abgleich vom 2026-11-02](https://github.com/Easton97-Jens/ModSecurity-conector/tree/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/master-reconcile-20261102)
- [Sonar-Nachverfolgung vom 2026-10-28](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/sonar-connectors-followup-20261028.json)
- [Sonar-Cloud-Triage vom 2026-10-28](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/sonarqube-cloud-20261028-triage.json)
- [I09-Befehlsnachweise](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/i09-native-route-command-evidence.de.md)
- [Lauf des ausgewählten Kerns vom 2026-07-12, als veraltet entfernt](https://github.com/Easton97-Jens/ModSecurity-conector/blob/483e0813e8d288c899dda3144bb4f335941061bb/reports/current/core-completion.de.md) und der [Readiness-Bericht dieser Revision](https://github.com/Easton97-Jens/ModSecurity-conector/blob/483e0813e8d288c899dda3144bb4f335941061bb/reports/current/readiness.de.md)

Ein Klon mit der Archiv-Revision kann eine Originaldatei mit `git show <revision>:<repository-relative-path>` abrufen.

## Historische Audit-Eingaben

Das Apache-I12-Testfallprotokoll, das Abschlussreview und die Prüfung der Regeläquivalenz sowie die Finding-Intake-Datei dokumentieren historische Fälle. Aktive Framework-Prüfungen lesen diese Dateien am bisherigen Pfad.

## Portable Pfadangaben

Versionierte Berichte hängen nie von der Verzeichnisstruktur einer bestimmten
Workstation ab. Wenn ein aufbewahrter Nachweis einen Runtime-Ort benennen muss,
nutzt er eine der folgenden reinen Anzeigeangaben; Run-ID, Hashes und
repository-relative Artefaktnamen bleiben der Provenance-Vertrag.

| Referenz | Bedeutung |
| --- | --- |
| `<repository-root>` | Der Checkout, der diesen Bericht enthält. |
| `<verified-run-root>` | Konfigurierter Root eines verifizierten Runtime-Laufs; enthält `build/`, Logs und den Komponenten-Cache für diesen Lauf. |
| `BUILD_ROOT:<relative-path>` | Ein Pfad unter der konfigurierten Umgebungsvariablen `BUILD_ROOT`. |
| `<historical-run-root:run-id>` | Aufbewahrter historischer Workspace mit der Kennung `run-id`; kein Pfad, den Leser nachbilden sollen. |
| `<local-state-root>` | Nichtvertraglicher, entwicklerlokaler Zustand, der nur in historischen Evidence-Beschreibungen erhalten bleibt. |
| `<temporary-work-root>` | Wegwerfbarer temporärer Workspace während eines Befehls oder Vergleichs. |
| `<local-home-root>` | Home-Verzeichnis-relativer Ort, dessen konkreter Benutzer- oder Hostpfad absichtlich ausgelassen wird. |
| `<external-source-root>` | Extern bereitgestellter Source-Checkout, nie ein erforderlicher Ort dieses Repositorys. |
