# Sechs Connector: ausgeführte Tests und Ergebnisse, 15.12.2026

**Sprache:** [English](2026-12-15-six-connector-test-results.md) | Deutsch

## Testbestand und Einzelresultate vom 15.12.2026

Bezugsstand: Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`, unveränderter Framework-Pin `0bf377f873acc405d290f980dbb99421777a33d5`, MRTS-Pin `488e75388d917615feecab91650c3278b9c78b1e`. Die getrennten Framework-Reparaturen stehen in [Framework-PR #305](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/305). Selektoren, expandierte Fälle, archivierte Definitionen und tatsächlich ausgeführte Methoden sind verschiedene Zähleinheiten; Wiederholungen erhöhen die Zahl eindeutiger Tests nicht.

| Bestand im Framework-Aufgabenbranch | Selektoren | Fälle/Definitionen | Einordnung |
| --- | ---: | ---: | --- |
| Aktive Connector-Auswahl | 77 | 100 Fälle | 39 Python-, 29 native und 9 Go-Selektoren; korrigierter Gesamtversuch: 66 bestanden, 7 fehlgeschlagen, 4 blockiert; bestandene Selektoren decken 75 ausgewählte Fälle ab |
| Offline-Inventar | 1.156 | 2.644 Fälle | 1.149 Python- und 7 Go-Selektoren; früherer Gesamtversuch abgebrochen |
| Korrigierte explizite Offline-Auswahl | 1.159 | 2.650 Fälle | Alle 2.644 Offline-Fälle plus 6 aktive Fälle; läuft, kein finales Gesamtergebnis |
| Archivierte On-Demand-Definitionen | — | 9.780 Definitionen | 9.318 Python und 462 Go; Verfügbarkeit, keine Ausführung |
| Ausgewählte Archiv-Referenzen | — | 48 | 39 Python und 9 Go |

Sechs einzelne Connector-Produkt-Builds bestanden. Der aggregierte `build-all-connectors`-Versuch wurde abgebrochen und ist kein bestandener Aggregat-Build. Parent-Lint, bilinguale Doku-/Linkprüfung, No-CRS-Dokukonsistenz und Change-Record-Prüfung bestanden auf dem dokumentierten Aufgabenstand. Common-Unit-Tests bestanden 5/5 regulär und 5/5 unter ASan/UBSan, die Vier-Thread-TSan-Prüfung bestand, ebenso 4/4 aktive Protokollfälle, sieben native C-Spezialziele und elf Go-Pakete in vier Modulen. Von 46 On-Demand-Protokollmethoden hatten drei deklarierte Skips wegen fehlendem quellgebautem libcurl.

Der breite Versuch auf dem gepinnten Framework erfasste 477 Python-Module und 6.398 Ergebnisdatensätze: 306 Module und 5.947 Datensätze bestanden, 171 Module hatten fehlende Voraussetzungen, veraltete Fixtures oder weitere Fehler. Import-/Setupfehler sind Ergebnisdatensätze, keine ausgeführten Testmethoden. Der korrigierte aktive Lauf `active-tests-nkqly39s` erfasste alle 77 ausgewählten Ausführungen: 66 bestanden, 7 fehlgeschlagen und 4 blockiert. Die bestandenen Ausführungen decken 75 der 100 ausgewählten Fälle ab; 25 Fälle gehören zu nicht bestandenen Ausführungen und werden nicht als bestanden gezählt. Die Offline-Auswahl läuft weiter. Der vollständige Kandidaten-CI-Sicherheitsvertrag erfasste 354 Tests: 332 bestanden, 5 deklarierte Skips und 17 Workflow-Ladefehler wegen des noch alten unveränderlichen Framework-Aktionspins im Parent.

| Connector | Erster kanonischer Versuch auf Parent-Pin `0bf377f8` | Getrennter Host-Nachweis / Kandidat |
| --- | --- | --- |
| Apache | FAIL nach 3 bestandenen Katalogfällen; Supervisor-PID wurde vor dem festen 1-s-Fenster nicht publiziert | Reparierter Framework-Kandidat `24b1af6e`: Kern 21/21 PASS; H2-Wire 9/9 PASS mit `tls_alpn=h2` auf Snapshot `0c863037` |
| NGINX | BLOCKED vor Host-Start: vorbereiteter Prefix im Aggregat nicht übergeben | H2-Hostlauf 7/7 PASS; fokussierter First-Byte-Lauf auf dem Parent-Pin 3/3 PASS; späterer verwalteter gepinnter Gesamtkatalog mit 44 nativen Operationsbelegen und einem Phase-2-Erwartungsfehler; isolierte Kandidatenreparatur auf echtem Host bestanden |
| HAProxy HTX | FAIL vor Abschluss des Host-Kerns: First-Byte-Fenster startete vor Daemon | Nativer Kandidaten-Hostlauf 12/12 PASS; `full_catalog` mit 132 Fällen ohne Ausführung, daher kein Gesamt-PASS |
| Envoy | FAIL mit 66 PASS, 1 FAIL im Rohkatalog: BUFFERED-Validator verlangte mehrere Callbacks | Nativer Kandidaten-Hostteil 16/16 PASS, zusätzlicher Protokollteil wegen lokalem Setup FAIL; getrennter direkter Nachlauf 29/29 PASS; H2 Safe 7/7 PASS |
| Traefik | BLOCKED vor Hostanfragen: Katalogverzeichnis Modus 0755 statt 0700 | Zweites Aggregat erneut BLOCKED ohne privates Socket-Elternverzeichnis; gepinnter H1-Produzent bestand 7/7 Proben, sein Finalizer scheiterte. Sauberer Framework-Kandidat `ca8026c6` finalisierte später 11/11 H1-Ergebniszeilen PASS, Exit 0; H2-Safe-Hostlauf 8/8 PASS. Der Parent-Pin bleibt älter. |
| lighttpd gepatcht | BLOCKED vor Hostanfragen: geschützter Starter benötigt echte Nicht-Root-UID/GID, Host verweigert `/proc/self/uid_map` | Kandidat ohne freigegebene Build-Variablen vor Hoststart fehlgeschlagen; gezieltes Chunked-/Receipt-Harness bestand 6/6 Prüfungen: zwei erwartete 403-Denys, ein 200-Allow und drei erwartete 501-Ablehnungen nicht unterstützter Modi. Getrennter Stock-Sidecar-Vertragsnachlauf: 39/40 Methoden PASS, eine Methode scheiterte in vier Dienst-UID-Pfad-Unterfällen. |

Erster Kern-Run-ID `core-20261215T1053Z-506f8e06`: Exit 2, daher kein Readiness-PASS. Zweiter Run-ID `core-20261215T1225Z-506f8e06-f24b1`: ebenfalls Exit 2. Apache 21/21 PASS; NGINX vor Hoststart BLOCKED, HAProxy-Gesamtkatalog unvollständig, Envoy-Protokollteil FAIL, Traefik vor Hoststart BLOCKED und lighttpd vor Hoststart fehlgeschlagen. Der zweite Lauf nutzt Parent-Produktstand `506f8e06` mit Framework-Kandidat `24b1af6e`, nicht den Parent-Pin. H2-Proben sind echte Host-Wire-Nachweise, aber kein Ersatz für den kanonischen Kern.

Phase-2-Deny mit echtem HTTP-Chunked-Wire und backendseitig null Empfang ist nur für lighttpd belegt. Seine 6/6 gezielten Harness-Prüfungen umfassen zwei erwartete 403-Denys ohne Backendzustellung, ein 200-Allow mit genau einer Zustellung und drei erwartete 501-Ablehnungen nicht unterstützter Modi. Die 501-Prüfungen belegen keine Unterstützung dieser Modi. Apache besitzt eine Mock-Socket-Chunk-Barriere; NGINX hat keinen attestierten Chunked-/Receipt-Paarbeleg; HAProxy HTX nutzt Fixed-Length-Hostproben und erlaubt im bestehenden Vertrag 0 oder 1 Upstream-Anfragen; Envoy sendet zwei Wire-Teile mit `Content-Length`; Traefik hat Fixed-Length-Receipts und kann im Streaming-Fall ein Backend-Byte sehen. Der Punkt „für jede Route“ bleibt offen. Komprimierte Antworten sind für die gewählten nativen Routen nicht als dekomprimiert und inspiziert belegt; HTTP/2 beweist diese Eigenschaft nicht. Apache H2 Phase 2 mit quellgebautem libcurl ist ebenfalls offen.

Die lokale, nicht versionierte Bestandsauswertung und `.claude`-Checkliste sind für PR-Leser durch diesen Abschnitt vertreten. Nachweislich erledigt und in der lokalen Checkliste abgehakt sind die gemergte NGINX-`h1-h2`-CI-Lane, die aktualisierten Connector-TODOs und sechs EN/DE-Statusseiten mit Ampel. Offen bleiben der erfolgreiche Sechs-Routen-Kern, die volle aktive/Offline-Ausführung, alle Routen umfassende Chunked-Receipts, vollständige H2-/Kompressionsabdeckung sowie der Ersatz aller Quelltext-Mutationstests. Ein tiefer Sicherheitsscan wurde auf Nutzerwunsch beendet; die begrenzte Secrets-, CI-Vertrags- und Verhaltensprüfung bestätigte keinen neuen Exploitbefund.

CI-Readback für Parent-PR-Head `ec7d5722` am 15.12.: 20 Workflows erfolgreich, der Workflow „Connector runtime with CRS and no MRTS“ fehlgeschlagen. Innerhalb der Matrix bestand bei Apache, HAProxy, Traefik und lighttpd jeweils der eine ausgewählte Fall `crs_sqli_anomaly_block`; die Envoy-Zelle endete mit Exit 2 in der gepinnten Runtime-Orchestrierung, und das Fünf-Zellen-Aggregat schlug deshalb fehl. Das hochgeladene Envoy-Failure-Receipt nennt nur „runtime did not complete successfully“; eine konkrete Ursache ist damit noch nicht belegt. Der native Sonar-Workflow lief noch, wobei der Job `lighttpd-stock-sidecar` bereits fehlgeschlagen war. Keiner der Fehler wird als PASS gezählt.

Ein späterer sauberer Traefik-H1-Lauf `traefik-native-h1-20261215T1618Z-ca8026` auf Parent `506f8e06` und Framework `ca8026c6` lieferte 11/11 finalisierte PASS-Zeilen und Exit 0 nach echter Quell-, Prozess-, Dateisystem-Cleanup- und finaler Evidence-Prüfung. Sein Ergebnis trägt `full_matrix_ready=false` und ändert weder die fehlgeschlagenen Sechs-Routen-Aggregate noch den gepinnten Framework-Stand im Parent.

Spätere H1-Basishostläufe auf Parent `506f8e06` und dem gepinnten Framework `0bf377f8` finalisierten jeweils 2/2 PASS mit Exit 0 für Apache (`2026-12-15T15-59-56Z-506f8e06`), HAProxy HTX (`2026-12-15T16-32-51Z-506f8e06`), Envoy (`envoy-basic-short-20261215T1700Z`) und lighttpd (`2026-12-15T17-04-01Z-506f8e06`). Jede Auswahl enthielt `allow_without_marker` und `deny_header_marker_403`; diese IDs überschneiden sich mit anderen Fallmengen und belegen weder vollständige Kataloge noch die geschützte Kernabnahme. Der aktive NGINX-Basisselektor blockierte 0/2 vor Hoststart, weil übernommene externe Artefakte kein passendes Komponentenmanifest hatten; ein frischer provenienzgebundener Nachlauf läuft. Der getrennte Traefik-Informationsantwort-H1-Spezialistenlauf `traefik-specialist-20261215T1725Z` auf dem gepinnten Framework bestand vier beobachtete echte Hosttransaktionen; Prozess-, Socket- und Workspace-Cleanup wurden bestätigt. Seine 4/4 Beobachtungen sind von den 11/11 H1-Kandidaten-Ergebniszeilen getrennt und erlauben keine Capability-Promotion. Ein direkter Nachlauf der aktiven Traefik-Methode für fremde UID/GID bestand 1/1 ohne Skip unter einer durchsuchbaren externen Testwurzel. Die Offline-Auswahl läuft weiter; ihre Größe ist keine ausgeführte PASS-Gesamtzahl.

## Einzelberichte je Connector, 15.12.2026

Die sechs Berichte nennen tatsächliche Ausführungen, Zahlen, Fehler und Geltungsgrenzen. Wiederholte Fälle und abgeleitete Katalogzeilen werden nicht zu einer erfundenen Zahl eindeutiger Tests addiert.

| Connector | Bericht |
| --- | --- |
| Apache | [Apache](2026-12-15-apache-test-results.de.md) |
| NGINX | [NGINX](2026-12-15-nginx-test-results.de.md) |
| HAProxy HTX | [HAProxy HTX](2026-12-15-haproxy-htx-test-results.de.md) |
| Envoy ext_proc | [Envoy ext_proc](2026-12-15-envoy-ext-proc-test-results.de.md) |
| Traefik native | [Traefik native](2026-12-15-traefik-native-test-results.de.md) |
| lighttpd gepatcht | [lighttpd gepatcht](2026-12-15-lighttpd-patched-test-results.de.md) |
