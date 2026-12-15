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
| Getrennter nativer HTTP/2-Hostlauf | 9/9 TLS-Wire-Fälle PASS, `tls_alpn=h2` | Framework-Snapshot `0c863037`; Phasen-, Stream-, Reset- und Limitproben |
| Getrennte CRS-CI-Zelle | 1/1 ausgewählter Fall `crs_sqli_anomaly_block` PASS | Parent-PR-Head `ec7d5722`; getrennt vom No-CRS-Kern |

Die 21 ausgewählten Kernfallprüfungen und neun H2-Wire-Fälle sind getrennte Läufe; ihre Summierung wäre keine Zahl eindeutiger Tests. Der H2-Phase-2-Fall mit quellgebautem libcurl wurde nicht absolviert. Für Phase-2-Deny mit echtem HTTP/1.1-Chunked-Transfer und backendseitig null Empfang existiert bislang nur eine Mock-Socket-Append-Barriere; das Pre-Forward-Gate ist entworfen, aber nicht auf einem echten Host belegt. Eine Dekompression mit Inspektion komprimierter Response-Bodies ist ebenfalls nicht nachgewiesen. Die begrenzte Sicherheitsprüfung ergab keinen neuen bestätigten Exploitbefund.
