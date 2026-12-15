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
| Korrigierter H1-Basis-Hostnachlauf auf gepinntem Framework | 2/2 echte Hostfälle PASS; Finalizer PASS, Exit 0 | Parent `506f8e06`, gepinntes Framework `0bf377f8`; Lauf `envoy-basic-short-20261215T1700Z` |
| Getrennter HTTP/2-Safe-Hostlauf | 7/7 Fälle PASS | Tatsächliche H2-Verhandlung und ausgewählte Phasenproben |
| Getrennte CRS-CI-Zelle | Ausgewählter Fall ohne funktionales PASS fehlgeschlagen | Envoy-Runtime-Orchestrierung mit Exit 2 auf Parent-PR-Head `ec7d5722` |

Die 29 positiven Nachlaufzeilen finalisieren den zuvor fehlgeschlagenen Kernbericht nicht rückwirkend. Auf dem Parent-PR-Head `ec7d5722` scheiterte außerdem die Envoy-Zelle des CRS-Workflows mit Exit 2; das Failure-Receipt nennt keine konkrete Ursache. Die erfolgreiche No-CRS-Nachprüfung klärt diesen CRS-Fehler nicht. Phase 2 verwendete zwei Wire-Teile mit `Content-Length`, keinen nachgewiesenen `Transfer-Encoding: chunked` mit versiegeltem Backend-Null-Empfang im Hold-Modus. Eine Dekompression komprimierter Antworten ist nicht belegt.

## Fallabdeckung und gespeicherte Belege

Die sieben nativen HTTP/2-Safe-Proben heißen `wire-allow`, `phase1`, `phase2`, `phase3`, `phase4_safe`, `client_cancel` und `upstream_reset`; lokale Artefakte liegen unter `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/h2/envoy-safe/`. Sie decken echte H2-Verhandlung, ausgewählte Phasen, Clientabbruch und Upstream-Reset ab. Der zweite Kernversuch lieferte 16/16 native Quellfälle auf Parent `506f8e06` und Framework `24b1af6e`; der korrigierte direkte Protokollnachlauf lieferte 29/29 bestandene Ergebniszeilen. Die 11 PASS- und 18 FAIL-Zeilen des ersten direkten Nachlaufs bleiben gespeichert. Zwölf BUFFERED-Lifecycle-Tests prüfen, dass ein vollständiger Request-Body in einem Callback eintreffen darf. Die 66 PASS-Zeilen des ersten Kerns, 16 Quellfälle, 29 Protokollzeilen und sieben H2-Proben haben unterschiedliche und möglicherweise überlappende Nenner.

Die korrigierte aktive Auswahl scheiterte zunächst vor Hoststart, weil der private Unix-Socket-Pfad die Betriebssystemgrenze überschritt; keiner ihrer zwei Basisfälle wurde ausgeführt. Der getrennte Nachlauf `envoy-basic-short-20261215T1700Z` nutzte ein kurzes eigentümerprivates Socket-Elternverzeichnis und behielt die Schutzprüfungen bei. Er finalisierte `allow_without_marker` und `deny_header_marker_403` mit 2/2 PASS, null fehlgeschlagenen, blockierten oder unausgeführten Fällen, `source_statuses=["PASS"]` und Exit 0. Sein Ergebnis liegt unter `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/evidence/no-crs-evidence/envoy/envoy-basic-short-20261215T1700Z/result.json`. Diese zwei H1-Basisfälle auf dem gepinnten Framework haben eine eigene Geltung und können sich mit den nativen Kandidaten- und Protokollzeilen überschneiden; das Ergebnis trägt weiterhin `full_matrix_ready=false`. Es finalisiert weder den Sechs-Routen-Kern noch klärt es den getrennten Envoy-CRS-CI-Fehler.

**Offene Abnahme:** ein neuer finalisierter Kern, eine geklärte und bestandene CRS-Envoy-Zelle, ein echter Chunked-Hold-Test mit versiegeltem Null-Backendbeleg und ein Nachweis zur Inspektion komprimierter Antworten.
