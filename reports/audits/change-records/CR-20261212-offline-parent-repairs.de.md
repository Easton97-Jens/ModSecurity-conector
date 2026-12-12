# Parent-Offline-Review und Publisher-Abdeckung wiederherstellen

**Sprache:** Deutsch | [English](CR-20261212-offline-parent-repairs.md)

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261212-offline-parent-repairs |
| Datum (UTC) | 2026-12-12 |
| Basisrevision | `ef831c055074de9d2806ad9cafc8eeecd1b54777` |

## Motivation und Problemstellung

Acht registrierte Apache-I12-Offline-Selektoren scheiterten schon beim Import:
Das erhaltene Final-Review-Verfahren fror sieben Quellen an früheren
Parent-Pfaden ein und lud sie dort. Die aktuelle Quellmap ordnet diese
Validatoren dem Framework zu. Ein weiterer Publisher-Selektor fand zwei
vorhandene Workflows weder in der expliziten Zulassung noch im passenden
Staging-Befehl.

## Implementierungsentscheidung und Begründung

Dieselben sieben logischen Apache-Quell-IDs für Hash-Freeze und Batch-Import
über die geprüfte `source_path(..., root=ROOT)`-Map auflösen. Bytecode-Sperre,
physische Quellhashes und Vergleich geladener gegen eingefrorene Validatoren
bleiben. Nur `common-runtime-concurrency.yml` und `fuzz-common.yml` zur
expliziten Publisher-Pfadzulassung und Stagingliste hinzufügen.

## Akzeptanzkriterien

- Die acht Apache-Offline-Selektoren importieren und behalten Quell-/Hash-
  Prüfung und bisherige Entscheidungen bei.
- Der Publisher erfasst alle aktuellen Workflows und staged genau seine
  zugelassenen Dateien ohne Verzeichnisfreigabe.
- Die neun registrierten Selektoren haben terminale PASS-Belege aus dem
  offiziellen Dispatcher auf einem quellgebundenen Kandidaten.

## Geänderte Dateien

Das erhaltene Apache-Final-Review-Verfahren, der Workflow-Updater und dessen
Stagingliste ändern sich. Der Framework-Gitlink bleibt unverändert.

## Ausgeführte Befehle

Beide Apache-Review-Testmodule bestanden: 47/47. Die Publisher-Allowlist-
Regression bestand. Der offizielle Dispatcher beendete neun/neun Selektoren
und neun/neun Fälle ohne unerfasste ID. Das sind diagnostische Ergebnisse auf
einem geänderten Parent-Arbeitsbaum, keine Prüfung der sauberen PR-Revision.

## Sicherheitsauswirkung

Apache-Review hasht weiterhin jeden Validator vor dem Import und prüft die
tatsächlich geladenen Pfade. Der Publisher-Schreibbereich bleibt
dateispezifisch; die zwei ergänzten Pfade gehören zu vorhandenen gepinnten
Workflows. Prozess-Guard, Authentisierung und Host-Belegpflicht bleiben stark.

## Runtime-Evidenz

Laufbezogene Dispatcher- und Unit-Logs bleiben außerhalb von Git. Diese
Prüfungen betreffen Offline-Review und Publisher-Verträge, keine echte Apache-
oder Lighttpd-Hostabnahme.

## Bekannte Einschränkungen

Die gesamte Offline-Partition und H1-/H2-/H3-Hostinventare müssen auf dem
finalen sauberen Parent-/Framework-Paar erneut laufen. Eine getrennte
Framework-Änderung repariert dessen Offline-Revisionscache und Teilfallinventar.

## Verbleibende Risiken

Die Integration muss die getrennte Framework-Quellbindung erhalten und die
CI- und SonarCloud-Gates des aktuellen Heads bestehen. Aus diesen
Offline-Ergebnissen folgt keine unabhängige Host-Attestierung.

## Nicht ausgeführte Prüfungen und Begründung

Die gesamte 987-Selektor-Partition und Hostmatrix brauchen das finale Paar;
während der Diagnose waren Parent- und Framework-Arbeitsbaum geändert.

## Finaler Diff- und Review-Status

Der gezielte Diff bestand die Whitespace-Prüfung. Eine getrennte lesende
Sicherheitsprüfung fand keinen konkreten Fehler. PR- und Clean-Head-Review
bleiben erforderlich.
