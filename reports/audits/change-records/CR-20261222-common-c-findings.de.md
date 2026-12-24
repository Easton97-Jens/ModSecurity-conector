# Change Record: CR-20261222-common-c-findings

**Sprache:** [English](CR-20261222-common-c-findings.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261222-common-c-findings |
| Datum (UTC) | 2026-12-22 |
| Basis-Revision | `87d2ba3212f7c21bb7d7ab8c0c213da9d33dc2ef` |

## Motivation und Problemstellung

Ein Vergleich des Common-C-Codes mit seiner Rust-Portierung ergab eine Liste von Befunden zu Sicherheit, Korrektheit und Wartbarkeit (S1–S7, K1–K31, W1–W20). Die meisten betreffen Common-Verträge, die jeder native Connector verwendet. Diese Änderung korrigiert sie im C-Code. Außerdem arbeitet sie die Punkte der Connector-TODO-Listen ab, die keinen Host-Lauf brauchen.

Der Common-Teil entstand auf `8a42a3b54c38c73fb5b95d16039f5d1cb74de020` und wurde am 2026-12-23 gemergt. Eine Prüfung der vier nativen Connectoren auf `master` ergab danach weitere Host-Befunde (unten H3–H10 und H14–H16). Sie wurden mit echten Prozessen von Apache, NGINX, HAProxy und lighttpd nachgestellt. Die zugehörigen Testreparaturen sind ein eigener Framework-Pull-Request.

## Akzeptanzkriterien

- Jeder Befund ist korrigiert, war auf `master` bereits korrigiert oder steht mit Begründung unter den bekannten Einschränkungen.
- Ein Event mit langer URI wird mit gekürzter, gekennzeichneter URI geschrieben statt verworfen, und die Integritätskette hasht denselben Text.
- Regelsatz und native Engine überleben jede Transaktion, die sie verwendet, auch wenn Threads während des Herunterfahrens Transaktionen beenden.
- Widersprüchliche Entscheidungen, Header mit eingebettetem NUL-Byte und mehr als 256 Header werden abgelehnt.
- Die Common-Unit-Tests bestehen als optimierter Build und mit ASan/UBSan. Die Module für NGINX und Apache bauen ohne Projektwarnungen.
- Kein aktiver Testfall verliert gegenüber der Basisrevision sein Ergebnis.
- Apache beantwortet eine Anfrage nach einer statischen Datei auch mit ungelesenem Body normal und meldet einen fehlerhaften oder zu großen Body mit 400 oder 413 statt 500.
- Alle vier Connectoren bauen gegen libModSecurity 3.0.18 und die gepinnten Hosts ohne Warnungen im Projektcode.
- Jede Connector-README nennt das sichtbare Ergebnis eines Treffers in Phase 4.

## Implementierungsentscheidung und Begründung

**Events und Logtext (S1, S3, S5, K16, K17, K19, W3, W9, W11).** Die begrenzte URI-Darstellung, die bisher nur NGINX hatte, liegt jetzt in Common. JSONL, Integritätskette und alle Connectoren kürzen eine URI gleich und behalten den Redaktionsmarker. Das Größenlimit gilt für die geschriebene Zeile. JSON maskiert DEL, U+2028 und U+2029. Logtext ersetzt C1- und bidirektionale Steuerzeichen. Common-Runtime und Apache fragen libModSecurity ab 3.0.18 nach der Regel-ID, wenn deren Meldungstext mehrdeutig ist. Die Integritätskette hasht Flags als 0 oder 1, so wie JSONL sie veröffentlicht.

**Eingabegrenzen (S2, K5, K10, K11, K30, K31).** Mapper und Common-Runtime lehnen Header mit eingebettetem NUL-Byte ab, die Runtime außerdem Konfigurationszeilen mit NUL-Byte. Das Standardlimit für Header ist das Common-Maximum von 256, und ein Limit von 0 lässt keine Header zu. Content-Types akzeptieren nur HTTP-Token-Zeichen. Der Hostname hat ein eigenes Limit von 1024 Byte. Der Response-Companion-Client akzeptiert nur gültige Commit-Flags und lehnt einen Erfolgsstatus für eine verweigerte oder fehlgeschlagene Antwort ab.

**Lebensdauer (S6, K28, W15).** Die Engine zählt ihre lebenden Transaktionen zusammen mit dem Schließzustand in einem atomaren Wort. Nach dem Schließen beginnt keine Transaktion mehr, und die letzte Transaktion gibt Regelsatz und native Engine frei. Der Regelsatz lässt sich nicht ersetzen, solange Transaktionen ihn verwenden. Zerstört ein Host die Runtime mit lebenden Transaktionen, behält sie ihren Speicher und schreibt eine Warnung.

**Entscheidungen (K1, K2, K12–K15, K20).** Art, Status und HTTP-Status einer Entscheidung widersprechen sich nicht mehr. Ein Redirect braucht ein Ziel und einen Status, bei dem Clients `Location` folgen. Ein Fehler blockiert immer. Ein blockierter Status mit einer durchlassenden Art gilt als ungültige Engine-Antwort.

**Verträge und Hilfsfunktionen (K3, K4, K6–K9, K18, K21–K27, K29, W2, W4–W6, W8, W12, W14, W16).** Mapper und Metadatenaufrufe schreiben alles oder nichts. Zu frühes Logging schlägt fehl, ohne die Transaktion zu beenden. Companion-Phasen brauchen einen gebundenen Vertrag. Die Korrelations-Registry trennt Connector und Host und gibt nie den Eintrag einer neueren Transaktion frei. Speicherbuchhaltung und Event-Sequenz stoppen bei einem Fehler, statt überzulaufen. Direktiveneinträge sind unveränderlich. Kommentare nennen jetzt ungenutzte Felder, geliehene Zeiger und Callback-Regeln.

**Auf `master` bereits durch #578 korrigiert:** S4, S7 und W20.

**Request-Bodys in Apache (H3).** httpd überspringt `ap_discard_request_body()`, wenn die Verbindung gleich schließt, zum Beispiel wenn `Transfer-Encoding` und `Content-Length` zusammen ankommen. Phase 2 war dann beim Beginn der Response noch nicht gelaufen, und der Ausgabefilter schlug geschlossen mit 500 fehl. Der Ausgabefilter liest den restlichen Body jetzt selbst, sodass Phase 2 vor der Response entscheidet. Fehler des HTTP-Eingabefilters gehen an den Leser zurück, statt Phase 2 und Phase 3 innerhalb des Lesens zu starten.

**Apache-Build (H5).** `apxs-wrapper` verwendet `-O2` statt `-O0`. `-O0` schaltete `_FORTIFY_SOURCE` ab und überschrieb die Stufe des installierten httpd.

**Transaktions-ID in NGINX (H8).** Die Ersatz-ID enthält jetzt auch die Startzeit des Requests und die PID des Workers, weil der Verbindungszähler mit dem Master-Prozess neu beginnt.

**Body-Dateien in lighttpd (H7).** Der Mapper öffnet sie mit `O_CLOEXEC`.

**HAProxy-Build (H9, H10, H15, H16).** Deklarationen stehen am Blockanfang, `_GNU_SOURCE` ist einmal definiert, `TEST_ROOT` zeigt standardmäßig auf den gepinnten Framework-Checkout, und die Patch-Prüfung nennt das Release aus dem Versionsvertrag.

**HAProxy-Beispiele.** In drei Beispielkonfigurationen stand `request-body-mode buffered` zwischen `rules-file` und dessen Pfad. HAProxy lehnte sie ab; die Argumente stehen jetzt in der richtigen Reihenfolge.

**Dokumentiert statt geändert (H4, H6, H14).** Der Apache-Filter bleibt vor `mod_headers`, weil Phase 4 hinter `mod_deflate` komprimierte Bodys prüfen würde. Das sichtbare Ergebnis von Phase 4 hängt davon ab, wie lange ein Host eine Response zurückhalten kann; jede README enthält dazu eine Tabelle. Die lighttpd-README nennt, dass eine Redirect-Regel mit 403 blockiert und kein `Location` sendet.

**TODO-Listen.** Die Einträge von Apache und NGINX zu Lizenz, Build-Strategie, Capability-Flags und Filterreihenfolge sind erledigt. Die Apache-Compiler-Anleitung exportiert jetzt `CONNECTOR_REVISION` und `TEST_ROOT`; ohne sie scheitert ihr Materialisierungsschritt. Zwei Statusangaben zur Ablehnung in Phase 4 entsprachen einem älteren Stand und sind korrigiert. Die Listen für HAProxy, lighttpd und die Vorlage enthalten nur Punkte, die einen Host-Lauf brauchen, und bleiben unverändert.

## Geänderte Dateien

- Common-Quellen und -Header in `common/src/`, `common/include/msconnector/` und `common/runtime/`.
- `connectors/apache/src/mod_security3.c`, `connectors/nginx/src/ngx_http_modsecurity_event_uri.h`, `connectors/lighttpd/module/mod_msconnector.c`, `connectors/lighttpd/src/lighttpd_modsecurity_mapper.c`.
- Neue Tests `common/tests/common_contract_test.c` und `common/tests/transaction_lifetime_test.c`, eingetragen in `common/tests/run-unit-tests.sh`.
- `connectors/apache/src/msc_filters.c`, `connectors/apache/src/mod_security3.h`, `connectors/apache/build/apxs-wrapper.in`, `connectors/nginx/src/ngx_http_modsecurity_module.c`.
- `connectors/haproxy/Makefile`, `connectors/haproxy/src/haproxy_modsecurity_binding.c`, `connectors/haproxy/htx-overlay/verify-makefile-patch-context.py` und `examples/haproxy/{all,safe,strict}/haproxy-htx.cfg`.
- Die README jedes Connectors, `connectors/apache/TODO.md`, `connectors/nginx/TODO.md`, `docs/build/compilers/apache.md` und `docs/AI-HANDOFF.md`, jeweils mit deutscher Fassung.
- Dieses Change-Record-Paar.

## Ausgeführte Befehle

Common-Teil, auf seiner Entwicklungsbasis:

| Befehl | Ergebnis |
| --- | --- |
| `common/tests/run-unit-tests.sh` mit `MODE=plain` und `MODE=asan` gegen libModSecurity 3.0.18 | Exit-Code 0 |
| `transaction_lifetime_test` mit ThreadSanitizer | Exit-Code 0, keine Meldung |
| `check-common-helpers.sh` | Exit-Code 0 |
| Prüfskripte des Repositorys für Common, Connectoren und Dokumentation (44 Skripte) | 38 bestehen; 3 schlagen auf der Basisrevision ebenso fehl (Layout generierter Berichte, Go-Versionsvertrag, Timeout-Fixture des Autorisierungsdienstes); 3 sind mangels lokaler Host-Header oder Downloads blockiert |
| Framework-Testmodule, die den Connector-Checkout verwenden (155 Module, 1418 Tests) | 279 fehlgeschlagene Fälle, Basisrevision 277; der Unterschied sind die zwei archivierten Fälle unten |
| Dynamisches Modul für NGINX 1.31.8 und Modul für Apache 2.4.66, gebaut gegen libModSecurity 3.0.18 | Exit-Code 0, keine Projektwarnungen, keine offenen Common-Symbole |

Gesamte Änderung, auf `87d2ba32` mit dem gepinnten Framework `c8a56db5`:

| Befehl | Ergebnis |
| --- | --- |
| `make -k quick-check` mit Python 3.15.3 | Exit-Code 0; der optionale C17-Lint für NGINX ist ohne NGINX-Quellen blockiert |
| `common/tests/run-unit-tests.sh` mit `MODE=plain` und `MODE=asan` gegen libModSecurity 3.0.18 | Exit-Code 0 |
| Builds aller vier Connectoren für httpd 2.4.72, NGINX 1.31.11, HAProxy 3.2.28 mit HTX-Overlay und lighttpd 1.4.85 | Exit-Code 0, keine Warnungen im Projektcode; HAProxy hatte vorher 9 |
| `haproxy -c` für die drei korrigierten Beispielkonfigurationen | gültig; vorher abgelehnt |
| 427 Framework-Testmodule, 4908 Tests, auf der Basisrevision und mit dieser Änderung | 250 Module bestehen auf beiden. Mit der Änderung schlägt ein Modul zusätzlich fehl: die zwei archivierten Apache-Fälle unten. Ein zweiter Unterschied kommt von der virtuellen Umgebung des Checkouts |
| 20 Adapter-Testdateien des Frameworks, auf der Basisrevision und mit dieser Änderung | gleiches Ergebnis in jeder Datei. Eine festgelegte Makefile-Zeile, die diese Änderung zuerst angepasst hatte, ist wiederhergestellt |
| Aktive No-CRS-Gruppe von Apache mit dem gepinnten Framework | Exit-Code 0 |
| Aktive No-CRS-Gruppen von NGINX, HAProxy und lighttpd mit dem gepinnten Framework | Exit-Code 2. Die Hosts beantworten 2 von 2, 10 von 10 und 2 von 2 Fällen wie erwartet; die Evidence-Prüfung des Frameworks weist die Läufe ab, siehe unten |
| `gitleaks` 8.30.1 für die neuen Commits und den Dateibaum | keine Funde |

## Security-Auswirkung

Die Änderung schließt Lücken bei Audit-Events, Eingabeprüfung und Objektlebensdauer. Jede neue Ablehnung schlägt geschlossen fehl. Keine Prüfung, Grenze oder Redaktion wird schwächer, und Diagnosen enthalten keine Request-Daten.

## Runtime-Evidence

Run-private Skripte schickten am 2026-12-23 echte Requests an lokale Host-Prozesse. Geprüft wurden Blockieren in den Phasen 1 bis 4, Redirect, Body-Limit, Chunked-Bodys, `Transfer-Encoding` mit `Content-Length`, ein NUL-Byte im Header, eine lange URI, parallele Requests und HTTP/2, soweit der Build es unterstützt.

| Host | Bestandene Prüfungen |
| --- | --- |
| Apache | 83 von 83 |
| NGINX | 71 von 71 |
| HAProxy | 42 von 42 |
| lighttpd, jeweils in `safe`, `strict` und `off` | 62 von 66; die 4 übrigen betreffen den fehlerhaften Chunk unter den bekannten Einschränkungen |

Auf der Basisrevision beantwortete Apache 12 Anfragen nach statischen Dateien mit beiden Längen-Headern mit 500, und NGINX wiederholte Ersatz-IDs nach einem Neustart. Der lighttpd-Build enthält kein `mod_h2`, daher wurde HTTP/2 dort nicht geprüft. Die Ergebnisse belegen nur die genannten Requests, keine vollständige Host-Matrix. Die Rohdaten liegen im externen Run-Root `master-c-findings-20261223`.

## Bekannte Einschränkungen

**Geändertes Verhalten**

- NGINX und Apache lehnen einen Request oder eine Response mit mehr als 256 Headern ab. Der bisherige Standard war 1024.
- Die Events `client_cancel` und `upstream_disconnect` haben die Stufe `error`, passend zu ihrem veröffentlichten Status.
- Events mit langer URI erscheinen mit `truncated: true`, statt zu fehlen.

- Ersatz-Transaktions-IDs in NGINX sind länger.

**Offen auf den Hosts**

- lighttpd beantwortet einen fehlerhaften späteren Chunk mit 500 statt 400. Der Request wird trotzdem abgelehnt; die Basisrevision verhält sich ebenso.
- Die Ersatz-ID `haproxy-htx-N` in HAProxy wiederholt sich nach einem Neustart weiterhin, weil Framework-Tests von ihrem jetzigen Aufbau abhängen.
- Die Beispielregeln `p1-p4-safe.conf` und `request-only.conf` für NGINX und Apache verwenden `IncludeOptional`, das libModSecurity v3 nicht kennt. Die Korrektur gehört in den Framework-Generator.

**Offen, weil der gepinnte Framework-Vertrag das heutige Verhalten festlegt.** Jeder dieser Punkte braucht zuerst eine Framework-Änderung.

- S1 für NGINX und HAProxy: Framework-Quellprüfungen binden deren Quelltext.
- S3: Ungültige UTF-8-Bytes werden in JSON nicht eigens markiert.
- K1: Der Redirect-Status 399 bleibt erhalten.
- K23: Ein fremder Aufrufer der Registry erhält `CORRELATION_MISMATCH` statt `CORRELATION_MISSING`.
- W1 und W10: Die ungenutzten Definitionen bleiben.
- W19: `body_bytes_inspected` bleibt für Request-Bodys 0; der Vertrag dokumentiert das als unbekannt.
- Zwei archivierte Apache-Fälle erwarten, dass ein Event mit übergroßer URI verworfen wird: `test_oversized_serialization_never_opens_sink` und ein Fehlerfall aus `test_phase4_postcommit_safe_sink_failures_continue_without_second_response`. Sie gehören nicht zur aktiven Auswahl. Der Framework-Pull-Request passt sie an.

**Keine Codeänderung:** W7 beschreibt den Portierungsplan. W13 ist dokumentiert: Kein Connector verwendet die Korrelations-Registry. W17 beschreibt Prüfungen, die als Invarianten bleiben. W18 ist Verhalten von libModSecurity. Die R-Befunde betreffen den Rust-Code.

## Verbleibende Risiken

Draft #564 bearbeitet dieselben TODO-Dateien und muss mit dieser Änderung zusammengeführt werden. Die Lebensdauerregel ist mit einer Mock-Engine und Threads belegt, nicht während eines Server-Reloads.

## Nicht ausgeführte Prüfungen mit Begründung

- HTTP/3 und lange Lasttests: Dafür wurde kein lokaler Build oder Lauf vorbereitet.
- Entfernen von ungenutztem Common-Code und übrigen Resten eingestellter Pfade: Das braucht zuerst eine freigegebene Liste und gehört nicht zu dieser Änderung.
- Die Fuzzing-Skripte für Header und Parser waren nicht Teil des lokalen Laufs.
- `make test-no-crs` besteht nicht für alle vier Hosts. Beide Gründe liegen im Framework. Die Evidence-Prüfung für HAProxy und lighttpd erkennt das ausgewählte Profil nur an einem abweichenden `integration_mode`; beide Werte sind gleich, und diese Änderung passt die Capability-Dateien nicht an. Der NGINX-Harness schaltet das Ereignisprotokoll in dieser Stufe nicht ein, deshalb fehlt die Regel-ID; die Basisrevision liefert bei NGINX dasselbe Ergebnis.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde gegen beide Befundlisten geprüft. Die Änderung wird als Draft-Pull-Request für CI und SonarQube Cloud ausgeliefert.
