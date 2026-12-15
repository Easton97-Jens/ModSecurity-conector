# HAProxy HTX: ausgeführte Tests und Ergebnisse, 15.12.2026

**Sprache:** [English](2026-12-15-haproxy-htx-test-results.md) | Deutsch

**Prüfungsbasis:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; gepinntes Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Kandidatenläufe nennen ihre abweichende Framework-Revision ausdrücklich. Das aktive Inventar umfasst 77 Selektoren und 100 Fälle; das Offline-Inventar 1.156 Selektoren und 2.644 expandierte Fälle. Diese Auswahlzahlen gelten repoübergreifend und sind keine je Connector ausgeführten Testzahlen.

**Ausgewählte Route:** `native-htx-filter`.

**Kernlauf-IDs:** `core-20261215T1053Z-506f8e06` (gepinntes Framework) und `core-20261215T1225Z-506f8e06-f24b1` (Framework-Kandidat). Beide Aggregatläufe endeten mit Exit-Code 2; positive Einzelresultate behalten ihre eigene Geltung.

## Ausgeführte Prüfungen und Ergebnisgrenzen

**Ampel: GELB.** Der einzelne Produkt-Build einschließlich HTX-Overlay bestand. Der native Hostlauf ist positiv; der als `full_catalog` ausgewählte Gesamtkatalog ist nicht vollständig ausgeführt.

| Ausgeführte Prüfung | Ergebnis | Geltung |
| --- | --- | --- |
| Erster Kernversuch | Fehlgeschlagen vor Kernabschluss | First-Byte-Fenster begann vor dem Daemonstart |
| Sicherheits- und Timinggrenze des synchronisierten Upstreams | 11/11 Verhaltenstests PASS | Framework-Reparatur in PR #305 |
| Nativer Kandidaten-Hostlauf | 12/12 Quellfälle PASS, Hostskript Exit 0 | Parent `506f8e06`, Framework `24b1af6e` |
| Normalisierter Gesamtkatalog | 34 PASS-Zeilen, 132 Fälle ohne Ausführung, 4 nicht anwendbar | 34 Zeilen enthalten Aliase/Ableitungen, keine 34 eindeutigen Hostanfragen |
| Getrennte CRS-CI-Zelle, SPOE-Kompatibilitätsroute | 1/1 ausgewählter Fall `crs_sqli_anomaly_block` PASS | Parent-PR-Head `ec7d5722`; keine HTX-Abnahme |

Die gespeicherte Evidence enthält acht ausgewählte Kernfälle mit PASS, gebundenen Regel-/Transaktionsereignissen, alternativem Status 429, Phase-4-Safe-/EOS- und echter First-Byte-Beobachtung. Drei Transaktionen wurden gestartet, beendet und zerstört; unerwartete Enginefehler waren null. Das ist eine manuelle Prüfung der Artefakte und noch kein bestandener vollständiger Aggregat- oder Kernprüferlauf. Die Phase-2-Hostprobe verwendet einen Body mit fester Länge; ihr bestehender Vertrag erlaubt null oder eine Upstream-Anfrage. Ein echter Chunked-Deny mit garantiert null Backendkontakt und die Inspektion dekomprimierter Antworten bleiben offen. Die getrennte CRS-CI-Zelle bestand einen Fall auf der SPOE-Kompatibilitätsroute; sie belegt keine HTX-Laufzeitabnahme.

## Fallabdeckung und gespeicherte Belege

Die native Teilmenge gehört zu `core-20261215T1225Z-506f8e06-f24b1` auf Parent `506f8e06` und Framework `24b1af6e`; lokale Artefakte liegen unter `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/`. Zwölf Quellfälle bestanden auf dem Host. Acht ausgewählte Kernfälle wurden anhand von Regel- und Transaktionsbelegen zugeordnet. Die 34 normalisierten PASS-Zeilen enthalten Aliase und Ableitungen; die Zahlen zwölf, acht und 34 überlappen und bedeuten nicht 54 verschiedene Anfragen. Vier Katalogzeilen waren nicht anwendbar; 132 ausgewählte erweiterte Fälle blieben ohne Ausführung. Die elf Verhaltenstests des synchronisierten Upstreams sichern das First-Byte-Beobachtungsfenster durch Warten auf die Daemonbereitschaft.

**Offene Abnahme:** alle anwendbaren HTX-Katalogfälle mit finaler Validierung, ein echter Chunked-Phase-2-Deny mit null Backendkontakt und ein Vertrag zur Inspektion komprimierter Antworten.
