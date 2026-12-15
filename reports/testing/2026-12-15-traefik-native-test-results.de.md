# Traefik native: ausgeführte Tests und Ergebnisse, 15.12.2026

**Sprache:** [English](2026-12-15-traefik-native-test-results.md) | Deutsch

**Prüfungsbasis:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; gepinntes Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Kandidatenläufe nennen ihre abweichende Framework-Revision ausdrücklich. Das aktive Inventar umfasst 77 Selektoren und 100 Fälle; das Offline-Inventar 1.156 Selektoren und 2.644 expandierte Fälle. Diese Auswahlzahlen gelten repoübergreifend und sind keine je Connector ausgeführten Testzahlen.

**Ausgewählte Route:** `native-traefik-middleware`.

**Kernlauf-IDs:** `core-20261215T1053Z-506f8e06` (gepinntes Framework) und `core-20261215T1225Z-506f8e06-f24b1` (Framework-Kandidat). Beide Aggregatläufe endeten mit Exit-Code 2; positive Einzelresultate behalten ihre eigene Geltung.

## Ausgeführte Prüfungen und Ergebnisgrenzen

**Ampel: GELB.** Der einzelne Produkt-Build und die Bereitstellung des Traefik-3.7.22-Runtime-Binary bestanden. Beide Sechs-Routen-Kernversuche erreichten noch keine Traefik-Hostanfrage. Ein späterer fokussierter H1-Produzent lief mit echten Hostproben, bestand aber die finale Validierung nicht.

| Ausgeführte Prüfung | Ergebnis | Geltung |
| --- | --- | --- |
| Erster Kernversuch | 0 Hostfälle, BLOCKED | Run-Verzeichnis Modus 0755 statt 0700 |
| Zweiter Kandidatenversuch | 0 Hostfälle, BLOCKED mit Exit 77 | Explizites privates `TRAEFIK_ENGINE_SOCKET_PARENT` fehlte |
| Fokussierter H1-Lauf auf exaktem Parent-Framework-Pin | 7/7 Host-Probe-Zeilen PASS; kanonischer Finalizer FAIL | Privates Socket-Elternverzeichnis gesetzt; Upstream-Receipt-Schema enthielt Streaming-Rejection-Felder/-Ereignisse, die der gepinnte Validator ablehnte |
| Getrennter HTTP/2-Safe-Hostlauf | 8/8 Fälle PASS | Echte HTTP/2-Native-Route im gewählten Safe-Modus |
| Getrennte CRS-CI-Zelle | 1/1 ausgewählter Fall `crs_sqli_anomaly_block` PASS | Parent-PR-Head `ec7d5722`; andere Evidence-Schicht |

Der fokussierte H1-Lauf verwendete das nötige eigentümerkontrollierte Socket-Elternverzeichnis mit Modus 0700 und lieferte echte Hostergebnisse. Sein Finalizer lehnte die Streaming-Rejection-Receipt-Form ab; dieser Validatorvertrag muss eng geprüft repariert werden, bevor ein kanonischer Nachweis vorliegt. Die bestehenden Backend-Receipt-Proben nutzen Bodies mit fester Länge, und im Streaming-Fall kann ein Byte das Backend erreichen. Ein gesonderter Hold-Test mit echtem Chunked-Wire und garantiert null Backendempfang fehlt. HTTP/2-Erfolg beweist keine Dekompression und Inspektion kodierter Antworten.
