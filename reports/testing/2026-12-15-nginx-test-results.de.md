# NGINX: ausgeführte Tests und Ergebnisse, 15.12.2026

**Sprache:** [English](2026-12-15-nginx-test-results.md) | Deutsch

**Prüfungsbasis:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; gepinntes Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Kandidatenläufe nennen ihre abweichende Framework-Revision ausdrücklich. Das aktive Inventar umfasst 77 Selektoren und 100 Fälle; das Offline-Inventar 1.156 Selektoren und 2.644 expandierte Fälle. Diese Auswahlzahlen gelten repoübergreifend und sind keine je Connector ausgeführten Testzahlen.

**Ausgewählte Route:** `native-nginx-http-module`.

**Kernlauf-IDs:** `core-20261215T1053Z-506f8e06` (gepinntes Framework) und `core-20261215T1225Z-506f8e06-f24b1` (Framework-Kandidat). Beide Aggregatläufe endeten mit Exit-Code 2; positive Einzelresultate behalten ihre eigene Geltung.

## Ausgeführte Prüfungen und Ergebnisgrenzen

**Ampel: GELB.** Der einzelne Produkt-Build und ein zusätzlicher NGINX-1.31.11-Bau mit `http2_enabled=true` bestanden. Die gemergte CI-Lane verwendet `h1-h2`; die native Kernabnahme bleibt offen.

| Ausgeführte Prüfung | Ergebnis | Geltung |
| --- | --- | --- |
| Getrennter nativer HTTP/2-Hostlauf | 7/7 Fälle PASS | H2-Negotiation, kein HTTP/1-Fallback, Phase 1–3 Deny 403, Phase 4 Safe 200 |
| Headeriterator-Verhalten | 6/6 Methoden mit GCC und dieselben 6/6 mit Clang PASS | Kompilierter produktiver Helfer; sechs eindeutige Szenarien, zwei Compiler |
| Erster und zweiter Kernversuch | 0 native Hostfälle; beide vor Hoststart BLOCKED | Zuerst fehlte `NGINX_PREFIX`, danach fünf Fault-Bibliotheken |
| Fokuslauf auf dem exakten Parent-Framework-Pin | 3/3 native First-Byte-Fälle PASS; kein finalisierter Kernbericht | Vollständiges Profil und private Docroot-Projektion waren gesetzt; Hauptstufe blockierte auf `connector_manifest_missing_for_external_artifacts` |
| Verwalteter gepinnter `full_catalog`-Hostlauf | 44 native Operationsbelege; 43 ohne Treiberfehler, 1 fehlgeschlagen | `phase2_over_limit` wies 17 Bytes bei Limit 16 mit HTTP 403 ab, Engine behielt 16 Bytes, keine Backendzustellung der Zielanfrage; gepinntes Framework erwartete null, finale Sammlung schlug fehl |
| Isolierter Phase-2-Host-Nachlauf mit Kandidaten-Framework | 1/1 echter Hostfall und Rohbeleg-Validierung PASS | Treiber und Validator korrigieren die begrenzte Präfixerwartung; nur Kontrolle erreichte Backend, Cleanup bestätigt |

Die fünf Fault-Fixtures für Input, Begin, Finish, Write und Engine-Budget wurden mit C17 sowie `-Wall -Wextra -Werror` gebaut. Dieser Bau ist kein bestandener Fault-Test. Der gepinnte Lauf enthielt Profil und Projektion; sein synchronisierter First-Byte-Nachweis bestand. Für diese frühere fokussierte NGINX-Hauptstufe fehlte ein vollständiges Komponentenmanifest zum extern gebauten Binary. Der spätere verwaltete gepinnte Gesamtkatalog erreichte 44 native Operationsfälle, aber seine finale Sammlung scheiterte an der Phase-2-Präfixerwartung; die isolierte Kandidatenkorrektur bestand auf echtem Host. Phase-2-Deny hat noch keinen zusammengehörigen Beleg aus echtem Chunked-Framing und backendseitiger Nichtzustellung. Für kodierte Antworten überspringt NGINX den Body vor der Engine; eine Dekompression mit anschließender Inspektion wird nicht behauptet.
