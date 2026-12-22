# Change Record: CR-20261222-common-c-findings

**Sprache:** [English](CR-20261222-common-c-findings.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261222-common-c-findings |
| Datum (UTC) | 2026-12-22 |
| Basis-Revision | `6f060187840c7e09ce9ecdc418aefef30f15d6e0` |

## Motivation und Problemstellung

Ein Vergleich des Common-C-Codes mit seiner Rust-Portierung ergab eine Liste von Befunden zu Sicherheit, Korrektheit und Wartbarkeit (S1–S7, K1–K31, W1–W20). Die meisten betreffen Common-Verträge, die jeder native Connector verwendet. Diese Änderung korrigiert sie im C-Code. Außerdem arbeitet sie die Punkte der Connector-TODO-Listen ab, die keinen Host-Lauf brauchen.

## Akzeptanzkriterien

- Jeder Befund ist korrigiert oder steht mit Begründung unter den bekannten Einschränkungen.
- Ein Event mit langer URI wird mit gekürzter, gekennzeichneter URI geschrieben statt verworfen, und die Integritätskette hasht denselben Text.
- Regelsatz und native Engine überleben jede Transaktion, die sie verwendet, auch wenn Threads während des Herunterfahrens Transaktionen beenden.
- Widersprüchliche Entscheidungen, Header mit eingebettetem NUL-Byte und mehr als 256 Header werden abgelehnt.
- Die Common-Unit-Tests bestehen als optimierter Build und mit ASan/UBSan. Die Komponenten aller Connectoren bauen ohne Projektwarnungen.
- `ModSecurity-conectoren` behält jeden Connector. Die Änderung löscht keine Datei und bringt keinen Commit von `master` mit.
- Kein aktiver Testfall verliert gegenüber der Basisrevision sein Ergebnis.

## Implementierungsentscheidung und Begründung

**Events und Logtext (S1, S3, S5, K16, K17, K19, W3, W9, W11).** Die begrenzte URI-Darstellung, die bisher nur NGINX hatte, liegt jetzt in Common. JSONL, Integritätskette und alle Connectoren kürzen eine URI gleich und behalten den Redaktionsmarker. Das Größenlimit gilt für die geschriebene Zeile. JSON maskiert DEL, U+2028 und U+2029. Logtext ersetzt C1- und bidirektionale Steuerzeichen. Common-Runtime und Apache fragen libModSecurity ab 3.0.18 nach der Regel-ID, wenn deren Meldungstext mehrdeutig ist. Die Integritätskette hasht Flags als 0 oder 1, so wie JSONL sie veröffentlicht.

**Eingabegrenzen (S2, K5, K10, K11, K30, K31).** Mapper und Common-Runtime lehnen Header mit eingebettetem NUL-Byte ab, die Runtime außerdem Konfigurationszeilen mit NUL-Byte. Das Standardlimit für Header ist das Common-Maximum von 256, und ein Limit von 0 lässt keine Header zu. Content-Types akzeptieren nur HTTP-Token-Zeichen. Der Hostname hat ein eigenes Limit von 1024 Byte. Der Response-Companion-Client akzeptiert nur gültige Commit-Flags und lehnt einen Erfolgsstatus für eine verweigerte oder fehlgeschlagene Antwort ab.

**Lebensdauer (S6, K28, W15).** Die Engine zählt ihre lebenden Transaktionen zusammen mit dem Schließzustand in einem atomaren Wort. Nach dem Schließen beginnt keine Transaktion mehr, und die letzte Transaktion gibt Regelsatz und native Engine frei. Der Regelsatz lässt sich nicht ersetzen, solange Transaktionen ihn verwenden. Zerstört ein Host die Runtime mit lebenden Transaktionen, behält sie ihren Speicher und schreibt eine Warnung.

**Entscheidungen (K1, K2, K12–K15, K20).** Art, Status und HTTP-Status einer Entscheidung widersprechen sich nicht mehr. Ein Redirect braucht ein Ziel und einen Status, bei dem Clients `Location` folgen. Ein Fehler blockiert immer. Ein blockierter Status mit einer durchlassenden Art gilt als ungültige Engine-Antwort.

**Verträge und Hilfsfunktionen (K3, K4, K6–K9, K18, K21–K27, K29, W2, W4–W6, W8, W12, W14, W16).** Mapper und Metadatenaufrufe schreiben alles oder nichts. Zu frühes Logging schlägt fehl, ohne die Transaktion zu beenden. Companion-Phasen brauchen einen gebundenen Vertrag. Die Korrelations-Registry trennt Connector und Host und gibt nie den Eintrag einer neueren Transaktion frei. Speicherbuchhaltung und Event-Sequenz stoppen bei einem Fehler, statt überzulaufen. Direktiveneinträge sind unveränderlich. Kommentare nennen jetzt ungenutzte Felder, geliehene Zeiger und Callback-Regeln.

**Laden von Regeln und Entscheidungstext (S4, S7, W20).** Ein gescheitertes Laden von Regeln meldet immer einen Fehler, auch wenn das Backend keinen setzt. Ein gescheiterter Transaktionsstart liefert eine eigene Meldung statt eines Zeigers auf Text der zerstörten nativen Transaktion. `master` enthält dieselbe Korrektur aus #578; dieser Branch hängt nicht davon ab.

**TODO-Listen.** Die Einträge von Apache und NGINX zu Lizenz, Build-Strategie, Capability-Flags und Filterreihenfolge sind erledigt. Die Apache-Compiler-Anleitung exportiert jetzt `CONNECTOR_REVISION` und `TEST_ROOT`; ohne sie scheitert ihr Materialisierungsschritt. Zwei Statusangaben zur Ablehnung in Phase 4 entsprachen einem älteren Stand und sind korrigiert. Für HAProxy und Traefik dokumentieren die Herkunftsdateien jetzt Upstream-Quelle, Lizenz und Integrations-API; die zugehörigen Punkte sind erledigt. Die übrigen Punkte dieser Listen und alle offenen Punkte für Envoy, lighttpd und die Vorlage brauchen einen Host-Lauf, Build-Protokolle oder einen konkreten neuen Connector.

## Geänderte Dateien

- Common-Quellen und -Header in `common/src/`, `common/include/msconnector/` und `common/runtime/`.
- `connectors/apache/src/mod_security3.c`, `connectors/nginx/src/ngx_http_modsecurity_event_uri.h`, `connectors/lighttpd/module/mod_msconnector.c`, `connectors/lighttpd/src/lighttpd_modsecurity_mapper.c`.
- Neue Tests `common/tests/common_contract_test.c` und `common/tests/transaction_lifetime_test.c`, eingetragen in `common/tests/run-unit-tests.sh`. `common/tests/runtime_companion_capacity_test.c` prüft zusätzlich einen gescheiterten Transaktionsstart.
- `TODO.md` von Apache, NGINX, HAProxy und Traefik, `ORIGIN.md` von HAProxy und Traefik, `connectors/nginx/README.md` und `docs/build/compilers/apache.md`, jeweils mit deutscher Fassung.
- `connectors/traefik/SOURCE_MAP.json` und `scripts/generate_compiler_guides.py`, der Generator der Compiler-Anleitungen.
- Dieses Change-Record-Paar.

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| `common/tests/run-unit-tests.sh` mit `MODE=plain` und `MODE=asan` gegen libModSecurity 3.0.18 | Exit-Code 0 |
| `transaction_lifetime_test` mit ThreadSanitizer | Exit-Code 0, keine Meldung |
| `check-common-helpers.sh` | Exit-Code 0 |
| Prüfskripte des Repositorys für Common, Connectoren und Dokumentation (44 Skripte) | 36 bestehen; 5 schlagen auf der Basisrevision ebenso fehl; 3 sind mangels lokaler Host-Header oder Downloads blockiert |
| 155 Testmodule des gepinnten Frameworks `412e200b` | zwei fehlgeschlagene Fälle mehr als auf der Basisrevision: die archivierten Fälle unten |
| 263 Testmodule des Frameworks `42f34b33`, des letzten Stands mit Tests für alle Connectoren (3496 Tests) | dieselben zwei zusätzlichen Fälle |
| 7 native Selbsttests und 4 Go-Module mit Framework `42f34b33` (HAProxy, Envoy, Traefik, lighttpd) | Exit-Code 0 |
| Build-Skripte der Komponenten von Envoy, Traefik, HAProxy und lighttpd | Exit-Code 0, keine Warnungen |
| HAProxy 3.2.28 mit HTX-Overlay, dynamisches Modul für NGINX 1.31.8 und Modul für Apache 2.4.66, gebaut gegen libModSecurity 3.0.18 | Exit-Code 0, keine neuen Warnungen, keine offenen Common-Symbole |

## Security-Auswirkung

Die Änderung schließt Lücken bei Audit-Events, Eingabeprüfung und Objektlebensdauer. Jede neue Ablehnung schlägt geschlossen fehl. Keine Prüfung, Grenze oder Redaktion wird schwächer, und Diagnosen enthalten keine Request-Daten.

## Runtime-Evidence

Es wurde keine Runtime-Evidence erhoben oder beansprucht. Kein Webserver hat mit dieser Änderung einen Request verarbeitet.

## Bekannte Einschränkungen

**Geändertes Verhalten**

- NGINX und Apache lehnen einen Request oder eine Response mit mehr als 256 Headern ab. Der bisherige Standard war 1024.
- Die Events `client_cancel` und `upstream_disconnect` haben die Stufe `error`, passend zu ihrem veröffentlichten Status.
- Events mit langer URI erscheinen mit `truncated: true`, statt zu fehlen.

**Offen, weil der gepinnte Framework-Vertrag das heutige Verhalten festlegt.** Jeder dieser Punkte braucht zuerst eine Framework-Änderung.

- S1 für NGINX und HAProxy: Framework-Quellprüfungen binden deren Quelltext.
- S3: Ungültige UTF-8-Bytes werden in JSON nicht eigens markiert.
- K1: Der Redirect-Status 399 bleibt erhalten.
- K23: Ein fremder Aufrufer der Registry erhält `CORRELATION_MISMATCH` statt `CORRELATION_MISSING`.
- W1 und W10: Die ungenutzten Definitionen bleiben.
- W19: `body_bytes_inspected` bleibt für Request-Bodys 0; der Vertrag dokumentiert das als unbekannt.
- Zwei archivierte Apache-Fälle erwarten, dass ein Event mit übergroßer URI verworfen wird: `test_oversized_serialization_never_opens_sink` und ein Fehlerfall aus `test_phase4_postcommit_safe_sink_failures_continue_without_second_response`. Sie gehören nicht zur aktiven Auswahl.

**Keine Codeänderung:** W7 beschreibt den Portierungsplan. W13 ist dokumentiert: Kein Connector verwendet die Korrelations-Registry. W17 beschreibt Prüfungen, die als Invarianten bleiben. W18 ist Verhalten von libModSecurity. Die R-Befunde betreffen den Rust-Code.

## Verbleibende Risiken

Die Workflows auf `ModSecurity-conectoren` erwarten Framework `42f34b33`, #581 hat aber `412e200b` gepinnt. Die meisten CI-Jobs brechen bei diesem Vergleich ab, bevor sie diese Änderung prüfen, und SonarQube Cloud analysiert sie nicht. `412e200b` enthält außerdem keine aktiven Tests für Envoy und Traefik. Die lokalen Läufe gegen beide Stände schließen diese Lücke nur für diese Änderung.

Draft #564 bearbeitet dieselben TODO-Dateien auf `master`. Ein späterer Merge zwischen den beiden Branches muss beide Fassungen zusammenführen. Die Lebensdauerregel ist mit einer Mock-Engine und Threads belegt, nicht während eines Server-Reloads.

## Nicht ausgeführte Prüfungen mit Begründung

- Host- und Runtime-Kampagnen: Sie brauchen eine eigene Freigabe.
- Lokaler Sonar-Secrets-Scan: Der Scanner-Host war nicht erreichbar. Der Diff wurde von Hand auf Zugangsdaten geprüft.
- Secret-Scan, CodeQL und OSV in der CI: Diese Workflows laufen nur für Pull Requests gegen `master`, nicht gegen `ModSecurity-conectoren`.
- Die Fuzzing-Skripte für Header und Parser waren nicht Teil des lokalen Laufs.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde gegen die Befundliste geprüft. Die Änderung wird als Draft-Pull-Request für CI und SonarQube Cloud ausgeliefert.
