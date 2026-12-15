# NGINX: ausgeführte Tests und Ergebnisse, 15.12.2026

**Sprache:** [English](2026-12-15-nginx-test-results.md) | Deutsch

**Prüfungsbasis:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; gepinntes Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Kandidatenläufe nennen ihre abweichende Framework-Revision ausdrücklich. Das aktive Inventar umfasst 77 Selektoren und 100 Fälle; das Offline-Inventar 1.156 Selektoren und 2.644 expandierte Fälle. Diese Auswahlzahlen gelten repoübergreifend und sind keine je Connector ausgeführten Testzahlen.

**Ausgewählte Route:** `native-nginx-http-module`.

**Kernlauf-IDs:** `core-20261215T1053Z-506f8e06` (gepinntes Framework) und `core-20261215T1225Z-506f8e06-f24b1` (Framework-Kandidat). Beide Aggregatläufe endeten mit Exit-Code 2; positive Einzelresultate behalten ihre eigene Geltung.

## Ausgeführte Prüfungen und Ergebnisgrenzen

**Ampel: GELB.** Der einzelne Produkt-Build und ein zusätzlicher NGINX-1.31.11-Bau mit `http2_enabled=true` bestanden. Die gemergte CI-Lane verwendet `h1-h2`; die native Kernabnahme bleibt offen.

| Ausgeführte Prüfung | Ergebnis | Geltung |
| --- | --- | --- |
| Generischer H1-Basishostlauf `nginx-basic-fresh-r11` auf dem Pin | **2/2 Fälle PASS**, 0 Fehler/Blockaden/unausgeführt, Exit 0 | Parent `506f8e06`, Framework `0bf377f8`; `allow_without_marker` (200), `deny_header_marker_403` (403); Finalizer PASS, `full_matrix_ready=false` |
| Historischer nativer HTTP/2-Hostlauf | 7/7 Fälle PASS | Receipts binden Parent `d3297c2ebd282de189b5aba68e8c2627f3089b95`, Framework `0bf377f8`; H2-Negotiation, kein HTTP/1-Fallback, Phase 1–3 Deny 403, Phase 4 Safe 200 |
| Sauberer P506-gebundener nativer HTTP/2-Hostnachlauf | **7/7 Fälle PASS**, alle Cleanups bestätigt, Exit 0 | Build-ID `939d9ed4` bindet NGINX-1.31.11-Binärdatei/Modul an Parent `506f8e06`, gepinntes Framework `0bf377f8` und `h1-h2`; alle sieben Receipts stimmen mit den Binär-/Modul-SHA-256-Hashes des Builds überein |
| Headeriterator-Verhalten | 6/6 Methoden mit GCC und dieselben 6/6 mit Clang PASS | Kompilierter produktiver Helfer; sechs eindeutige Szenarien, zwei Compiler |
| Erster und zweiter Kernversuch | 0 native Hostfälle; beide vor Hoststart BLOCKED | Zuerst fehlte `NGINX_PREFIX`, danach fünf Fault-Bibliotheken |
| Fokuslauf auf dem exakten Parent-Framework-Pin | 3/3 native First-Byte-Fälle PASS; kein finalisierter Kernbericht | Vollständiges Profil und private Docroot-Projektion waren gesetzt; Hauptstufe blockierte auf `connector_manifest_missing_for_external_artifacts` |
| Verwalteter gepinnter `full_catalog`-Hostlauf | 44 native Operationsbelege; 43 ohne Treiberfehler, 1 fehlgeschlagen | `phase2_over_limit` wies 17 Bytes bei Limit 16 mit HTTP 403 ab, Engine behielt 16 Bytes, keine Backendzustellung der Zielanfrage; gepinntes Framework erwartete null, finale Sammlung schlug fehl |
| Isolierter Phase-2-Host-Nachlauf mit Kandidaten-Framework | 1/1 echter Hostfall und Rohbeleg-Validierung PASS | Treiber und Validator korrigieren die begrenzte Präfixerwartung; nur Kontrolle erreichte Backend, Cleanup bestätigt |

Die fünf Fault-Fixtures für Input, Begin, Finish, Write und Engine-Budget wurden mit C17 sowie `-Wall -Wextra -Werror` gebaut. Dieser Bau ist kein bestandener Fault-Test. Der gepinnte Lauf enthielt Profil und Projektion; sein synchronisierter First-Byte-Nachweis bestand. Für diese frühere fokussierte NGINX-Hauptstufe fehlte ein vollständiges Komponentenmanifest zum extern gebauten Binary. Der spätere verwaltete gepinnte Gesamtkatalog erreichte 44 native Operationsfälle, aber seine finale Sammlung scheiterte an der Phase-2-Präfixerwartung; die isolierte Kandidatenkorrektur bestand auf echtem Host. Phase-2-Deny hat noch keinen zusammengehörigen Beleg aus echtem Chunked-Framing und backendseitiger Nichtzustellung. Für kodierte Antworten überspringt NGINX den Body vor der Engine; eine Dekompression mit anschließender Inspektion wird nicht behauptet.

## Fallabdeckung und gespeicherte Belege

Der frische NGINX-HTTP/2-Nachlauf mit sauberen Quellen bestand die unten genannten sieben Fall-IDs: tatsächliche curl-HTTP-Version 2 in jedem Fall, erwartete HTTP-200/403-Statuscodes und unabhängig bestätigter Host-Cleanup in jedem Output. Der Komponentenbericht nennt `status=complete`, `provenance_validation=passed`, `runtime_contract_valid=true`, Parent-Common-Commit `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`, `http2_enabled=true`, Profil `h1-h2`, Binär-SHA-256 `c3567b0a85bc3fc1e0e91612479d3c948a5c26ed890c855a4cc494f41b7be493` und Modul-SHA-256 `62f93ddfebf607da58cd092235ca087695b6991af34376a49ad7b8946602de0c`. Jedes Fall-Receipt stimmt mit beiden Hashes und den exakten Parent-, Framework- und MRTS-Pins überein. Der Bericht liegt unter `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/h2/clean506/nginx-provision/build/runtime-component-reports/reports/testing/generated/cache/runtime-component-cache.generated.json`; die Host-Receipts liegen unter `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/h2/clean506/nginx-host/<Fall>/`. Diese Wiederholung ergänzt sieben Ausführungen, keine sieben unterschiedlichen Fall-IDs. Der ältere Lauf auf `d3297c2e` bleibt historisch.

Die sieben H2-Fälle heißen `protocol_h2_negotiated`, `transport_http2_if_supported`, `protocol_h2_no_http1_fallback`, `h2_phase1_deny`, `h2_phase2_deny`, `h2_phase3_deny` und `h2_phase4_safe`; lokale Artefakte liegen unter `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/h2/nginx/<Fall>-host/`. Der produktive Header-Helfer bestand sechs unterschiedliche Szenarien mit GCC und dieselben sechs mit Clang: sechs eindeutige Szenarien und zwölf Compilerausführungen. Der gepinnte verwaltete Lauf `nginx-managed-20261215T1445Z` erzeugte 44 Operationsbelege; 43 ohne Treiberfehler. Der saubere fokussierte Kandidatenlauf `nginx-p2-overlimit-clean-cfccc7` auf Framework `cfccc7f5db3ec6fd9646e27f147b07146f7594fb` bestand den echten Fall und den unabhängigen Rohbeleg-Validator; seine Artefakte liegen im lokalen Baum `runs/nginx/`. Er ersetzt keine Gesamtkatalog-Finalisierung. Sieben H2-Fälle, sechs Headerszenarien, drei First-Byte-Fälle, 44 Operationsbelege und ein Fokusnachlauf sind getrennte, möglicherweise überlappende Mengen.

Der gepinnte generische H1-Basisnachlauf `nginx-basic-fresh-r11` finalisierte beide ausgewählten Fälle als PASS, nachdem der Aufrufer die private NGINX-Docroot-Projektion und den vorhandenen Harness-Modus `NGINX_PHASE4_LOG_SCOPE=location_if_missing` gesetzt hatte. Dieser Modus ergänzt den Event-Sink, wenn die generische Fixture keinen enthält. Sein normalisiertes Ergebnis liegt unter `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/evidence/no-crs-evidence/nginx/nginx-basic-fresh-r11/result.json` und bindet die Parent- und Framework-Pins dieser Auswertung. Die zwei Basisfälle können sich mit früheren Auswahlen überschneiden; sie ergänzen keine HTTP/2-, Kompressions- oder Gesamtkatalogabdeckung.

**Offene Abnahme:** ein vollständig finalisierter nativer Katalog, echter Chunked-Phase-2-Deny mit null Backendempfang, ausgeführte Fault-Fälle und ein definierter Dekompressions-/Inspektionsvertrag.
