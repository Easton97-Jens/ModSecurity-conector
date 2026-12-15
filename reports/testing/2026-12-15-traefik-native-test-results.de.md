# Traefik native: ausgeführte Tests und Ergebnisse, 15.12.2026

**Sprache:** [English](2026-12-15-traefik-native-test-results.md) | Deutsch

**Prüfungsbasis:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; gepinntes Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Kandidatenläufe nennen ihre abweichende Framework-Revision ausdrücklich. Das aktive Inventar umfasst 77 Selektoren und 100 Fälle; das Offline-Inventar 1.156 Selektoren und 2.644 expandierte Fälle. Diese Auswahlzahlen gelten repoübergreifend und sind keine je Connector ausgeführten Testzahlen.

**Ausgewählte Route:** `native-traefik-middleware`.

**Kernlauf-IDs:** `core-20261215T1053Z-506f8e06` (gepinntes Framework) und `core-20261215T1225Z-506f8e06-f24b1` (Framework-Kandidat). Beide Aggregatläufe endeten mit Exit-Code 2; positive Einzelresultate behalten ihre eigene Geltung.

## Ausgeführte Prüfungen und Ergebnisgrenzen

**Ampel: GELB.** Der einzelne Produkt-Build und die Bereitstellung des Traefik-3.7.22-Runtime-Binary bestanden. Beide Sechs-Routen-Kernversuche erreichten noch keine Traefik-Hostanfrage. Ein späterer fokussierter H1-Lauf auf dem committeten Framework-Kandidaten wurde erfolgreich finalisiert; der Parent pinnt noch das ältere Framework und der Sechs-Routen-Kern bleibt offen.

| Ausgeführte Prüfung | Ergebnis | Geltung |
| --- | --- | --- |
| Erster Kernversuch | 0 Hostfälle, BLOCKED | Run-Verzeichnis Modus 0755 statt 0700 |
| Zweiter Kandidatenversuch | 0 Hostfälle, BLOCKED mit Exit 77 | Explizites privates `TRAEFIK_ENGINE_SOCKET_PARENT` fehlte |
| Fokussierter H1-Lauf auf exaktem Parent-Framework-Pin | 7/7 Host-Probe-Zeilen PASS; kanonischer Finalizer FAIL | Privates Socket-Elternverzeichnis gesetzt; Upstream-Receipt-Schema enthielt Streaming-Rejection-Felder/-Ereignisse, die der gepinnte Validator ablehnte |
| Sauberer H1-Kandidaten-Nachlauf `traefik-native-h1-20261215T1547Z-cfccc7` | Hostproduzent und Quellresultatprüfung PASS; Cleanup-Finalizer FAIL | Framework `cfccc7f5`: eigentümerprivater Socket-Modus `0700` vom exakten `0600`-Validator abgelehnt |
| H1-Nachlauf auf committetem Kandidaten `traefik-native-h1-20261215T1618Z-ca8026` | **11/11 finalisierte Ergebniszeilen PASS**, 0 Fehler, 0 blockiert, Exit 0 | Parent `506f8e06`, Framework `ca8026c6`; echte Quell-, Cleanup- und finale Evidence-Prüfung bestanden; `full_matrix_ready=false` |
| Getrennter H1-Spezialistenlauf auf gepinntem Framework `traefik-specialist-20261215T1725Z` | 4/4 beobachtete Transaktionen mit erwartetem Status; PASS, Exit 0 | Parent `506f8e06`, Framework `0bf377f8`; Prozessstopp, Socket- und Workspace-Cleanup bestätigt; `capability_promotion=not_permitted` |
| H1-Basishostlauf auf gepinntem Framework `traefik-basic-short-r2` | **2/2 Fälle PASS**, 0 Fehler/Blockaden/unausgeführt, Exit 0 | `allow_without_marker` (200) und `deny_header_marker_403` (403); echter Host, Finalizer PASS; `full_matrix_ready=false` |
| Getrennter HTTP/2-Safe-Hostlauf | 8/8 Fälle PASS | Acceptance-Quelle nennt Parent `d3297c2ebd282de189b5aba68e8c2627f3089b95`, gepinntes Framework `0bf377f8` und einen als geändert markierten Parent-Quellbaum; echte HTTP/2-Native-Route im Safe-Modus |
| Getrennte CRS-CI-Zelle | 1/1 ausgewählter Fall `crs_sqli_anomaly_block` PASS | Parent-PR-Head `25f1d992`; andere Evidence-Schicht |

Der fokussierte H1-Lauf verwendete das nötige eigentümerkontrollierte Socket-Elternverzeichnis mit Modus 0700 und lieferte echte Hostergebnisse. Framework `cfccc7f5` reparierte das Streaming-Rejection-Receipt-Schema; sein sauberer Host-Nachlauf bestand diese Stufe und deckte danach die Cleanup-Socketmodus-Abweichung auf. Framework `ca8026c6` akzeptiert ausschließlich die privaten Socket-Modi `0600` oder `0700`: zwei Varianten mit echten Sockets und eine negative Variante mit Fremdzugriff bestanden, das vollständige Closure-Modul bestand 82/82 und die direkte Wiederprüfung des gespeicherten echten Cleanup-Belegs bestand. Der saubere echte Host-Nachlauf auf diesem Commit finalisierte danach 11/11 ausgewählte Ergebniszeilen mit Status PASS und Exit 0. Das qualifiziert die fokussierte Traefik-H1-Kandidatenroute; `full_matrix_ready`, `production_ready` und die Parent-Abnahme aller sechs Routen bleiben falsch. Die bestehenden Backend-Receipt-Proben nutzen Bodies mit fester Länge; im Streaming-Fall kann ein Byte das Backend erreichen. Ein gesonderter Hold-Test mit echtem Chunked-Wire und garantiert null Backendempfang fehlt. HTTP/2-Erfolg beweist keine Dekompression und Inspektion kodierter Antworten.

## Fallabdeckung und gespeicherte Belege

Die acht HTTP/2-Safe-Proben heißen `wire-allow`, `p1`, `p2`, `p3`, `p4_allow`, `p4_safe`, `client_cancel` und `upstream_reset`; lokale Artefakte liegen unter `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/h2/traefik-safe-retry3/`. Der gepinnte H1-Produzentenlauf `traefik-native-h1-20261215T1410Z` hat sieben bestandene Hostproben, während sein Finalizer fehlschlug. Der echte Cleanup-Quellbeleg des sauberen Kandidaten liegt im lokalen Baum `runs/traefik/traefik-native-h1-20261215T1547Z-cfccc7/traefik-source/`. Das akzeptierte fokussierte Kandidatenergebnis liegt unter `evidence/no-crs-evidence/traefik/traefik-native-h1-20261215T1618Z-ca8026/result.json` derselben externen Aufgabenwurzel. Sieben gepinnte Produzentenproben, elf finalisierte Kandidaten-Ergebniszeilen, acht H2-Fälle und ein CRS-Fall sind getrennte, möglicherweise überlappende Zahlen.

Die elf finalisierten H1-Kandidaten-Ergebniszeilen (jeweils PASS) heißen: `allow_without_marker`, `deny_header_marker_403`, `deny_with_alternative_status`, `deny_request_body_marker_403`, `deny_response_header_marker_403`, `phase4_deny_after_commit_log_only_safe`, `traefik_phase4_allow_sentinel`, `phase4_rule_observed`, `phase4_end_of_stream_evaluation`, `phase4_first_byte_before_response_end`, `phase4_no_full_response_buffering`.

Der getrennte informative H1-Spezialistenlauf `traefik-specialist-20261215T1725Z` auf dem gepinnten Framework beobachtete `sec-traefik-native-001-103-deny` (403), `sec-traefik-native-001-control-deny` (403), `sec-traefik-native-001-103-allow` (201) und `sec-traefik-native-001-legitimate-followup` (201); alle vier erfüllten ihren erwarteten Status. Das Resultat meldet PASS und Exit 0 sowie bestätigten Prozessstopp, Socket-Cleanup und Workspace-Cleanup. Die frühere Ausführung dieses Selektors in der Offline-Auswahl blockierte vor Hoststart, weil `TRAEFIK_NATIVE_RUNTIME_ROOT` fehlte. Der korrigierte direkte Lauf setzte eine externe private Runtime-Wurzel und die kanonische `NO_CRS_RUN_ID`; die Prüfgrenzen wurden nicht abgesenkt. Der Beleg liegt unter `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/runs/traefik-specialist-20261215T1725Z/result.json`. Die vier Spezialistenfälle können andere Beobachtungen überlappen und ergeben keine vollständige Kernabnahme; `capability_promotion=not_permitted`.

Der zusätzliche gepinnte H1-Basislauf `traefik-basic-short-r2` benötigte einen kurzen privaten Unix-Socket-Pfad und lief nach Korrektur der Hostberechtigungen vollständig. Der normalisierte Beleg `evidence/no-crs-evidence/traefik/traefik-basic-short-r2/result.json` unter derselben externen Aufgabenwurzel bestätigt 2/2 PASS, `source_statuses=["PASS"]` und Exit 0. Die beiden Fälle überschneiden sich mit dem Kandidaten-H1-Lauf; der gepinnte Basislauf beweist weiterhin keinen Sechs-Routen-Kern oder Hold-Null-Backendbeleg.

**Offene Abnahme:** Integration der Framework-Reparatur in den Parent und ein bestandener Sechs-Routen-Kern, ein echter Chunked-Hold-Test mit null Backendzustellung und Belege zur Inspektion komprimierter Antworten.
