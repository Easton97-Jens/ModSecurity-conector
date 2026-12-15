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

Bezugsstand: Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`, unveränderter Framework-Pin `0bf377f873acc405d290f980dbb99421777a33d5`, MRTS-Pin `488e75388d917615feecab91650c3278b9c78b1e`. Die getrennten Framework-Reparaturen stehen in [Framework-Draft-PR #305](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/305). Selektoren, expandierte Fälle, archivierte Definitionen und tatsächlich ausgeführte Methoden sind verschiedene Zähleinheiten; Wiederholungen erhöhen die Zahl eindeutiger Tests nicht.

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
| NGINX | BLOCKED vor Host-Start: vorbereiteter Prefix im Aggregat nicht übergeben | Separater HTTP/2-Hostlauf 7/7 PASS; Kandidatenkern zunächst wegen fünf fehlender Fault-Bibliotheken blockiert, Bibliotheken danach gebaut |
| HAProxy HTX | FAIL vor Abschluss des Host-Kerns: First-Byte-Fenster startete vor Daemon | Framework-Grenztests 11/11 PASS; Kandidatenkern bei dieser Berichtsrevision noch im Lauf |
| Envoy | FAIL mit 66 PASS, 1 FAIL im Rohkatalog: BUFFERED-Validator verlangte mehrere Callbacks | Reparierter Lifecycle-Test 12/12 PASS; separater HTTP/2-Safe-Hostlauf 7/7 PASS |
| Traefik | BLOCKED vor Hostanfragen: Katalogverzeichnis Modus 0755 statt 0700 | Separater HTTP/2-Safe-Hostlauf 8/8 PASS; Kandidatenkern noch im Lauf |
| lighttpd gepatcht | BLOCKED vor Hostanfragen: geschützter Starter benötigt echte Nicht-Root-UID/GID, Host verweigert `/proc/self/uid_map` | Gezielter echter Phase-2-Chunked-/Backend-Receipt-Lauf 6/6 PASS; Kandidatenkern noch im Lauf |

Erster Kern-Run-ID `core-20261215T1053Z-506f8e06`: Exit 2, daher kein Readiness-PASS. Zweiter Run-ID `core-20261215T1225Z-506f8e06-f24b1`: Apache 21/21 PASS; übrige Routen waren beim dokumentierten Zwischenstand nicht vollständig abgeschlossen. Der zweite Lauf nutzt Parent-Produktstand `506f8e06` mit Framework-Kandidat `24b1af6e`, nicht den Parent-Pin. H2-Proben sind echte Host-Wire-Nachweise, aber kein Ersatz für den kanonischen Kern.

Phase-2-Deny mit echtem HTTP-Chunked-Wire und backendseitig null Empfang ist nur für lighttpd mit sechs gezielten Fällen belegt. Apache besitzt eine Mock-Socket-Chunk-Barriere; NGINX hat keinen attestierten Chunked-/Receipt-Paarbeleg; HAProxy HTX nutzt Fixed-Length-Hostproben und erlaubt im bestehenden Vertrag 0 oder 1 Upstream-Anfragen; Envoy sendet zwei Wire-Teile mit `Content-Length`; Traefik hat Fixed-Length-Receipts und kann im Streaming-Fall ein Backend-Byte sehen. Der Punkt „für jede Route“ bleibt offen. Komprimierte Antworten sind für die gewählten nativen Routen nicht als dekomprimiert und inspiziert belegt; HTTP/2 beweist diese Eigenschaft nicht. Apache H2 Phase 2 mit quellgebautem libcurl ist ebenfalls offen.

Die lokale, nicht versionierte Bestandsauswertung und `.claude`-Checkliste sind für PR-Leser durch diesen Abschnitt vertreten. Nachweislich erledigt und in der lokalen Checkliste abgehakt sind die gemergte NGINX-`h1-h2`-CI-Lane, die aktualisierten Connector-TODOs und sechs EN/DE-Statusseiten mit Ampel. Offen bleiben der erfolgreiche Sechs-Routen-Kern, die volle aktive/Offline-Ausführung, alle Routen umfassende Chunked-Receipts, vollständige H2-/Kompressionsabdeckung sowie der Ersatz aller Quelltext-Mutationstests. Ein tiefer Sicherheitsscan wurde auf Nutzerwunsch beendet; die begrenzte Secrets-, CI-Vertrags- und Verhaltensprüfung bestätigte keinen neuen Exploitbefund.

CI-Readback für Parent-Head `506f8e06` am 15.12.: 20 Workflows erfolgreich, der native Sonar-Sicherheitsjob noch in der Warteschlange, der Workflow „Connector runtime with CRS and no MRTS“ fehlgeschlagen. Innerhalb dieser Matrix bestanden Apache, HAProxy, Traefik und lighttpd; die Envoy-Zelle endete mit Exit 2 im gepinnten Runtime-Smoke, und das Fünf-Zellen-Aggregat schlug deshalb fehl. Das hochgeladene Envoy-Failure-Receipt nennt nur „runtime did not complete successfully“; eine konkrete Ursache ist damit noch nicht belegt. Dieser CI-Fehler bleibt offen und wird nicht als PASS gezählt.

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
