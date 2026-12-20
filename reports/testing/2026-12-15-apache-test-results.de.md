# Apache: ausgeführte Tests und Ergebnisse, 15.12.2026

**Sprache:** [English](2026-12-15-apache-test-results.md) | Deutsch

**Prüfungsbasis:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; gepinntes Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Kandidatenläufe nennen ihre abweichende Framework-Revision ausdrücklich. Das aktive Inventar umfasst 77 Selektoren und 100 Fälle; das Offline-Inventar 1.156 Selektoren und 2.644 expandierte Fälle. Diese Auswahlzahlen gelten repoübergreifend und sind keine je Connector ausgeführten Testzahlen.

**Ausgewählte Route:** `native-httpd-module`.

**Kernlauf-IDs:** `core-20261215T1053Z-506f8e06` (gepinntes Framework) und `core-20261215T1225Z-506f8e06-f24b1` (Framework-Kandidat). Beide Aggregatläufe endeten mit Exit-Code 2; positive Einzelresultate behalten ihre eigene Geltung.

## Ausgeführte Prüfungen und Ergebnisgrenzen

**Ampel: GELB.** Der einzelne Produkt-Build und der für HTTP/2 erforderliche Komponentenbau bestanden. Der ausgewählte HTTP/1-Kern ist auf dem reparierten Framework-Kandidaten nachgewiesen; der aktuelle Parent-Pin und das Sechs-Routen-Aggregat sind dadurch nicht freigegeben.

| Ausgeführte Prüfung | Ergebnis | Geltung |
| --- | --- | --- |
| Erster Kernversuch `core-20261215T1053Z-506f8e06` | 3 Katalogfälle PASS, danach Hoststart fehlgeschlagen | Supervisor-PID fehlte innerhalb der festen 1 s |
| Reparatur des Supervisor-Starts | 2/2 Verhaltenstests PASS | Framework-PR #305, begrenzte monotone Wartefrist |
| Zweiter ausgewählter Kern `core-20261215T1225Z-506f8e06-f24b1` | 21/21 ausgewählte Fälle PASS, 0 FAIL, 0 BLOCKED | Parent `506f8e06`, Framework `24b1af6e`; Aggregat selbst Exit 2 |
| Korrigierte aktive Basisauswahl `2026-12-15T15-59-56Z-506f8e06` | 2/2 echte Hostfälle PASS; finale Evidence-Prüfung PASS | Parent `506f8e06`, gepinntes Framework `0bf377f8`; Basisauswahl, keine vollständige Kernabnahme |
| Getrennter nativer HTTP/2-Hostlauf | 9/9 TLS-Wire-Fälle PASS, `tls_alpn=h2` | Framework-Snapshot `0c863037`; Phasen-, Stream-, Reset- und Limitproben |
| Getrennte HTTP/2-POST-Hostläufe mit quellgebautem libcurl | Dieselben 2/2 Fälle PASS auf zwei sauberen Framework-Revisionen: Phase-2-Deny 403/Regel `1199202`; Allow 200 mit genau einem vollständigen 16-Byte-POST am Backend | Parent `506f8e06`; Framework-Snapshot `0c863037` und PR-#305-Commit `4177c1db`; Run-IDs `apache-p2-{deny,allow}-{0c863,4177}`; je drei native Transaktions-Cleanups |
| Getrennte CRS-CI-Zelle | 1/1 ausgewählter Fall `crs_sqli_anomaly_block` PASS | Parent-PR-Head `25f1d992`; getrennt vom No-CRS-Kern |

Die 21 ausgewählten Kernfallprüfungen und elf unterschiedlichen H2-Fall-IDs stammen aus getrennten Läufen; ihre Summierung wäre keine Zahl eindeutiger Produktverhalten. Der libcurl-POST-Deny lieferte HTTP 403, eine native Phase-2-Intervention und keine Zielzustellung am Backend; der Allow lieferte HTTP 200 und genau einen vollständigen Backend-POST mit passendem Body-Digest. Beide Läufe bestanden die Prüfung auf gemeinsame Verbindung und Cleanup. Für Phase-2-Deny mit echtem HTTP/1.1-Chunked-Transfer und backendseitig null Empfang existiert bislang nur eine Mock-Socket-Append-Barriere; das Pre-Forward-Gate ist entworfen, aber nicht auf einem echten Host belegt. Eine Dekompression mit Inspektion komprimierter Response-Bodies ist ebenfalls nicht nachgewiesen. Die begrenzte Sicherheitsprüfung ergab keinen neuen bestätigten Exploitbefund.

## Fallabdeckung und gespeicherte Belege

Die neun HTTP/2-Wire-Fälle heißen `phase1`, `phase4_off`, `phase4_safe`, `phase4_strict`, `upstream_reset`, `limit_reject`, `limit_partial`, `limit_at` und `limit_under`. Ihre lokalen Artefakte liegen unter `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/h2/apache-candidate/`. Alle neun nutzten echte TLS-Verhandlung mit `tls_alpn=h2` auf Framework-Snapshot `0c863037`. Die zwei zusätzlichen, nicht überlappenden H2-IDs sind `apache_h2_phase2` und `apache_h2_phase2_allow`. Ihre ersten Receipts, Client-Events, Backend-Beobachtungen und Cleanup-Belege liegen unter `h2/apache-p2-snapshot/{deny,allow}/`; der Nachlauf auf dem exakten Framework-PR-#305-Quellcommit liegt unter `h2/apache-p2-4177/{deny,allow}/` derselben externen Aufgabenwurzel. Alle vier Receipts nennen saubere Parent-`506f8e06`- und jeweilige Framework-Checkouts (`0c863037` oder `4177c1db`) mit `client_probe=libcurl`. Der 2/2-Nachlauf ergänzt zwei Ausführungen, keine neuen Fall-IDs. Die 21/21 ausgewählten Kernfälle gehören zum Lauf `core-20261215T1225Z-506f8e06-f24b1`; die ersten drei bestandenen Fälle können sich mit diesen 21 überschneiden. Build, zwei Supervisor-Tests, 21 Kernfälle, elf unterschiedliche H2-IDs und ein CRS-Fall bleiben getrennte Zahlen.

Die 21 ausgewählten Kandidaten-Kernfälle (jeweils PASS) sind: `apache_phase4_off_sentinel`, `apache_phase4_off_deny`, `allow_without_marker`, `deny_header_marker_403`, `deny_with_alternative_status`, `transaction_id_present`, `transaction_id_generated_or_fallback`, `deny_request_body_marker_403`, `deny_response_header_marker_403`, `multiple_headers`, `duplicate_header_names`, `empty_header_value`, `case_insensitive_header_name`, `log_only`, `redirect_if_supported`, `phase3_deny_before_commit`, `phase3_redirect_before_commit`, `phase4_deny_after_commit_log_only_safe`, `phase4_deny_after_commit_abort_strict`, `phase4_no_full_response_buffering`, `phase4_first_byte_before_response_end`.

Die später auf dem gepinnten Framework finalisierte aktive Basisauswahl führte `allow_without_marker` und `deny_header_marker_403` aus (2/2 PASS). Ihr Ergebnis liegt unter `evidence/no-crs-evidence/apache/2026-12-15T15-59-56Z-506f8e06/result.json` derselben externen Aufgabenwurzel. Beide Fälle sind bereits unter den 21 Kandidatenfällen enthalten; die zwei Läufe ergeben keine 23 eindeutigen Fälle.

**Offene Abnahme:** ein finalisierter Sechs-Routen-Kern auf der vorgesehenen Framework-Revision, ein echter HTTP/1.1-Chunked-Phase-2-Deny mit null Backendzustellung und die Inspektion komprimierter Antworten. Die zwei libcurl-H2-POST-Belege bestanden auch auf dem sauberen Framework-PR-#305-Commit `4177c1db`; keiner der Belege nutzt den Parent-Pin `0bf377f8`.
