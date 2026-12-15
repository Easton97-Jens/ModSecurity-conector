# Envoy ext_proc: ausgeführte Tests und Ergebnisse, 15.12.2026

**Sprache:** [English](2026-12-15-envoy-ext-proc-test-results.md) | Deutsch

**Prüfungsbasis:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; gepinntes Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Kandidatenläufe nennen ihre abweichende Framework-Revision ausdrücklich. Das aktive Inventar umfasst 77 Selektoren und 100 Fälle; das Offline-Inventar 1.156 Selektoren und 2.644 expandierte Fälle. Diese Auswahlzahlen gelten repoübergreifend und sind keine je Connector ausgeführten Testzahlen.

**Ausgewählte Route:** `ext_proc`.

**Kernlauf-IDs:** `core-20261215T1053Z-506f8e06` (gepinntes Framework) und `core-20261215T1225Z-506f8e06-f24b1` (Framework-Kandidat). Beide Aggregatläufe endeten mit Exit-Code 2; positive Einzelresultate behalten ihre eigene Geltung.

## Ausgeführte Prüfungen und Ergebnisgrenzen

**Ampel: GELB.** Der einzelne Produkt-Build, native Basisproben und der direkte H1/H2-Protokollnachlauf bestanden. Der ursprüngliche Kandidatenbericht und die CRS-CI-Zelle in Parent-PR #564 bleiben fehlgeschlagen. Der isolierte Produktfix in [PR #573](https://github.com/Easton97-Jens/ModSecurity-conector/pull/573) bestand seinen ausgewählten echten CRS-Hostfall auf dem exakten Fix-Commit.

| Ausgeführte Prüfung | Ergebnis | Geltung |
| --- | --- | --- |
| Erster kanonischer Versuch | 66 Katalogzeilen PASS, 1 FAIL | BUFFERED-Validator verlangte mehrere Body-Callbacks trotz korrektem vollständigem Callback |
| Reparierte modusspezifische Lifecycle-Prüfung | 12/12 Tests PASS | Framework-Kandidat `24b1af6e` |
| Nativer Hostteil im zweiten Kandidatenversuch | 16/16 Quellfälle PASS | Die zusätzlichen Protokollfälle scheiterten zunächst vor Hoststart am lokalen Testkontext |
| Direkte Protokollnachläufe | Erst 11 PASS/18 FAIL; dann 29/29 Ergebniszeilen PASS | Korrigierte Speicherwurzel und exakte Revisionsvariablen; mehrere Zeilen stammen aus gemeinsamen Szenarien |
| Korrigierter H1-Basis-Hostnachlauf auf gepinntem Framework | 2/2 echte Hostfälle PASS; Finalizer PASS, Exit 0 | Parent `506f8e06`, gepinntes Framework `0bf377f8`; Lauf `envoy-basic-short-20261215T1700Z` |
| Getrennter HTTP/2-Safe-Hostlauf | 7/7 Fälle PASS | Manifest nennt Parent `d3297c2ebd282de189b5aba68e8c2627f3089b95`, gepinntes Framework `0bf377f8` und einen als geändert markierten Parent-Quellbaum; echte H2-Verhandlung und ausgewählte Phasenproben |
| Getrennte Parent-CRS-CI-Zelle | Ausgewählter Fall ohne funktionales PASS fehlgeschlagen | Envoy-Runtime-Orchestrierung mit Exit 2; Parent-PR #564 behält Produktrevision `506f8e06` |
| Isolierter Produktfix, echter CRS/no-MRTS-Hostlauf | **1 ausgewählter Fall PASS**, Runtime PASS, Exit 0 | `envoy-crs-buffered-88fa917-r5`; exaktes Produkt `88fa917a24c4a27bdb930a91575586174e68a4f3`, gepinntes Framework `0bf377f8`; HTTP 403, Regel 942270; Validator `CONTRACT_VALIDATED`, 0 Fehler/Abweichungen |

Die 29 positiven Nachlaufzeilen finalisieren den zuvor fehlgeschlagenen Kernbericht nicht rückwirkend. Die Envoy-Zelle des Parent-CRS-Workflows scheiterte außerdem mit Exit 2. Eine direkte Reproduktion auf dem Pin zeigte, dass die native Bridge den konfigurierten Request-Modus `BUFFERED` vor Hostanfragen abwies. Der isolierte Produktfix lässt Requests mit `STREAMING` oder `BUFFERED` zu und verlangt weiterhin `STREAMING` für Responses. Sein echter CRS-Nachlauf auf dem exakten Commit bestand; Parent-PR #564 enthält diesen Fix jedoch noch nicht, und sein dokumentierter CI-Fehler bleibt fehlgeschlagen. Phase 2 verwendete zwei Wire-Teile mit `Content-Length`, keinen nachgewiesenen `Transfer-Encoding: chunked` mit versiegeltem Backend-Null-Empfang im Hold-Modus. Eine Dekompression komprimierter Antworten ist nicht belegt.

## Fallabdeckung und gespeicherte Belege

Die sieben nativen HTTP/2-Safe-Proben heißen `wire-allow`, `phase1`, `phase2`, `phase3`, `phase4_safe`, `client_cancel` und `upstream_reset`; lokale Artefakte liegen unter `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/h2/envoy-safe/`. Sie decken echte H2-Verhandlung, ausgewählte Phasen, Clientabbruch und Upstream-Reset ab. Der zweite Kernversuch lieferte 16/16 native Quellfälle auf Parent `506f8e06` und Framework `24b1af6e`; der korrigierte direkte Protokollnachlauf lieferte 29/29 bestandene Ergebniszeilen. Die 11 PASS- und 18 FAIL-Zeilen des ersten direkten Nachlaufs bleiben gespeichert. Zwölf BUFFERED-Lifecycle-Tests prüfen, dass ein vollständiger Request-Body in einem Callback eintreffen darf. Die 66 PASS-Zeilen des ersten Kerns, 16 Quellfälle, 29 Protokollzeilen und sieben H2-Proben haben unterschiedliche und möglicherweise überlappende Nenner.

Die korrigierte aktive Auswahl scheiterte zunächst vor Hoststart, weil der private Unix-Socket-Pfad die Betriebssystemgrenze überschritt; keiner ihrer zwei Basisfälle wurde ausgeführt. Der getrennte Nachlauf `envoy-basic-short-20261215T1700Z` nutzte ein kurzes eigentümerprivates Socket-Elternverzeichnis und behielt die Schutzprüfungen bei. Er finalisierte `allow_without_marker` und `deny_header_marker_403` mit 2/2 PASS, null fehlgeschlagenen, blockierten oder unausgeführten Fällen, `source_statuses=["PASS"]` und Exit 0. Sein Ergebnis liegt unter `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/evidence/no-crs-evidence/envoy/envoy-basic-short-20261215T1700Z/result.json`. Diese zwei H1-Basisfälle auf dem gepinnten Framework haben eine eigene Geltung und können sich mit den nativen Kandidaten- und Protokollzeilen überschneiden; das Ergebnis trägt weiterhin `full_matrix_ready=false`. Es finalisiert weder den Sechs-Routen-Kern noch klärt es den getrennten Envoy-CRS-CI-Fehler.

Der getrennte Lauf `envoy-crs-buffered-88fa917-r5` auf dem exakten Produktcommit verwendete CRS v4.30.0/no-MRTS und wählte `crs_sqli_anomaly_block`. Er lieferte HTTP 403 für Regel 942270; die Runtime-Normalisierung meldete PASS, der Kompatibilitätsvalidator `CONTRACT_VALIDATED` ohne Fehler oder Abweichungen, und Cleanup-/no-MRTS-Prüfungen bestanden. Das Manifest bindet Produkt `88fa917a24c4a27bdb930a91575586174e68a4f3` und Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Dies ist ein ausgewählter Fall mit Fixed-Length-Body auf [Produkt-PR #573](https://github.com/Easton97-Jens/ModSecurity-conector/pull/573); die Runtime-Artefakte liegen unter `/var/tmp/codex/ModSecurity-conector/r/crs/evidence/runtime/envoy/envoy-crs-buffered-88fa917-r5/`. Er beweist weder einen Chunked-Wire-Hold mit null Backendempfang noch Kompressionsinspektion und ändert die Ergebnisse auf dem früheren Produktstand nicht.

**Offene Abnahme:** ein neuer finalisierter Kern, die Integration des isolierten Fixes mit bestandener Parent-CRS-Envoy-CI-Zelle, ein echter Chunked-Hold-Test mit versiegeltem Null-Backendbeleg und ein Nachweis zur Inspektion komprimierter Antworten.
