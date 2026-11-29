# Change Record: CR-20261129-traefik-phase4-host-closure

**Sprache:** [English](CR-20261129-traefik-phase4-host-closure.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261129-traefik-phase4-host-closure |
| Datum (UTC) | 2026-11-29 |
| Basis-Revision | `252991a5aeb045683d0b0bc14ce44894658a9005` |

## Motivation und Problemstellung

Das native Plugin wies `phase4Mode=off` ab und verwendete Safe als Standard. Klassisches MRC1 ForwardAuth konnte Strict zulassen, obwohl sein Observer späte Regelentscheidungen nur als log-only bestätigte. Der MSC2-Wrapper konnte eine HTTP-Entity nach technischen Response-, Outcome- oder Finish-Fehlern vollständig abschließen, einschließlich des Request-Terminal-Finish-Zweigs. Ein Antwort-Handler ohne Schreiboperation konnte außerdem einen fehlgeschlagenen Claim-, Responseheader- oder Commit-Austausch als implizites HTTP 200 enden lassen.

## Akzeptanzkriterien

Die native Konfiguration akzeptiert `off`, `safe` und `strict`, verwendet `off` als Standard und erhält die native Inspektion. Klassisches MRC1 weist Strict bei `--check-config` und vor HTTP-/Provenance-Listenern ab. Technische MSC2-Fehler nach Commit verhindern einen regulären Entityabschluss; No-write-Fehler vor Commit liefern 503 mit entfernten Originalheadern; gültiges Safe-Log-only und erfolgreiche Finish-Kontrollen bleiben gesund. Jeder Laufclaim behält seinen tatsächlichen Host-, Adapter-, Quellen- und Transportumfang.

## Implementierungsentscheidung und Begründung

Das native Off-Verhalten bleibt im bestehenden Interventionspfad. Das klassische MRC1-Routenprofil wird lokal kopiert und seine Strict-Postcommit-Fähigkeit entfernt, ohne die von MSC2 verwendete gemeinsame Registry zu ändern. Der gemeinsame Autorisierungs-Konfigurationscheck prüft die Transaktionsprofilzulassung; die klassische Route prüft vor ihrem Provenance-Listener vor. MSC2 bewahrt Outcome-/Finish-Austauschfehler und verlangt eine Allow-Bestätigung, einschließlich Request-Terminal-Finish; Fehler nach Commit führen über `http.ErrAbortHandler` zum Abbruch. Der Precommit-Fehlerersatz wird auch nach der Finalisierung angewandt, damit ein Handler ohne Schreiboperation den 503-Pfad nicht umgehen kann. Die dokumentierte Grenze des nativen Streaming-ReverseProxy bleibt sichtbar: echte libmodsecurity-P4-Auswertung erfolgt am EOS nach Response-Commit, daher qualifiziert sein synthetischer Precommit-Writerzweig keinen echten P4-Body-Deny am Host.

## Geänderte Dateien

`common/runtime/http_authorization_service.c`; `connectors/traefik/src/traefik_forwardauth_service_main.c`; `connectors/traefik/native_middleware/middleware.go`; `connectors/traefik/composite_middleware/middleware.go`; `connectors/traefik/README.md` und `README.de.md`; `connectors/traefik/native_middleware/README.md` und `README.de.md`; dieses Change-Record-Paar. Regressionsoverlays, Hostrunner, Inventarbindungen und ihre Records gehören zum separaten Framework-Checkout. Der Parent-Gitlink bleibt unverändert; MRTS ist lesend.

## Ausgeführte Befehle

Der Coordinator bewahrt genaue Befehle und Exitcodes im Tasklauf. Native-Go-Overlay: 219 PASS mit einem historischen Body-Policy-Skip; separate echte Common-/libmodsecurity-UDS-Läufe führten anschließend den unveränderten Body-Policy-Test mit Reject und ProcessPartial aus, jeweils zehn PASS-Knoten ohne Skip. Composite-Go-Overlay nach Request-Terminal- und No-write-Fix: Exit 0, 49 PASS-Knoten, kein Skip; seine HTTP-/private-UDS-Kontrolle schlug vor dem Fix fehl und besteht danach für verlorene, abgelehnte und falsch zugeordnete Finish-Bestätigungen. Die No-write-Regression reproduzierte vor dem Fix dreimal implizites HTTP 200; Claim-, Responseheader- und Commit-Fehler liefern danach 503 mit entfernten Originalheadern. Kompilierte MRC1-Admissionregression: zwölf Modus-/Startkombinationen PASS. Native-H2-Vertragssuite sowie Dokumentations-/Generatorprüfungen stehen in den Framework-Change-Records. `ci/tools/new-change-record.py check` bestand den Record-Strukturvertrag. Der migrierte Framework-Checker `check-bilingual-docs.py` bestand für die Parent-Dokumentation; der alte Parent-Checkerpfad fehlt. `git diff --check` bestand. Diese Dokumentationsprüfungen validieren keine Runtime-Evidenz.

## Security-Auswirkung

Technische Postcommit-Fehler erscheinen nicht mehr als erfolgreicher HTTP-Abschluss; No-write-Fehler vor Commit werden nicht mehr zu implizitem HTTP 200. Nicht unterstütztes klassisches MRC1 Strict scheitert vor Verkehr. Authentifizierung, private UDS-Zulassung, Framegrenzen, Timeouts und Cleanup-Kontrollen werden nicht gelockert. Off erhält die native Inspektion und erlaubt Antworten nicht pauschal. MIME-Auswahl sowie Reject-/ProcessPartial-Grenzen bleiben libmodsecurity-Regeldirektiven; Hostpuffer und Transportgrenzen sind davon getrennt. Strict kann das Framing erst beenden, nachdem alle Nutzbytes übertragen wurden; ein Zurückhalten des Bodys wird nicht zugesagt.

## Runtime-Evidence

Der Lieferbranch basiert auf Parent `252991a5aeb045683d0b0bc14ce44894658a9005`; die erhaltenen Runtime-Receipts entstanden auf der ursprünglichen Entwicklungsbasis `0c2698a2f75993510be85403827524f3d1958b77`. Ihre Quellhashes belegen die getesteten Quellbytes, keine zukünftige Liefercommit-SHA.

Taskreceipts bewahren getrennte Ebenen. `mrc1-h1-next/build/{off,safe}/result.json` meldet je acht diagnostische P1–P4-Fälle mit echtem Traefik H1, P1-/P2-Sperre ohne geschützten Upstreamdispatch, P3-Sperre vor Originalentity, native Deny-/Sentinel-Korrelation für spätes P4 und Folgeanfrage derselben Verbindung. `native-h2-audit-cleanup-final/verification.json` meldet 2/8/2 PASS für Off/Safe/Strict mit 171 geprüften Quelldateien, verifiziertem TLS 1.3/ALPN h2 und transaktionsgebundener nativer P4-Sentinelevidenz. Strict-Zielstream 3 liefert HTTP 200/33 Bytes, danach RST_STREAM Code 2; Peer und Folgeanfrage enden auf derselben Verbindung regulär. Native Audit-Matchwerte werden aus einem privaten begrenzten Log geprüft und vor PASS entfernt; erhalten bleiben ausdrücklich abgeleitete Regel-/Transaktions-/Anzahl-/Hashmetadaten. `msc2-h2-no-write-final/final-verification.json` meldet nach dem No-write-Fix acht PASS mit Exit 0, 182 stabilen Quelldigests, gesunden Peer-/Folgestreams und erfolgreichem Prozess-/Socket-/Port-Cleanup. Das frisch gebaute Dienstbinary hat SHA-256 `eb7a4eb76a843554afc7a1c81b6ea1b2cbaf1c2aff28de5386a4a77c2695f1d4`; Strict setzt Zielstream 3 mit Code 2 zurück. Diese acht MSC2-Hostfälle injizieren keine verlorenen ACKs; diese Regression liegt auf der Go-HTTP-/private-UDS-Ebene. `native-h1-final-next/final-summary.json` meldet Baseline, Off, Safe-Wiederholung, Strict und CRS-Wiederholung PASS mit stabilem Quellabschluss aus 165 Dateien und gestoppten Prozessen. Der erste Safe-Replay scheiterte am Readiness-EOF-Orakel vor jeder nativen P4-Entscheidung und bleibt erhalten. Direktproben bleiben diagnostisch.

## Bekannte Einschränkungen

Die kanonische Abnahme von `full-lifecycle-traefik-native` bleibt unvollständig. `canonical-native-resume/result.json` dokumentiert ein terminales Vorbereitungszeitlimit von 600 Sekunden mit Exit 124, Manifest `NOT_EXECUTED`, Host/libmodsecurity `not_provisioned` und einem Komponenten-Snapshot mit null Bytes. Hoststart, Clientanfrage und Fallresultat wurden nicht erzeugt; Quellguards wurden nicht umgangen. Klassisches MRC1 besitzt einen generischen Wrapper, sein neues Diagnosepayload ist jedoch kein vollständiger collector-kompatibler kanonischer P1–P4-Vertrag; ein kanonisches MRC1-PASS wird nicht behauptet. Nativer P4-Body-Deny vor Commit ist auf der getesteten Streaming-ReverseProxy-Route nicht erreichbar. Engine-MIME-/Limit-Hostmatrizen, alle Transportkombinationen, kanonische CRS-Qualifikation und die endgültige Auslieferung sauberer Revisionen bleiben eigene Lücken.

## Verbleibende Risiken

Die ursprünglichen Parent- und Framework-Entwicklungsworktrees waren bei Erzeugung der erhaltenen Runtime-Receipts ohne Commit; diese Receipts erfassen ausdrücklich den Dirty-Zustand. Der getrennte Liefercheckout war bei der ersten Veröffentlichung committet und sauber; Dokumentationsänderungen an diesem Record erzeugen keine neue kanonische Hostqualifikation. Die Framework-Tests liegen im getrennten [Framework-Draft-PR #200](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/200) und sind nicht über einen neuen Parent-Gitlink ausgeliefert. Die Änderung des gemeinsamen Autorisierungs-Konfigurationschecks betrifft weitere Aufrufer und benötigt vor breiter Auslieferung deren passende Validierung auf der aktuellen Revision. Quelldigests identifizieren lokale geprüfte Eingaben; sie belegen kein sauberes kanonisches Revisionspaar, keine Produktionsreife und keine globale Capability-Hochstufung.

## Nicht ausgeführte Prüfungen mit Begründung

Gehostete CI- und Sonar-/Quality-Gate-Prüfungen wurden für den zuerst veröffentlichten Parent-Head gestartet und standen bei dieser Record-Aktualisierung noch aus. Ein Dokumentationsfolgecommit benötigt neue Prüfungen auf seinem neuen Head; ein terminales aktuelles CI- oder Quality-Gate-Ergebnis wird nicht behauptet. Die abschließende kanonische Abnahme des sauberen Revisionspaars lief nicht. Der Nutzer setzte alle lokalen Sonar-/Hook-Arbeiten für diese Aufgabe ausdrücklich aus; ein lokales Sonar-Ergebnis wird nicht behauptet. Das kanonische Zeitlimit bleibt ein Abnahmeblocker. Ein finales kanonisches PASS benötigt weiterhin ein autorisiertes sauberes Parent-/Framework-Kandidatenpaar sowie erfolgreiche Komponentenpräparation und Hostausführung.

## Finaler Diff- und Review-Status

Der isolierte Lieferbranch `codex/chat07-traefik-20261129` basiert auf Parent `252991a5aeb045683d0b0bc14ce44894658a9005`. Sein erster Commit `a24a4ad5e81457d40e70ed96e8a543a73db6c171` wurde gepusht und als [Parent-Draft-PR #470](https://github.com/Easton97-Jens/ModSecurity-conector/pull/470) geöffnet; dieser Head wurde offen und mergeable beobachtet, mit gleicher lokaler, Remote-Branch- und PR-Head-SHA. Der getrennte [Framework-Draft-PR #200](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/200) enthält die neuen Regressionstests und Runner. Die ursprüngliche Entwicklungsbasis war Parent `0c2698a2f75993510be85403827524f3d1958b77` mit Framework `3ee3ac86a76e4b732a366bd3c72ca3e9213f0216`; die ursprünglichen Receipts behalten diese Bindung. Der Parent-Gitlink bleibt `987cd75434a7fd46d18b5140cc35e45ec36a57c7`; Merge oder Gitlinkwechsel erfolgten nicht. Die relevanten lokalen Prüfungen bestanden. Gehostete Checks und Quality Gates stehen aus und müssen für den Dokumentationsfolgehead erneut gelesen werden. Fokussierte Regressionen und Quellenreview stützen die begrenzten Fixes; die vollständige Chat-07-Abnahme bleibt unvollständig.
