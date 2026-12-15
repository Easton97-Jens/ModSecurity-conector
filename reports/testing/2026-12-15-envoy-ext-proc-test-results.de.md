# Envoy ext_proc: ausgeführte Tests und Ergebnisse, 15.12.2026

**Sprache:** [English](2026-12-15-envoy-ext-proc-test-results.md) | Deutsch

**Prüfungsbasis:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; gepinntes Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Kandidatenläufe nennen ihre abweichende Framework-Revision ausdrücklich. Das aktive Inventar umfasst 77 Selektoren und 100 Fälle; das Offline-Inventar 1.156 Selektoren und 2.644 expandierte Fälle. Diese Auswahlzahlen gelten repoübergreifend und sind keine je Connector ausgeführten Testzahlen.

**Ausgewählte Route:** `ext_proc`.

**Kernlauf-IDs:** `core-20261215T1053Z-506f8e06` (gepinntes Framework) und `core-20261215T1225Z-506f8e06-f24b1` (Framework-Kandidat). Beide Aggregatläufe endeten mit Exit-Code 2; positive Einzelresultate behalten ihre eigene Geltung.

## Ausgeführte Prüfungen und Ergebnisgrenzen

**Ampel: GELB.** Der einzelne Produkt-Build, native Basisproben und der direkte H1/H2-Protokollnachlauf bestanden. Der ursprüngliche Kandidatenbericht und die separate CRS-CI-Zelle bleiben fehlgeschlagen.

| Ausgeführte Prüfung | Ergebnis | Geltung |
| --- | --- | --- |
| Erster kanonischer Versuch | 66 Katalogzeilen PASS, 1 FAIL | BUFFERED-Validator verlangte mehrere Body-Callbacks trotz korrektem vollständigem Callback |
| Reparierte modusspezifische Lifecycle-Prüfung | 12/12 Tests PASS | Framework-Kandidat `24b1af6e` |
| Nativer Hostteil im zweiten Kandidatenversuch | 16/16 Quellfälle PASS | Die zusätzlichen Protokollfälle scheiterten zunächst vor Hoststart am lokalen Testkontext |
| Direkte Protokollnachläufe | Erst 11 PASS/18 FAIL; dann 29/29 Ergebniszeilen PASS | Korrigierte Speicherwurzel und exakte Revisionsvariablen; mehrere Zeilen stammen aus gemeinsamen Szenarien |
| Getrennter HTTP/2-Safe-Hostlauf | 7/7 Fälle PASS | Tatsächliche H2-Verhandlung und ausgewählte Phasenproben |
| Getrennte CRS-CI-Zelle | Ausgewählter Fall ohne funktionales PASS fehlgeschlagen | Envoy-Runtime-Orchestrierung mit Exit 2 auf Parent-PR-Head `ec7d5722` |

Die 29 positiven Nachlaufzeilen finalisieren den zuvor fehlgeschlagenen Kernbericht nicht rückwirkend. Auf dem Parent-PR-Head `ec7d5722` scheiterte außerdem die Envoy-Zelle des CRS-Workflows mit Exit 2; das Failure-Receipt nennt keine konkrete Ursache. Die erfolgreiche No-CRS-Nachprüfung klärt diesen CRS-Fehler nicht. Phase 2 verwendete zwei Wire-Teile mit `Content-Length`, keinen nachgewiesenen `Transfer-Encoding: chunked` mit versiegeltem Backend-Null-Empfang im Hold-Modus. Eine Dekompression komprimierter Antworten ist nicht belegt.
