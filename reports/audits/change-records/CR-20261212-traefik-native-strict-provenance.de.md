# Change Record: CR-20261212-traefik-native-strict-provenance

**Sprache:** [English](CR-20261212-traefik-native-strict-provenance.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261212-traefik-native-strict-provenance |
| Datum (UTC) | 2026-12-12 |
| Basis-Revision | `9edd9f413408cf36de384a46cf91d21527e7cbf0` |

## Motivation und Problemstellung

Parent-PR #516 brachte die festen Common-Fehlerlabels am 12.12.2026 um 05:40:10 UTC nach master (Merge-Commit 4a2a7872464227a7318bdfc608c4264385053315). Die spätere Traefik-Native-H1-Strict-Arbeit zeigte eine getrennte Lücke: Eine angeforderte P4-Verbindungsunterbrechung belegte noch nicht, dass der Host seine Verbindung tatsächlich geschlossen hatte. Für Native- und MRC1-Builds fehlte außerdem ein begrenzter, unabhängig prüfbarer Quell-/Buildbeleg.

## Akzeptanzkriterien

Ein Strict-P4-Abbruch darf erst nach tatsächlichem Schließen der H1-Verbindung mit passendem Run, Transaktion, Regel, Phase und Status bestätigt werden. Ein nicht ausgeführter oder fremder Outcome muss scheitern. Produkt und Testfixtures verwenden Wirephase 5 für P4 und lehnen Phase 4 als P3 ab. Native-Engine- und MRC1-forwardAuth-Builder müssen quellen- und rollenbasierte Buildbelege erzeugen, ohne Runtime-Laden oder implizite Linkerinputs zu behaupten. Die vollständige Chat-07-Hostmatrix, alle Pflichtprüfungen, CI auf exakten Heads und sechs Parent-SonarCloud-Nullbefunde für Issues/Hotspots bleiben Mergebedingungen.

## Implementierungsentscheidung und Begründung

Die Native-Middleware hijackt und schließt die echte H1-Verbindung, bevor sie einen CONNECTION_ABORT-Outcome über die bestehende UDS-Transaktion sendet. Ein eigener begrenzter Kontext erlaubt die Bestätigung nach Abbruch des Request-Kontexts. Der C-Service verlangt wirksames Strict, H1, eine gestartete Antwort, eine ausstehende disruptive P4-Entscheidung und unveränderten sichtbaren Status. Er leitet Identitäten aus dem Servicezustand ab und löscht Pending zum Schutz vor Duplikaten. Der Go-Client validiert die exakte Bestätigung vor FINISH und DESTROY bei ResponseIncomplete und ResponseEOS=false. Die gemeinsame P4-Wirephase ist 5. Der Go-Verhaltenstest gehört zum Framework-Overlay und wird dort als gebundene Testquelle geführt.

Beide Buildskripte exportieren ihre gewählte private Buildwurzel und rufen einen eng begrenzten Helfer auf, der vertrauenswürdige Compile-/Linkrollen, Inputs, Outputs, Producerpfad und Befehlsherkunft rekonstruiert. Er öffnet jede validierte Pfadkomponente ab dem literalen Wurzelverzeichnis über den vorhandenen Verzeichnisdeskriptor, lehnt Symlinkkomponenten mit O_NOFOLLOW ab und prüft Eigentümer und Modus des Belegverzeichnisses am geöffneten Deskriptor. Belegoperationen akzeptieren einen validierten Namen aus genau einer Komponente. Der Helfer bindet außerdem den ausführenden Checkout, entfernt geprüfte alte Ausgaben vor jedem Compileraufruf und verlangt nach Exit 0 eine neu erzeugte Ausgabe. Die Wahl der Ausgabewurzel erfolgt in einem eigenen begrenzten Helfer. Belege binden Run und Revisionen, halten Hashes fest und kennzeichnen geladene Runtime-Identität und implizite Linkerinputs ausdrücklich als unbelegt. Ein Build wird dadurch nicht zum Hostbeleg hochgestuft.

## Geänderte Dateien

- connectors/traefik/native_middleware/engine_uds.go
- connectors/traefik/native_middleware/middleware.go
- connectors/traefik/src/traefik_engine_protocol.h
- connectors/traefik/src/traefik_engine_service.c
- connectors/traefik/tests/traefik_engine_protocol_test.c
- connectors/traefik/build/build-connector.sh
- connectors/traefik/build/build-engine-service.sh
- connectors/traefik/build/build-provenance.py
- connectors/traefik/tests/test_build_provenance.py
- dieses englisch/deutsche Change-Record-Paar

## Ausgeführte Befehle

Manuelle SSH-Sonar-Secrets-Scans der geänderten Dateien und gelesenen Logs endeten mit Exit 0. Go-Modultests und Race-Tests mit gepinntem Go 1.27.4 bestanden mit 23 ausgeführten Verhaltensunterfällen und ohne Skips; go vet endete mit 0. Der direkte C17-Protokolltest mit Warnungen als Fehlern bestand nach Korrektur eines anfänglichen P4-Fixturefehlers 77/77 Fälle. Zwanzig adversariale Buildprovenienztests bestanden, darunter ein echter Linkeraufruf nur mit Versionsausgabe, der Exit 0 liefert, aber keine neue Binärdatei erzeugt; der gehärtete Helfer lehnt diesen Pfad ab. Reale Native-Engine- und MRC1-forwardAuth-Builds endeten mit Exit 0 bei 63 beziehungsweise 67 Compile-/Linkbefehlen. Parent make test-engine-service endete mit Exit 0, einschließlich echtem UDS-Service und negativen Cleanup-/Deadline-Fällen. Zwei Go-Overlaypaketläufe gegen echte C-Services, Reject und ProcessPartial, endeten jeweils für Go und Service mit Exit 0, 101 PASS-Zeilen, keinem SKIP/FAIL und entfernten privaten Sockets. Das sind lokale Ergebnisse aus geänderten Arbeitsbäumen im Aufgabenlauf t07-resume-20261211; der frühe Parent-Go-Test wurde anschließend in das Framework-Overlay verlegt. Die anschließende Korrektur der Komponentenvalidierung bestand 25/25 Provenienztests ohne Skips, Ruff und McCabe mit Grenzwert 15 sowie reale Native-Engine- und MRC1-forwardAuth-Builds mit Exit 0. Diese nachfolgenden Builds verwendeten einen geänderten Arbeitsbaum. Retakes auf sauberen endgültigen Revisionen stehen aus.

## Security-Auswirkung

Die H1-Abbruchbestätigung ist auf die eigene ausstehende Strict-P4-Entscheidung des Service beschränkt. Fehlgeschlagener Close, fremde Transaktion, falsche Phase, Safe/Off und doppelte Outcomes können sie nicht bestätigen. Der Buildprüfer lehnt unvertrauenswürdige oder mehrdeutige Rollen-/Inputangaben ab. Keine Änderung schwächt Validierung, Log-Redaktion oder Quality Gates.

## Runtime-Evidence

Der Go-Test nutzt einen echten net/http-Server: sichtbarer Status 200 und gelieferte Bodybytes werden nach H1-Close von io.ErrUnexpectedEOF gefolgt. Der C-Protokolltest prüft die exakte Servicebestätigung und Ablehnungsfälle. Reale Builds und servicegestützte Go-Overlays liefen lokal. Ein kanonischer Traefik-Strict-Hostbeleg auf den endgültigen unveränderlichen Revisionen fehlt weiterhin; ein früherer Safe-Host-PASS belegt Strict nicht.

## Bekannte Einschränkungen

Die aufgeführten Zwischenergebnisse stammen aus früheren geänderten Parent- und Framework-Arbeitsbäumen. Die Nachkorrektur der Komponentenvalidierung lief auf Parent-Head 88467c87 mit lokalen Änderungen und Framework-Pin 5b17c4af. Buildbelege setzen ausdrücklich worktree_dirty=true, runtime_loaded_attested=false und implicit_linker_inputs_attested=false. Die Hauptprojekt-Cloudanalyse für Parent-PR #534 auf 88467c8772e1fd289dd2e08f615fe50a2e4a4402 hatte weiterhin Quality Gate ERROR und fünf neue offene Issues: vier Pfadbefunde pythonsecurity:S8707 und einen Komplexitätsbefund python:S3776. Die lokale Korrektur der Komponentenvalidierung und Ausgabewurzelauswahl adressiert diese Befunde; ihr Cloud-Ergebnis steht aus. Für diese Änderung existiert noch kein Host-, CI- oder Cloud-Nullbeleg auf finalem Head. Der vollständige Chat-07-Abschluss hat noch ungelöste Zuordnungen und fehlende unabhängige Proofadapter.

## Verbleibende Risiken

Ein Hostfehler bei Strict-H1-Close/ACK oder unvollständige Prozess-/Konfigurationsprovenienz kann in der Endmatrix sichtbar werden. Bis zu Beobachtung und Korrektur bleiben solche Ergebnisse Fehler. Framework- und Parent-master ändern sich unabhängig; finale Belege müssen exakte integrierte Revisionen binden.

## Nicht ausgeführte Prüfungen mit Begründung

Retakes auf sauberen endgültigen Heads für Go/C/Build/Selftest/Overlay, Native H1 Safe/Strict und weitere Pflichtprofile, vollständiges Closure-Bundle mit NOT_EXECUTED=0, neue PR-CI und alle sechs aktuellen Parent-SonarCloudanalysen stehen aus. Sie sind vor dem Merge erforderlich; bestandene Zwischenprüfungen ersetzen sie nicht.

## Finaler Diff- und Review-Status

Der Security-Review fand und reproduzierte einen False-PASS-Fehler bei einer alten Buildausgabe; der Helfer entfernt sie nun vor der Ausführung, und ein unabhängiger Nachreview fand keinen weiteren belegten Fehler. Ein eigener Review der Komponentenvalidierung fand keinen bestätigten Fehler bei Pfadtraversierung, TOCTOU, Deskriptorverlust oder False-PASS; eine neue Cloudanalyse muss die gemeldeten Befunde noch prüfen. Der aktuelle Diff und die Tests sind Zwischenstand. Finale Diff-, Secrets-, Dokumentations-, CI-, Cloud- und Hostprüfung stehen aus. Dieser Record behauptet weder den vollständigen Chat-07-Abschluss noch einen Merge der neuen Änderung.
