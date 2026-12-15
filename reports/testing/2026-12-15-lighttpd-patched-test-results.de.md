# lighttpd gepatcht: ausgeführte Tests und Ergebnisse, 15.12.2026

**Sprache:** [English](2026-12-15-lighttpd-patched-test-results.md) | Deutsch

**Prüfungsbasis:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; gepinntes Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Kandidatenläufe nennen ihre abweichende Framework-Revision ausdrücklich. Das aktive Inventar umfasst 77 Selektoren und 100 Fälle; das Offline-Inventar 1.156 Selektoren und 2.644 expandierte Fälle. Diese Auswahlzahlen gelten repoübergreifend und sind keine je Connector ausgeführten Testzahlen.

**Ausgewählte Route:** `patched-native-lighttpd`.

**Kernlauf-IDs:** `core-20261215T1053Z-506f8e06` (gepinntes Framework) und `core-20261215T1225Z-506f8e06-f24b1` (Framework-Kandidat). Beide Aggregatläufe endeten mit Exit-Code 2; positive Einzelresultate behalten ihre eigene Geltung.

## Ausgeführte Prüfungen und Ergebnisgrenzen

**Ampel: GELB.** Der einzelne Bau von gepatchtem Host und Modul und der gezielte Chunked-/Receipt-Test bestanden. Die vollständige geschützte Kernlaufzeit blieb auf diesem Host unerreichbar.

| Ausgeführte Prüfung | Ergebnis | Geltung |
| --- | --- | --- |
| Erster Kernversuch | 0 Hostfälle, BLOCKED | Geschützter Starter verlangt echte Nicht-Root-UID/GID |
| Getrennter Nicht-Root-Versuch | 0 Hostfälle, BLOCKED | Host verweigert `/proc/self/uid_map` mit `Operation not permitted` |
| Zweiter Kandidatenversuch | 0 Hostfälle; kein finalisiertes Resultat | `ALLOW_RUNTIME_DOWNLOADS=1` und `ALLOW_RUNTIME_BUILDS=1` fehlten bei der Provisionierung |
| Echter Phase-2-Chunked-/Backend-Receipt-Lauf | 6/6 Harness-Prüfungen PASS | Zwei erwartete 403-Denys, ein 200-Allow und drei erwartete 501-Ablehnungen nicht unterstützter Modi; Backend-Receipts geprüft |
| Korrigierter gepinnter generischer minimaler Laufzeittest | 2/2 H1-Basishostfälle PASS; finales Ergebnis PASS, Exit 0 | Parent `506f8e06`, Framework `0bf377f8`; Lauf `2026-12-15T17-04-01Z-506f8e06`; `full_matrix_ready=false` |
| Stock-Sidecar-Buildparität | Bytegleiche 331.256-Byte-Binaries aus 67 Quelldateien | Bauschicht, getrennt von gepatchter Hostlaufzeit |
| Stock-Sidecar-Loopback-Vertragsnachlauf | 40 Methoden: 39 PASS, 1 FAIL mit vier fehlgeschlagenen Unterfällen | Strenge Sticky-Pfadeigentumsprüfung unter `/var/tmp/codex` wies die Dienst-UID ab |
| Getrennte CRS-CI-Zelle | 1/1 ausgewählter Fall `crs_sqli_anomaly_block` PASS | Parent-PR-Head `25f1d992`; getrennt vom geschützten No-CRS-Kern |

Die gezielten Deny-/Allow-Fälle belegen die angeforderte Chunked-/Receipt-Eigenschaft für diese Route. Die Zahl 6/6 enthält drei erwartete HTTP-501-Prüfungen für nicht unterstützte Modi; sie belegen keine Unterstützung dieser Modi. Das Harness deckt nicht alle Lifecycle-, Protokoll- oder aktiven Inventarfälle ab. Für den nächsten Kernlauf müssen die erlaubten Build-/Downloadvariablen gesetzt sein und der Host die geschützte Namespace-Vorbereitung erlauben. Die Schutzanforderungen werden nicht abgesenkt. Ein HTTP/2-Beleg für lighttpd oder eine Dekompression komprimierter Antworten wird in dieser Bestandsaufnahme nicht behauptet.

## Fallabdeckung und gespeicherte Belege

Die korrigierte aktive Auswahl finalisierte `allow_without_marker` und `deny_header_marker_403` mit 2/2 PASS und ohne fehlgeschlagene, blockierte oder nicht ausgeführte Fälle in dieser Auswahl mit zwei Fällen. Das Ergebnis liegt unter `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/evidence/no-crs-evidence/lighttpd/2026-12-15T17-04-01Z-506f8e06/result.json`. Dieser generische minimale Laufzeittest verwendet das gepinnte Framework und belegt diese H1-Basishostfälle; der geschützte Namespace-Lauf und der vollständige kanonische Kern bleiben offen (`full_matrix_ready=false`).

Das Harness auf dem gepatchten Host bestand sechs erwartete Prüfungen, gespeichert in `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/chunked/lighttpd-p2-patched/summary.json` (`result=passed`):

| Harness-Bezeichnung | Erwarteter und beobachteter HTTP-Status | Backend-Beobachtung |
| --- | --- | --- |
| `delayed_chunked_phase2_marker` | 403 | Null Verbindungen und null Body-Bytes vor der abschließenden Verarbeitung; null Verbindungen nach Deny |
| `delayed_chunked_phase2_allow` | 200 | Null Verbindungen vor der abschließenden Verarbeitung; genau eine Zustellung mit 32 Body-Bytes nach Allow |
| `immediate_chunked_phase2_marker` | 403 | Keine zusätzliche Backendverbindung |
| `incremental-request-stream` | 501 | Nicht unterstützter Modus abgewiesen; keine zusätzliche Backendverbindung |
| `configured_request_stream` | 501 | Nicht unterstützter Modus abgewiesen; keine zusätzliche Backendverbindung |
| `body_bearing_upgrade_enabled` | 501 | Nicht unterstützter Modus abgewiesen; keine zusätzliche Backendverbindung |

6/6 zählt damit sechs Harness-Prüfungen einschließlich drei Prüfungen der Ablehnung nicht unterstützter Modi. Der Chunked-Deny-/Allow-Nachweis stammt aus den ersten drei Zeilen; HTTP 501 belegt keine Unterstützung des angefragten Modus. Diese Laufzeitprüfungen der gewählten Route sind vom Stock-Sidecar-Vertrag getrennt. Der Bytevergleich der Stock-Binaries folgte einer Korrektur der Link-Reihenfolge des Splitbuilders und beweist nur Buildparität. Der Stock-Sidecar-Nachlauf führte 40 Methoden aus: 39 bestanden; `test_supplied_argv_profiles_start_as_unprivileged_service_uid` scheiterte in allen vier Unterfällen `all`/`off`/`safe`/`strict`. Der Launcher lehnte ein Root-eigenes Kind des Sticky-Verzeichnisses `/var/tmp` für die nicht privilegierte Dienst-UID korrekt ab. Das gespeicherte Log liegt unter `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/logs/lighttpd-stock-sidecar-prefix-rerun.log`. Die vier Unterfälle gehören zu einer fehlgeschlagenen Methode; die Methodenzahl ist 39/40.

**Offene Abnahme:** ein Host mit geschützter Namespace-Vorbereitung, sichere externe Laufzeitpfade im Eigentum der Dienst-UID und ein finalisierter Kern der gewählten Route. Weder Binärvergleich noch Stock-Sidecar-Fehler ersetzen diesen Laufzeitnachweis.
