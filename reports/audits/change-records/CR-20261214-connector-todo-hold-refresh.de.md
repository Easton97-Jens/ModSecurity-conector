# Change Record: CR-20261214-connector-todo-hold-refresh

**Sprache:** [English](CR-20261214-connector-todo-hold-refresh.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261214-connector-todo-hold-refresh |
| Datum (UTC) | 2026-12-14 |
| Basis-Revision | `5de01ac9` (master nach #559/#562) |

## Motivation und Problemstellung

Die Connector-TODO-Listen beschreiben noch den Stand vor #559: Das Envoy-Template wird als nicht-`BUFFERED`-`STREAMED` beschrieben, die Hold-Modi als Opt-in, und die Request-Body-Hold-Richtlinie wird nicht referenziert. Die Listen sollen den nächsten Runner auf die korrekten offenen Tore zeigen.

## Akzeptanzkriterien

Alle sechs Connector-TODOs (EN/DE) tragen datierte Notizen zur Hold-Richtlinie je Connector: die Blocking-Bundle-Defaults für Envoy, HAProxy HTX und Traefik nativ, den haltenden Zustand und das Backend-Receipt-Tor für NGINX und lighttpd sowie das reine Design des Apache-Gates als verbleibende Connector-Lücke. Checkboxen werden nur für belegte Teilpunkte geändert; gezielte Laufzeitproben werden nicht als vollständiger Kernlauf ausgegeben.

## Implementierungsentscheidung und Begründung

Datierte Annotationen halten die weiterhin offenen Hold-Tore sichtbar. Die ursprüngliche Fassung vom 14.12. hatte noch keinen neuen Host-Lauf. Die getrennte Bestandsaufnahme vom 15.12. liefert gezielte Nachweise, aber keinen erfolgreichen Kernlauf über alle sechs Routen. Die Annotationen nennen die gemergten Quellen (#549/#551/#554/#559, Framework #289/#295), damit der nächste Evidence-Lauf weiß, welcher Mechanismus auszuüben ist.

## Geänderte Dateien

- `connectors/{apache,envoy,haproxy,lighttpd,nginx,traefik}/TODO.md` samt `.de.md`-Gegenstücken
- die sechs Guide-Paare unter `docs/connectors/` sowie zweisprachige Leserdokumente für Tests, Build, Migration, Security und Referenzverträge
- dieses EN/DE-Change-Record-Paar

## Ausgeführte Befehle

- `check-bilingual-docs` (Parent-CI-Kopie): `bilingual docs ok`.
- `check-repository-path-references.py`: `PASS`.
- `check-doc-links.py`: `doc links ok`.
- `ci/tools/new-change-record.py check`: PASS.
- `git diff --check`: sauber.

## Security-Auswirkung

Keine. Nur Dokumentation; es wird kein Code, keine Konfiguration, kein Check und keine Evidence-Datei geändert.

## Runtime-Evidence

Zu den ursprünglichen Annotationen gehörte kein Host-Nachweis. Die getrennte Bestandsaufnahme vom 15.12.2026 ist im folgenden datierten Abschnitt mit Testbestand, Einzelresultaten und Geltungsgrenzen dokumentiert. Die zentrale Readiness wartet weiterhin auf akzeptierte Evidence über alle sechs Routen.

## Testbestand und Einzelresultate vom 15.12.2026

Bezugsstand: Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`, unveränderter Framework-Pin `0bf377f873acc405d290f980dbb99421777a33d5`, MRTS-Pin `488e75388d917615feecab91650c3278b9c78b1e`. Die getrennten Framework-Reparaturen stehen in [Framework-PR #305](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/305). Selektoren, expandierte Fälle, archivierte Definitionen und tatsächlich ausgeführte Methoden sind verschiedene Zähleinheiten; Wiederholungen erhöhen die Zahl eindeutiger Tests nicht.

| Bestand im Framework-Aufgabenbranch | Selektoren | Fälle/Definitionen | Einordnung |
| --- | ---: | ---: | --- |
| Aktive Connector-Auswahl | 77 | 100 Fälle | 39 Python-, 29 native und 9 Go-Selektoren; Gesamtversuch nach Host-Race abgebrochen |
| Offline-Auswahl | 1.156 | 2.644 Fälle | 1.149 Python- und 7 Go-Selektoren; Gesamtversuch abgebrochen |
| Archivierte On-Demand-Definitionen | — | 9.780 Definitionen | 9.318 Python und 462 Go; Verfügbarkeit, keine Ausführung |
| Ausgewählte Archiv-Referenzen | — | 48 | 39 Python und 9 Go |

Sechs einzelne Connector-Produkt-Builds bestanden. Der aggregierte `build-all-connectors`-Versuch wurde abgebrochen und ist kein bestandener Aggregat-Build. Parent-Lint, bilinguale Doku-/Linkprüfung, No-CRS-Dokukonsistenz und Change-Record-Prüfung bestanden auf dem dokumentierten Aufgabenstand. Common-Unit-Tests bestanden 5/5 regulär und 5/5 unter ASan/UBSan, die Vier-Thread-TSan-Prüfung bestand, ebenso 4/4 aktive Protokollfälle, sieben native C-Spezialziele und elf Go-Pakete in vier Modulen. Von 46 On-Demand-Protokollmethoden hatten drei deklarierte Skips wegen fehlendem quellgebautem libcurl.

Der breite Versuch auf dem gepinnten Framework erfasste 477 Python-Module und 6.398 Ergebnisdatensätze: 306 Module und 5.947 Datensätze bestanden, 171 Module hatten fehlende Voraussetzungen, veraltete Fixtures oder weitere Fehler. Import-/Setupfehler sind Ergebnisdatensätze, keine ausgeführten Testmethoden. Die vollständige aktive und Offline-Auswahl ist damit noch nicht bestanden. Der vollständige Kandidaten-CI-Sicherheitsvertrag erfasste 354 Tests: 332 bestanden, 5 deklarierte Skips und 17 Workflow-Ladefehler wegen des noch alten unveränderlichen Framework-Aktionspins im Parent.

| Connector | Erster kanonischer Versuch auf Parent-Pin `0bf377f8` | Getrennter Host-Nachweis / Kandidat |
| --- | --- | --- |
| Apache | FAIL nach 3 bestandenen Katalogfällen; Supervisor-PID wurde vor dem festen 1-s-Fenster nicht publiziert | Reparierter Framework-Kandidat `24b1af6e`: Kern 21/21 PASS; H2-Wire 9/9 PASS mit `tls_alpn=h2` auf Snapshot `0c863037` |
| NGINX | BLOCKED vor Host-Start: vorbereiteter Prefix im Aggregat nicht übergeben | H2-Hostlauf 7/7 PASS; fokussierter First-Byte-Lauf auf dem Parent-Pin 3/3 PASS, Hauptstufe wegen fehlendem Komponentenmanifest blockiert |
| HAProxy HTX | FAIL vor Abschluss des Host-Kerns: First-Byte-Fenster startete vor Daemon | Nativer Kandidaten-Hostlauf 12/12 PASS; `full_catalog` mit 132 Fällen ohne Ausführung, daher kein Gesamt-PASS |
| Envoy | FAIL mit 66 PASS, 1 FAIL im Rohkatalog: BUFFERED-Validator verlangte mehrere Callbacks | Nativer Kandidaten-Hostteil 16/16 PASS, zusätzlicher Protokollteil wegen lokalem Setup FAIL; getrennter direkter Nachlauf 29/29 PASS; H2 Safe 7/7 PASS |
| Traefik | BLOCKED vor Hostanfragen: Katalogverzeichnis Modus 0755 statt 0700 | Kandidat erneut BLOCKED ohne privates Socket-Elternverzeichnis; fokussierter gepinnter H1-Produzent später mit 7/7 Hostproben PASS, finale Quellenprüfung aber fehlgeschlagen; H2-Safe-Hostlauf 8/8 PASS |
| lighttpd gepatcht | BLOCKED vor Hostanfragen: geschützter Starter benötigt echte Nicht-Root-UID/GID, Host verweigert `/proc/self/uid_map` | Kandidat ohne freigegebene Build-Variablen vor Hoststart fehlgeschlagen; gezielter Chunked-/Receipt-Lauf 6/6 PASS |

Erster Kern-Run-ID `core-20261215T1053Z-506f8e06`: Exit 2, daher kein Readiness-PASS. Zweiter Run-ID `core-20261215T1225Z-506f8e06-f24b1`: ebenfalls Exit 2. Apache 21/21 PASS; NGINX vor Hoststart BLOCKED, HAProxy-Gesamtkatalog unvollständig, Envoy-Protokollteil FAIL, Traefik vor Hoststart BLOCKED und lighttpd vor Hoststart fehlgeschlagen. Der zweite Lauf nutzt Parent-Produktstand `506f8e06` mit Framework-Kandidat `24b1af6e`, nicht den Parent-Pin. H2-Proben sind echte Host-Wire-Nachweise, aber kein Ersatz für den kanonischen Kern.

Phase-2-Deny mit echtem HTTP-Chunked-Wire und backendseitig null Empfang ist nur für lighttpd mit sechs gezielten Fällen belegt. Apache besitzt eine Mock-Socket-Chunk-Barriere; NGINX hat keinen attestierten Chunked-/Receipt-Paarbeleg; HAProxy HTX nutzt Fixed-Length-Hostproben und erlaubt im bestehenden Vertrag 0 oder 1 Upstream-Anfragen; Envoy sendet zwei Wire-Teile mit `Content-Length`; Traefik hat Fixed-Length-Receipts und kann im Streaming-Fall ein Backend-Byte sehen. Der Punkt „für jede Route“ bleibt offen. Komprimierte Antworten sind für die gewählten nativen Routen nicht als dekomprimiert und inspiziert belegt; HTTP/2 beweist diese Eigenschaft nicht. Apache H2 Phase 2 mit quellgebautem libcurl ist ebenfalls offen.

Die lokale, nicht versionierte Bestandsauswertung und `.claude`-Checkliste sind für PR-Leser durch diesen Abschnitt vertreten. Nachweislich erledigt und in der lokalen Checkliste abgehakt sind die gemergte NGINX-`h1-h2`-CI-Lane, die aktualisierten Connector-TODOs und sechs EN/DE-Statusseiten mit Ampel. Offen bleiben der erfolgreiche Sechs-Routen-Kern, die volle aktive/Offline-Ausführung, alle Routen umfassende Chunked-Receipts, vollständige H2-/Kompressionsabdeckung sowie der Ersatz aller Quelltext-Mutationstests. Ein tiefer Sicherheitsscan wurde auf Nutzerwunsch beendet; die begrenzte Secrets-, CI-Vertrags- und Verhaltensprüfung bestätigte keinen neuen Exploitbefund.

CI-Readback für Parent-PR-Head `ec7d5722` am 15.12.: 20 Workflows erfolgreich, der Workflow „Connector runtime with CRS and no MRTS“ fehlgeschlagen. Innerhalb der Matrix bestand bei Apache, HAProxy, Traefik und lighttpd jeweils der eine ausgewählte Fall `crs_sqli_anomaly_block`; die Envoy-Zelle endete mit Exit 2 in der gepinnten Runtime-Orchestrierung, und das Fünf-Zellen-Aggregat schlug deshalb fehl. Das hochgeladene Envoy-Failure-Receipt nennt nur „runtime did not complete successfully“; eine konkrete Ursache ist damit noch nicht belegt. Der native Sonar-Workflow lief noch, wobei der Job `lighttpd-stock-sidecar` bereits fehlgeschlagen war. Keiner der Fehler wird als PASS gezählt.

## Ausführliche Einzelberichte je Connector, 15.12.2026

Die Zahlen in den folgenden Abschnitten beziehen sich jeweils auf den genannten Lauf. Wiederholte Fälle werden nicht zu einer erfundenen Gesamtzahl eindeutiger Tests addiert. Ein Produkt-Build ist kein Laufzeittest; Katalogzeilen mit Alias oder abgeleitetem Ergebnis sind keine zusätzlichen Netzwerkabläufe. Alle Kandidaten verwenden Parent-Produktstand `506f8e06`; der Parent pinnt weiter Framework `0bf377f8`.

### Apache

**Ampel: GELB.** Der einzelne Produkt-Build und der für HTTP/2 erforderliche Komponentenbau bestanden. Der ausgewählte HTTP/1-Kern ist auf dem reparierten Framework-Kandidaten nachgewiesen; der aktuelle Parent-Pin und das Sechs-Routen-Aggregat sind dadurch nicht freigegeben.

| Ausgeführte Prüfung | Ergebnis | Geltung |
| --- | --- | --- |
| Erster Kernversuch `core-20261215T1053Z-506f8e06` | 3 Katalogfälle PASS, danach Hoststart fehlgeschlagen | Supervisor-PID fehlte innerhalb der festen 1 s |
| Reparatur des Supervisor-Starts | 2/2 Verhaltenstests PASS | Framework-PR #305, begrenzte monotone Wartefrist |
| Zweiter ausgewählter Kern `core-20261215T1225Z-506f8e06-f24b1` | 21/21 ausgewählte Fälle PASS, 0 FAIL, 0 BLOCKED | Parent `506f8e06`, Framework `24b1af6e`; Aggregat selbst Exit 2 |
| Getrennter nativer HTTP/2-Hostlauf | 9/9 TLS-Wire-Fälle PASS, `tls_alpn=h2` | Framework-Snapshot `0c863037`; Phasen-, Stream-, Reset- und Limitproben |
| Getrennte CRS-CI-Zelle | 1/1 ausgewählter Fall `crs_sqli_anomaly_block` PASS | Parent-PR-Head `ec7d5722`; getrennt vom No-CRS-Kern |

Die 21 ausgewählten Kernfallprüfungen und neun H2-Wire-Fälle sind getrennte Läufe; ihre Summierung wäre keine Zahl eindeutiger Tests. Der H2-Phase-2-Fall mit quellgebautem libcurl wurde nicht absolviert. Für Phase-2-Deny mit echtem HTTP/1.1-Chunked-Transfer und backendseitig null Empfang existiert bislang nur eine Mock-Socket-Append-Barriere; das Pre-Forward-Gate ist entworfen, aber nicht auf einem echten Host belegt. Eine Dekompression mit Inspektion komprimierter Response-Bodies ist ebenfalls nicht nachgewiesen. Die begrenzte Sicherheitsprüfung ergab keinen neuen bestätigten Exploitbefund.

### NGINX

**Ampel: GELB.** Der einzelne Produkt-Build und ein zusätzlicher NGINX-1.31.11-Bau mit `http2_enabled=true` bestanden. Die gemergte CI-Lane verwendet `h1-h2`; die native Kernabnahme bleibt offen.

| Ausgeführte Prüfung | Ergebnis | Geltung |
| --- | --- | --- |
| Getrennter nativer HTTP/2-Hostlauf | 7/7 Fälle PASS | H2-Negotiation, kein HTTP/1-Fallback, Phase 1–3 Deny 403, Phase 4 Safe 200 |
| Headeriterator-Verhalten | 6/6 Methoden mit GCC und dieselben 6/6 mit Clang PASS | Kompilierter produktiver Helfer; sechs eindeutige Szenarien, zwei Compiler |
| Erster und zweiter Kernversuch | 0 native Hostfälle; beide vor Hoststart BLOCKED | Zuerst fehlte `NGINX_PREFIX`, danach fünf Fault-Bibliotheken |
| Fokuslauf auf dem exakten Parent-Framework-Pin | 3/3 native First-Byte-Fälle PASS; kein finalisierter Kernbericht | Vollständiges Profil und private Docroot-Projektion waren gesetzt; Hauptstufe blockierte auf `connector_manifest_missing_for_external_artifacts` |

Die fünf Fault-Fixtures für Input, Begin, Finish, Write und Engine-Budget wurden mit C17 sowie `-Wall -Wextra -Werror` gebaut. Dieser Bau ist kein bestandener Fault-Test. Der gepinnte Lauf enthielt Profil und Projektion; sein synchronisierter First-Byte-Nachweis bestand. Für die NGINX-Hauptstufe fehlt noch ein vollständiges Komponentenmanifest zum extern gebauten Binary. Phase-2-Deny hat noch keinen zusammengehörigen Beleg aus echtem Chunked-Framing und backendseitiger Nichtzustellung. Für kodierte Antworten überspringt NGINX den Body vor der Engine; eine Dekompression mit anschließender Inspektion wird nicht behauptet.

### HAProxy HTX

**Ampel: GELB.** Der einzelne Produkt-Build einschließlich HTX-Overlay bestand. Der native Hostlauf ist positiv; der als `full_catalog` ausgewählte Gesamtkatalog ist nicht vollständig ausgeführt.

| Ausgeführte Prüfung | Ergebnis | Geltung |
| --- | --- | --- |
| Erster Kernversuch | Fehlgeschlagen vor Kernabschluss | First-Byte-Fenster begann vor dem Daemonstart |
| Sicherheits- und Timinggrenze des synchronisierten Upstreams | 11/11 Verhaltenstests PASS | Framework-Reparatur in PR #305 |
| Nativer Kandidaten-Hostlauf | 12/12 Quellfälle PASS, Hostskript Exit 0 | Parent `506f8e06`, Framework `24b1af6e` |
| Normalisierter Gesamtkatalog | 34 PASS-Zeilen, 132 Fälle ohne Ausführung, 4 nicht anwendbar | 34 Zeilen enthalten Aliase/Ableitungen, keine 34 eindeutigen Hostanfragen |
| Getrennte CRS-CI-Zelle | 1/1 ausgewählter Fall `crs_sqli_anomaly_block` PASS | Parent-PR-Head `ec7d5722`; getrennt vom No-CRS-Kern |

Die gespeicherte Evidence enthält acht ausgewählte Kernfälle mit PASS, gebundenen Regel-/Transaktionsereignissen, alternativem Status 429, Phase-4-Safe-/EOS- und echter First-Byte-Beobachtung. Drei Transaktionen wurden gestartet, beendet und zerstört; unerwartete Enginefehler waren null. Das ist eine manuelle Prüfung der Artefakte und noch kein bestandener vollständiger Aggregat- oder Kernprüferlauf. Die Phase-2-Hostprobe verwendet einen Body mit fester Länge; ihr bestehender Vertrag erlaubt null oder eine Upstream-Anfrage. Ein echter Chunked-Deny mit garantiert null Backendkontakt und die Inspektion dekomprimierter Antworten bleiben offen. Die getrennte CRS-CI-Zelle bestand ihren einen ausgewählten Fall auf PR-Head `ec7d5722`.

### Envoy ext_proc

**Ampel: GELB.** Der einzelne Produkt-Build, native Basisproben und der direkte H1/H2-Protokollnachlauf bestanden. Der ursprüngliche Kandidatenbericht und die separate CRS-CI-Zelle bleiben fehlgeschlagen.

| Ausgeführte Prüfung | Ergebnis | Geltung |
| --- | --- | --- |
| Erster kanonischer Versuch | 66 Katalogzeilen PASS, 1 FAIL | BUFFERED-Validator verlangte mehrere Body-Callbacks trotz korrektem vollständigem Callback |
| Reparierte modusspezifische Lifecycle-Prüfung | 12/12 Tests PASS | Framework-Kandidat `24b1af6e` |
| Nativer Hostteil im zweiten Kandidatenversuch | 16/16 Quellfälle PASS | Die zusätzlichen Protokollfälle scheiterten zunächst vor Hoststart am lokalen Testkontext |
| Direkte Protokollnachläufe | Erst 11 PASS/18 FAIL; dann 29/29 Ergebniszeilen PASS | Korrigierte Speicherwurzel und exakte Revisionsvariablen; mehrere Zeilen stammen aus gemeinsamen Szenarien |
| Getrennter HTTP/2-Safe-Hostlauf | 7/7 Fälle PASS | Tatsächliche H2-Verhandlung und ausgewählte Phasenproben |
| Getrennte CRS-CI-Zelle | Ausgewählter Fall ohne funktionales PASS fehlgeschlagen | Envoy-Runtime-Orchestrierung mit Exit 2 auf Parent-PR-Head `ec7d5722` |

Die 29 positiven Nachlaufzeilen finalisieren den zuvor fehlgeschlagenen Kernbericht nicht rückwirkend. Auf dem Parent-PR-Head `ec7d5722` scheiterte außerdem die Envoy-Zelle des CRS-Workflows mit Exit 2; das Failure-Receipt nennt keine konkrete Ursache. Die erfolgreiche No-CRS-Nachprüfung klärt diesen CRS-Fehler nicht. Phase 2 verwendete zwei Wire-Teile mit `Content-Length`, keinen nachgewiesenen `Transfer-Encoding: chunked` mit versiegeltem Backend-Null-Empfang im Hold-Modus. Eine Dekompression komprimierter Antworten ist nicht belegt.

### Traefik native

**Ampel: GELB.** Der einzelne Produkt-Build und die Bereitstellung des Traefik-3.7.22-Runtime-Binary bestanden. Beide Sechs-Routen-Kernversuche erreichten noch keine Traefik-Hostanfrage. Ein späterer fokussierter H1-Produzent lief mit echten Hostproben, bestand aber die finale Validierung nicht.

| Ausgeführte Prüfung | Ergebnis | Geltung |
| --- | --- | --- |
| Erster Kernversuch | 0 Hostfälle, BLOCKED | Run-Verzeichnis Modus 0755 statt 0700 |
| Zweiter Kandidatenversuch | 0 Hostfälle, BLOCKED mit Exit 77 | Explizites privates `TRAEFIK_ENGINE_SOCKET_PARENT` fehlte |
| Fokussierter H1-Lauf auf exaktem Parent-Framework-Pin | 7/7 Host-Probe-Zeilen PASS; kanonischer Finalizer FAIL | Privates Socket-Elternverzeichnis gesetzt; Upstream-Receipt-Schema enthielt Streaming-Rejection-Felder/-Ereignisse, die der gepinnte Validator ablehnte |
| Getrennter HTTP/2-Safe-Hostlauf | 8/8 Fälle PASS | Echte HTTP/2-Native-Route im gewählten Safe-Modus |
| Getrennte CRS-CI-Zelle | 1/1 ausgewählter Fall `crs_sqli_anomaly_block` PASS | Parent-PR-Head `ec7d5722`; andere Evidence-Schicht |

Der fokussierte H1-Lauf verwendete das nötige eigentümerkontrollierte Socket-Elternverzeichnis mit Modus 0700 und lieferte echte Hostergebnisse. Sein Finalizer lehnte die Streaming-Rejection-Receipt-Form ab; dieser Validatorvertrag muss eng geprüft repariert werden, bevor ein kanonischer Nachweis vorliegt. Die bestehenden Backend-Receipt-Proben nutzen Bodies mit fester Länge, und im Streaming-Fall kann ein Byte das Backend erreichen. Ein gesonderter Hold-Test mit echtem Chunked-Wire und garantiert null Backendempfang fehlt. HTTP/2-Erfolg beweist keine Dekompression und Inspektion kodierter Antworten.

### lighttpd gepatcht

**Ampel: GELB.** Der einzelne Bau von gepatchtem Host und Modul und der gezielte Chunked-/Receipt-Test bestanden. Die vollständige geschützte Kernlaufzeit blieb auf diesem Host unerreichbar.

| Ausgeführte Prüfung | Ergebnis | Geltung |
| --- | --- | --- |
| Erster Kernversuch | 0 Hostfälle, BLOCKED | Geschützter Starter verlangt echte Nicht-Root-UID/GID |
| Getrennter Nicht-Root-Versuch | 0 Hostfälle, BLOCKED | Host verweigert `/proc/self/uid_map` mit `Operation not permitted` |
| Zweiter Kandidatenversuch | 0 Hostfälle; kein finalisiertes Resultat | `ALLOW_RUNTIME_DOWNLOADS=1` und `ALLOW_RUNTIME_BUILDS=1` fehlten bei der Provisionierung |
| Echter Phase-2-Chunked-/Backend-Receipt-Lauf | 6/6 Fälle PASS | Deny vor/nach EOS ohne Backendzustellung; Allow mit genau einer Zustellung |
| Getrennte CRS-CI-Zelle | 1/1 ausgewählter Fall `crs_sqli_anomaly_block` PASS | Parent-PR-Head `ec7d5722`; getrennt vom geschützten No-CRS-Kern |

Die sechs gezielten Fälle belegen die angeforderte Chunked-/Receipt-Eigenschaft für diese Route, aber nicht alle Lifecycle-, Protokoll- oder aktiven Inventarfälle. Für den nächsten Kernlauf müssen die erlaubten Build-/Downloadvariablen gesetzt sein und der Host die geschützte Namespace-Vorbereitung erlauben. Die Schutzanforderungen werden nicht abgesenkt. Ein HTTP/2-Beleg für lighttpd oder eine Dekompression komprimierter Antworten wird in dieser Bestandsaufnahme nicht behauptet.

## Bekannte Einschränkungen

Für die zentrale Readiness fehlt weiterhin ein akzeptierter kanonischer Kernlauf über sechs Routen. Die Kandidatenresultate und gezielten Host-Proben sind in der obigen Tabelle nach Geltungsbereich getrennt.

Folgender Commit: Die Traefik-Phase-1-Dokumentationspunkte (Upstream-Traefik-Quellcode, Lizenz für eine Upstream-Integration) sind mit Begründung abgehakt — es wird kein Upstream-Traefik-Quellcode importiert, und die repo-eigenen Quellen tragen die Apache-2.0-Lizenz des Repositorys, gemäß `ORIGIN.md`.

Folgender Commit 15.12.2026: Die TODO-Annotationen bilden die gemergte CRS-Arbeit ab (Framework #297 gepufferte Envoy-Zelle, #298 Traefik-Hold-Zelle) sowie die gemergte h1-h2-Lane (#299). Die AI-HANDOFF-Build-Tabelle, der generierte libmodsecurity-Compiler-Guide und die Guide-Generator-Konstanten bleiben ein eigener Parent-Folgepunkt; dieser PR behauptet ihre Erneuerung nicht.

Aktuelle Bestandsaufnahme 15.12.2026: Die sechs Guide-Paare enthalten kurze datierte Ampelblöcke. Nutzerdokumentation verwendet Klartext statt interner Fund-/Kampagnenkennungen. Die Testdokumentation unterscheidet 77 zugelassene Ausführungen / 100 entfaltete aktive Fälle von 1.156 Offline-Ausnahme-Selektoren / 2.644 entfalteten Offline-Fällen. Diese Inventarzahlen behaupten keinen vollständigen Test-PASS.

## Verbleibende Risiken

Die Annotationen sind nachzuziehen, wenn das Apache-Gate landet oder die gepufferte Host-Evidence aufgezeichnet wird; erst dann können die referenzierten TODO-Punkte mit echter Evidence abgehakt werden.

## Nicht ausgeführte Prüfungen mit Begründung

Ein erfolgreicher kanonischer Sechs-Routen-Kern und die vollständige aktive/Offline-/Runtime-Matrix liegen noch nicht vor. Die tatsächlich abgeschlossenen Einzelprüfungen stehen oben. Der lokale Sonar-Free-Secrets-Scan der gelesenen oder geänderten Dateien war sauber; eine tiefe Codeanalyse wird nicht behauptet.

## Finaler Diff- und Review-Status

Entwurf zur Review. Dieser Parent-Diff ändert nur Dokumentation; Framework-Verhaltenstests liegen in einem getrennten Framework-Branch. Keine MRTS-, Gitlink-, Workflow- oder Parent-Produktquellcode-Änderung.
