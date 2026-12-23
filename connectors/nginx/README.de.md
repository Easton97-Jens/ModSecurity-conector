# NGINX-Connector

Request- und Response-Body-Inspection-Limits und Aktionen gehören ausschließlich libModSecurity: `SecRequestBodyLimit`, `SecRequestBodyNoFilesLimit`, `SecRequestBodyLimitAction`, `SecResponseBodyLimit` und `SecResponseBodyLimitAction` werden in den Engine-Regeln konfiguriert. Der Connector besitzt keine Body-Größenoption, keinen Default oder Fallback, keine kumulative Ablehnung und keine Kürzung des Inspection-Präfixes. Geprüfte Zähler, Pointer-/Dateiprüfungen und begrenzte Arbeitsbuffer oder Transportframes bleiben technische Sicherheitskontrollen.

**Sprache:** [English](README.md) | Deutsch


Status: Adaptereigene Quellmigration

Dieses Verzeichnis enthält den NGINX-Proof-of-Concept-Harness, die adaptereigene
NGINX-Connector-Quelle und Upstream-Attributionsdateien für den
ModSecurity-nginx-Connector. Es wird weiterhin durch reale Smoke-Tests
validiert und erhebt keinen Anspruch auf Produktionssupport.

Jetzt implementiert:

- Dokumentation der beobachteten lokalen NGINX-Connector-Konzepte.
- Adaptereigene Quelle unter `src/`, plus `config` auf Root-Ebene und Metadaten,
  abgeleitet vom ModSecurity-nginx-Basis-Commit
  `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846`.
- Gemeinsam genutzte Direktivennamen-Metadaten von `common/include/msconnector/directives.h`.
- Gemeinsame Options-/Standardmetadaten für die Aktivierung, Fehlerprotokollweiterleitung usw
  Phase-4-Modus von `common/include/msconnector/options.h`.
- `modsecurity_use_error_log off` unterdrückt auch native libModSecurity-
  Callback-Meldungen im NGINX-Fehlerlog; WAF-Auswertung und Event-JSONL-Ausgabe
  bleiben getrennte Funktionen.
- Ausgewählte Quelländerungen von ModSecurity-nginx PR #377
  (https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/377) angewendet auf
  Adaptereigene Quelle für die Handhabung von Phase 4/späten Interventionen.
- Ein connector-spezifischer Laufzeitkabelbaum unter `harness/`.
- Gemeinsamer YAML-Fallverbrauch über `modules/ModSecurity-test-Framework/tests/runners/case_cli.py`.
- Von der Quelle abgeleitete, gemeinsam genutzte, importierte Fälle für den Roh-JSON-Körperabgleich, einfach
  mehrteiliger Textfeldabgleich und Antworttext-Passthrough.

Nicht implementiert:

- Keine umfassende Umschreibung des NGINX-Moduls über die kontrollierte, adaptereigene Migration hinaus.
- Keine vollständige NGINX-Regressionssuite.
- Es wird keine breite Runtime-Promotion behauptet. Ein ausgewählter nativer
  H1-Phase-4-Out-of-Scope-Fall ohne CRS und ohne MRTS bestand in der
  fokussierten Task-Evidence; dieses Ergebnis belegt weder den kanonischen
  Lifecycle noch eine vollständige Matrix oder Transport-Coverage.
- Es wird kein Anspruch auf eine vollständige Response-Body-Promotion erhoben. Phase 4 / RESPONSE_BODY bleibt bestehen
  nicht gefördert; Die Strict-Mode-Verkabelung auf Quellenebene ist keine kanonische Laufzeit
  Beweise.
- Dieses Source-/Provenance-Update behauptet kein HTTP/2-, HTTP/3-, Remote-
  Rule-, Helgrind- oder kanonisches Memcheck-Ergebnis. Das erhaltene direkte
  H1-Memcheck-Artifact nach der Suppression ist Pre-Hardening-, nicht
  kanonische historische Evidence und kein finaler Nachweis für den aktuellen
  Connector oder Harness.

## Verhalten bei Redirects, Audit-Abschluss und Response-Ereignissen

Native Transaktionen gehören dem erzeugenden Request, seiner Konfiguration und
seinem Pool. Gewöhnliche interne Redirects verwenden eine gesunde Transaktion
nur bei gleichen wirksamen Regeln und Connector-Einstellungen wieder. Eine
Location mit lokalen Regeln oder anderen Einstellungen erhält eine eigene
Transaktion; `modsecurity off` deaktiviert die Prüfung am Ziel. Jede erzeugte
Transaktion besitzt genau einen nativen Audit-Versuch vor dem Cleanup, auch wenn
ein späterer Redirect ihren Kontext verdeckt. Ein versuchter Audit-Write wird
nach einem nativen Fehler weder wiederholt noch als erfolgreich bezeichnet.

Ein WAF-Block in einer Request-Phase erfasst Ziel und Status des konfigurierten
lokalen `error_page`. Nur der passende interne Fehlerseitenablauf darf die
blockierte Transaktion verwenden, ohne den erhaltenen auslösenden Header erneut
zu prüfen. Ein allgemeiner interner Redirect oder das Flag `error_page` erteilt
keine Ausnahme. Die ursprüngliche native Audit-Transaktion behält ihren
Blockstatus, auch wenn die konfigurierte Seite den Client-Status ändert.

Nach dem Response-Commit liefert `safe` bei einer späten Phase-4-Regelintervention
die Antwort mit unverändertem sichtbarem Status weiter. Fehler ausschließlich
bei optionaler Event-Serialisierung, Event-Metadaten-Allokation, Write oder
Short-Write werden diagnostiziert, ohne einen Transaktionsfehler festzuschreiben
oder das Connection-Error-Flag zu setzen. Reine Append-/Abschlussbeobachtungen
sind ebenfalls nur warnend. `strict` bricht bei einer späten Regelintervention
auch bei ausgefallenem Event-Sink ab. Engine-Verarbeitung, Body-Puffer-Allokation,
Dateilesen, ungültige Eingaben und native Limitfehler bleiben terminal; kein
Modus sendet nach dem Commit eine zweite HTTP-Antwort.

Response-Beobachtungszähler einschließlich des gemeinsamen Response-Byte-Vertrags
verwenden bei `UINT64_MAX` sättigende `uint64_t`-Arithmetik. Sie beschreiben die
an die Engine übergebenen Bytes; behaltene Bytes werden separat ausgewiesen.
Sättigung erzeugt kein Prüf- oder Auslieferungslimit. Request-Limits und
Host-Puffer-/Dateiprüfungen bleiben unabhängig. Dateidaten werden in begrenzten
Chunks verarbeitet, ohne die gesamte Dateilänge auf `size_t` zu verengen.

Nach einer ersetzten Antwort werden ursprüngliche Body-Puffer verbraucht. Nur
separate Steuerpuffer geben Flush/Sync und den zum Request passenden Abschluss
weiter; ursprüngliche leere Datenlinks werden nicht weitergereicht. Wiederholte
Callbacks senden den Abschluss nicht doppelt. NULL-Callbacks leeren ausstehende
nachgelagerte Ausgabe; ein leerer Replacement-Callback ohne gepufferte Arbeit
kehrt folgenlos zurück.

Natives Response-Limit-`Reject` wird an der validierten Append-Grenze vor der
EOS-Regelauswertung anhand der disruptiven 403 ohne Regel-ID erkannt. Englische
Logprosa ist dafür unerheblich. Unerwartete Append-Interventionen und echte
Enginefehler bleiben Fehler. `ProcessPartial` bleibt nichtfatal.

Doppelte `modsecurity_phase4_mode`-Direktiven im selben Kontext werden abgewiesen.
Untergeordnete Kontexte dürfen `off`, `safe` oder `strict` erben oder überschreiben.

Regel-IDs stammen ausschließlich aus dem vollständigen geordneten
libModSecurity-Metadatensatz einschließlich Hex-Escapes und optionalem
Error-Log-Tail. Fehlende, fehlerhafte oder mehrdeutige Datensätze lassen die ID
unbekannt; freier Match-Text liefert keine Ersatz-ID. Benötigt eine Entscheidung
Korrelation, führt eine unbekannte ID zum geschlossenen Fehlerpfad. Der
unterstützte C-Callback liefert Text; neuere Listen geloggter Regel-IDs ordnen
diese keiner verursachenden disruptiven Regel zu und dienen nicht zum Raten.

Gezielte kompilierte Tests und native Host-Beobachtungen werden getrennt in
[CR-20261114-nginx-fzipi-review (historisch)](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/change-records/CR-20261114-nginx-fzipi-review.de.md)
erfasst. Sie stufen weder andere Protokolle noch die historische Gesamtmatrix hoch.

## HTTP/3-Authority und inspizierter Host

Der Adapter behandelt [Upstream-Issue #401](https://github.com/owasp-modsecurity/ModSecurity-nginx/issues/401),
indem er die empfangene HTTP/3-`:authority` als Inspection-only-`Host`
bereitstellt, wenn NGINX keinen expliziten Host liefert. Request-Mapper,
Hostname, native P1-Eingabe und Header-Metriken verwenden denselben Wert;
ein expliziter Host hat immer Vorrang, einschließlich eines leeren Hosts,
der weiterhin der Validierung unterliegt. Ursprünglicher Port und geklammerte
IPv6-Authority bleiben erhalten. Weder ein konfigurierter `server_name` noch
ein normalisierter Routing-Hostname werden eingesetzt; die NGINX-Headerliste
wird nicht verändert. HTTP/1.x behält sein bisheriges Verhalten;
H3-Metadaten sind `3.0`.

Status: `implemented_not_runtime_verified`. Die Aktualisierung vom
2026-10-24 stellt Tests, Builds und H3-Verkehr auf Benutzerwunsch zurück;
kein H1-/H2-/H3-Laufzeiterfolg wird behauptet. Siehe den
[Protokoll-Workstream](../../docs/protocol-parity.de.md).

## Selektive Upstream-Sicherheitsaufnahme

Der adapter-eigene Source behält die Upstream-Basis
`9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846` und das frühere lokale
Phase-4-Overlay aus PR #377 `3d72b004ff27a78ea19c6b945870e2cae62a97ac`.
Die aktuelle selektive Aufnahme ist pro Datei in [der Ursprungsübersicht](ORIGIN.de.md)
und in [`SOURCE_MAP.json`](SOURCE_MAP.json) aufgezeichnet:

- [PR #384](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/384)
  bei `65de4cd8739209f22d924d85548bd012a4d94607` unterscheidet finales
  Body-Processing von partieller Aufnahme. Fehler bei finalem
  `msc_process_request_body()`/`msc_process_response_body()` sind fail-closed,
  während `msc_append_request_body()`, `msc_request_body_from_file()` und
  `msc_append_response_body()` nicht fatales `ProcessPartial` beibehalten,
  weil dieses Rückgabesignal eine Engine-seitige Limitbehandlung bezeichnen
  kann. Engine-Interventionen behalten ihre native Bedeutung; der Connector
  übergibt vollständige Response-Chunks ohne zweites Inspection-Budget.
- [PR #385](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/385)
  bei `471a2a54843bb8f560758a7e75b146db2243ab29` liefert ausgewählte
  Response-Header- und Pre-Commit-Redirect-Replacement-Behandlung. Eine
  task-lokale Erweiterung erfordert connector-eigene `Location`-Provenance,
  bevor sie Phase-3-Output als Response-Replacement behandelt, weist Redirect-
  URL-CR/LF vor der Installation zurück und unterdrückt fiktive synthetische
  `Connection`-/`Keep-Alive`-Felder bei nativem HTTP/3 ebenso wie bei HTTP/2;
  diese Source-Level-Änderungen sind kein HTTP/2- oder HTTP/3-Runtime-Nachweis.
- [PR #386](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/386)
  bei `a7fd4fcc18dc442b1b093d253f457b9317b7f588` liefert ausgewählte wertfreie
  Header-Registration-Warnings, Empty-Address-Guards und terminales
  Body-Filter-Forwarding.
- [PR #387](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/387)
  bei `4c1f0362ca0f25ef216ce59cad5fa6c9703c1438` prägt den Parent-eigenen
  opt-in bounded native soak (`make soak-nginx`) und die H1-Memcheck-Diagnose
  (`make memcheck-nginx`) über den vorhandenen Harness. Beide bleiben außerhalb
  von Default-Smoke/Test/CI und schreiben begrenzte payload-freie Summaries.
  Der source-gesteuerte Soak-Selektor lässt zwischen einer und acht eindeutige
  IDs aus seinem expliziten kanonischen Katalog zu und weist leere,
  doppelte oder außerhalb des Katalogs liegende Selektionen vor der
  Case-Discovery ab. Upstream-Dockerfiles,
  Workflows, Valgrind-/Helgrind-Konfiguration und Tooling werden
  nicht importiert. Das erhaltene direkte H1-Artifact nach der Suppression
  unten ist Pre-Hardening und nicht kanonisch; es wird kein kanonisches
  Memcheck-, Helgrind- oder Soak-Ergebnis behauptet.
- [PR #410](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/410)
  (Upstream-master-Merge `8de0e0ec5b786d9a6f2d23133f63eced730b2f7d`) macht
  Interventionen der Request-Phasen unter `satisfy any` endgültig. Der
  Access-Phase-Checker von NGINX würde ein 401, 403 oder 407 des Connectors
  sonst nur als eine Stimme werten und die Anfrage ausliefern, wenn `allow`,
  `auth_basic` oder `auth_request` den Client zulässt. Unter `satisfy all`
  wird der Status weiterhin zurückgegeben, sodass `auth_delay` für ein 401
  aus einer Regel greift. Der Connector meldet dem Checker nie `NGX_OK` und
  kann damit auch keinen Zugriff gewähren.
- [PR #411](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/411)
  (Merge `69ebc9d0b5b0928b3abc23fe230858e620cea93d`) steuert nur die
  defensive Kontextprüfung im Request-Body-Post-Handler bei; die übrigen
  Änderungen waren bereits vorhanden.
- Offener [PR #421](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/421)
  bei `34e21211287b00e885b73c3fcb70ddbba91079cc`: Auf HTTP/1.x sehen die
  Regeln das `Transfer-Encoding`, `Connection` und bei Trailern das fehlende
  `Content-Length`, das der spätere Chunked-Filter von NGINX erzeugt.
- Offener [PR #423](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/423)
  bei `44522ef29ac7489f8074f9c46f01e70cbc5376ef`: Mit `absolute_redirect on`
  (NGINX-Standard) enthält `RESPONSE_HEADERS:Location` die absolute URL, die
  Clients erhalten, statt des relativen Werts. Eine Regel gegen einen
  relativen Pfad, etwa `@beginsWith /admin`, muss angepasst werden.

Die Aufnahme vom 2026-11-28 wurde mit run-privaten Vorher/Nachher-Prüfungen
für H1 und H2/TLS verifiziert; HTTP/3 wurde nicht ausgeführt. Siehe
[CR-20261128-nginx-upstream-access-and-response-headers](../../reports/audits/change-records/CR-20261128-nginx-upstream-access-and-response-headers.de.md).

Die Aufnahme ändert nicht das dokumentierte Phase-4-Result-Modell: Ein Safe
Late Result ist `log_only` mit unverändertem sichtbarem Status, während ein
Strict Late Result nach Commit `abort_connection` statt einer erfundenen
zweiten Response ist.

Die MIME-Auswahl und WAF-Inspection-Limits für den Response-Body liegen bei
libModSecurity und werden über `SecResponseBodyMimeType`,
`SecResponseBodyMimeTypesClear`, `SecResponseBodyLimit` und
`SecResponseBodyLimitAction` gesteuert. Der NGINX-Connector besitzt weder
eine zusätzliche MIME-Allowlist noch ein modusspezifisches kumuliertes
Inspection-Budget. Response-Buffer werden in jedem Phase-4-Modus inkrementell
an die Engine übergeben; die Engine-Policy bleibt maßgeblich.

Das lockert #384 nicht: Finales `msc_process_response_body()`-Processing bleibt
bei einem Ergebnis ungleich `1` fail-closed, während Append-/From-File-
`ProcessPartial`-Handling für akzeptierte Engine-Chunks absichtlich nicht fatal
bleibt. Die Direktive `modsecurity_phase4_body_limit` ist entfernt; kein Modus
erzeugt ein konfigurierbares kumuliertes Inspection-Limit des Connectors.
Geprüfte Bytezähler, Integer-Überlaufprüfungen
und begrenzte Datei-Reads bleiben aktiv.

### Historische Beobachtungen vor der Migration

Die folgenden Beobachtungen stammen aus der Zeit vor dem Entfernen des
Connector-MIME-Filters und validieren nicht den aktuellen Quelltext. Der
damalige strikte isolierte Rebuild sowie C17, C23 und c2y bestanden; die
materialisierte Build-Source-SHA entsprach dem Task-Filter. Der ausgewählte
native H1-Out-of-Scope-Fall ohne CRS und ohne MRTS bestand. Parent-Safe-/Strict-
Ergebnisse wurden als `log_only` bei unverändertem sichtbarem Status
beziehungsweise `abort_connection` nach Commit beobachtet. Der damalige
ausgewählte Runner endete jedoch wegen read-only-Framework-Fixture-
Widersprüchen nichtnull (`FND-FRAMEWORK-0058`, `blocked`/`out_of_scope`).
Damals erwartete Safe den Modus als Reason, während Strict zugleich einen
stabilen `403`/eine obsolete Action trotz Connection-Abort erwartete. Es wird
keine Framework-Änderung behauptet. Diese historischen Beobachtungen belegen
weder das Laufzeitverhalten des aktuellen Quelltexts noch H2/H3, Remote-Rule,
Soak, einen cleanen kanonischen Memcheck oder Delivery.

### Parent-Response- und Harness-Härtung

Die aktuelle Parent-only-Phase-3-Härtung behandelt eine Response nur dann als
ersetzt, wenn `intervention_redirect_location_installed` festhält, dass der
Connector-Redirect-Helper sein eigenes `Location` installiert hat. Ein bereits
vorhandenes Upstream-`Location` bei einer Status-only-Intervention reicht nicht
aus und verwendet stattdessen die NGINX-Finalisierung. Eine Redirect-URL mit
CR oder LF schlägt mit `NGX_HTTP_INTERNAL_SERVER_ERROR` fail-closed fehl, bevor ein
Buffer alloziert oder `Location` installiert wird; konfigurierte Backend-Error-Pages werden für diesen technischen Fehler nicht verwendet.

Der direkte Harness erfordert eine Root-Ausführung und schlägt fail-closed
fehl, sofern root `NGINX_WORKER_USER` nicht als separates lokales Konto lösen
und verifizieren sowie dessen Gruppe auflösen kann. Er rendert
`user <resolved-user> <resolved-group>;` explizit in der generierten
NGINX-Konfiguration. Er trennt root-eigenes privates Runtime-Material,
Harness-Logs einschließlich `NGINX_PHASE4_LOG_FILE` und
`NGINX_MEMCHECK_EVIDENCE_DIR` von den einzigen worker-eigenen Pfaden:
`NGINX_WORKER_STATE_ROOT` sowie den Access-/Error-/Audit-Leaves von
`NGINX_SERVER_LOG_ROOT`. Überlappende Pfade oder Worker-Sichtbarkeit privater
Ausgabe blockieren den Harness. `NGINX_MEMCHECK_EVIDENCE_DIR` liegt privat
unter `LOG_DIR/memcheck-evidence/<case>`; nur die getrennten `worker-state`-
und `server-logs`-Bäume liegen unter dem Worker-traversierbaren Harness-Root.
Die unten beschriebene Opt-in-Docroot-Projektion ist eine getrennte root-eigene
statische Grenze, kein weiterer worker-eigener Harness-Output.

Der Memcheck-Summarizer behandelt Evidence nur als vertrauenswürdig, wenn ihr
Root und Parent effektive-UID-eigene echte Verzeichnisse sind, die nicht für
Gruppe oder Andere beschreibbar sind, jeder Metadata-/Log-/Output-Pfad ein
direktes Kind ist und jede Eingabe eine private Regular-Datei mit einem Link
ist, die mit No-Follow-Schutz geöffnet und beim Lesen auf Ersetzung geprüft
wird. Unsichere Evidence wird abgelehnt oder als unvollständig markiert,
anstatt zu einem cleanen Ergebnis promotet zu werden.

Der erhaltene Beleg
`$RUN/evidence/direct-nginx-h1-memcheck-evidence-remediation-20260801.md`
(SHA-256
`37f01fe3d1851d43ae21d2b705b02bf01f204ff5cb19b41354e5b801a4b158a8`)
zeichnet `passed_noncanonical_diagnostic` für einen begrenzten dreisekündigen
`allow_without_marker`-No-CRS-H1-Fall unter bewusster `umask 022` auf. Der
Root-Lauf verwendete den separaten verifizierten Worker `nobody`, hielt den
privaten Output-Root im Modus `0700` und Worker-State-/Server-Log-Leaves im
Modus `0700` und Eigentum von `nobody:nogroup`; der Summarizer akzeptierte zwei
private Valgrind-Eingaben und schrieb seine Role-, Lifecycle-, JSON- und Text-
Outputs im Modus `0600`. Seine 28 Requests hatten keine Request- oder Worker-
Summary-Fehler, und die cleane vollständige Summary hatte null Fehler sowie
null definitiv oder indirekt verlorene Bytes.

Dies ist direkte Runtime-Evidence für die remediierte Harness-/Evidence-Grenze,
nicht für das aktuelle C-Redirect-Verhalten: Der Beleg nutzt das erhaltene
SHA-verifizierte NGINX-`1.31.2`-`pre-current-C`-Diagnose-Artifact. Ein
separater frischer C-Source-Build validierte den vorherigen C-Code, aber dieser
Beleg führt diesen Code nicht aus. Der exakte finale Security-Scan und finale
PR-Head-CI/Sonar-Evidence bleiben ausstehend.

### Parent-NGINX-Harness-Output-Path-Authority

`FND-PARENT-0084` ist `validated`; seine Parent-Task-Remediation ist
`in_progress`. Vor jedem root-Harness-`mkdir`, Installieren, `chown`, `chmod`,
`rm` oder jeder Output-Redirection müssen alle generischen/privaten Bootstrap-,
Parent-Multi-Case- und Work-/Output-Roots pro Case als strikte Nachkommen von
`VERIFIED_RUN_ROOT` validieren. Dasselbe Authority-Gate beschränkt
konfigurierbare Diagnostic-, Worker-Preflight-, Protocol-Artifact-, Lifecycle-
Evidence- sowie Curl-Response-/Error-Output-Pfade. `/dev/null` ist nur als
interner Bounded-Soak-Sink des Harness erlaubt.

Die einzige bewusst enge Ausnahme ist Opt-in `NGINX_DOCROOT_PROJECTION=1`.
Sein `NGINX_DOCROOT_PROJECTION_PARENT` ist ein expliziter externer Parent, den
ein vertrauenswürdiger Lifecycle-/Operator-Caller außerhalb der privaten
Runtime-Roots übergibt: Er muss bereits existieren, root-eigen, symlink-frei,
für Gruppe oder Andere weder beschreibbar noch lesbar und in einer
`0711`-sicheren Form für den Worker traversierbar sein; auch seine Ancestors
müssen traversierbar sein. Der Harness validiert diese strukturellen
Eigenschaften, schlägt aber kein Lifecycle-Manifest für die beiden
Projection-Werte nach und erzwingt keine Manifest-Registrierung.
`NGINX_DOCROOT_PROJECTION_ROOT` muss das exakte frische direkte statische Kind
sein. Der Projection-Helper validiert den Parent und erzeugt nur dieses Kind,
kopiert die allowlisteten statischen Dateien und macht das Kind für den Worker
traversierbar; das generische Harness-Ownership-/Mode-Setup führt auf dem
externen Parent niemals `chown` oder `chmod` aus. Kein generischer Harness-
Output ist dort autorisiert.

Der erhaltene Beleg
`$RUN/evidence/nginx-harness-path-authority-remediation-20260801.md`
(SHA-256
`e1b09454d3dc823b78d83bdae960d431951b432cad57aa05df4434a8bd905c7b`)
zeichnet einen realen Parent-Multi-Case-(`RUN_ONE_CASE=0`)-Negativtest mit
`LOG_DIR=/etc` auf: Der Harness endete vor der normalen Runtime-Assertion mit
`77`, und `/etc` blieb im Modus `0755`, Eigentümer/Gruppe `0:0`, ohne erzeugten
System-Output, NGINX-Prozess oder Listener.

Dieser Beleg beweist nur Output-Path-Authority. Das konfigurierbare `PYTHON`-
und `PATH`-Launch-Modell bleibt eine vertrauenswürdige Operator-/CI-Annahme
außerhalb dieses Findings. Die kanonische Runtime bleibt blockiert, und der
frische C-Build validiert vorherigen C-Code statt dieses Shell-Harness-
Controls; der erhaltene Generic-Path-Beleg promoviert die neue Projection-
Ausnahme nicht zu kanonischer Runtime-Evidence. Beides ersetzt weder den
finalen Security-Scan noch PR-Head-Evidence.

### Erhaltene Pre-Hardening-H1-Memcheck-Diagnose

Der initiale direkte H1-Valgrind-Lauf beobachtete eine 8-Byte-
`definitely-lost`-Allocation auf dem NGINX-Core-Worker-Exit-Pfad. Das ist kein
Connector- oder ModSecurity-Sicherheitsfehler. Der exakt generierte Stack wurde
gegen ein unabhängig SHA-verifiziertes offizielles `nginx-1.31.2`-Archiv
geprüft (beobachtetes SHA-256-Präfix/-Suffix `af2a957...473c`).

Das erhaltene Pre-Hardening-direkte-H1-O7-Artifact nach der Suppression
`direct-nginx-h1-memcheck-suppressed-20260801T234500Z-c8d9e0f1` zeichnete nur
innerhalb seiner damaligen begrenzten Diagnosegrenze ein cleanes Ergebnis auf:
`status=clean`, `complete=1`, `errors_detected=0`, `error_count=0`,
`definitely_lost_bytes=0`, `indirectly_lost_bytes=0`,
`possibly_lost_bytes=28160` und `still_reachable_bytes=329918`. Der
ausgewählte Connector-geladene gutartige Fall zeichnete `48` abgeschlossene
Requests mit `request_failures=0`, `worker_summary_failures=0` und
`server_alive=1` auf. Der isolierte Lifecycle zeichnete
`shutdown=graceful`, `wait=exited`, `wrapper_exit_code=0` und
`containment=isolated` auf; es blieben kein NGINX- oder Valgrind-Prozess,
keine `nginx.pid` und keine Testport-Bindung zurück. Diese historischen Werte
bleiben nur zur Provenance erhalten und sind nach der aktuellen Root-/Worker-
und Evidence-Trust-Härtung kein finaler Nachweis.

Die source-controlled lokale Datei
[`harness/valgrind-nginx-core-1.31.2.supp`](../../modules/ModSecurity-test-Framework/connector_suite/adapters/nginx/harness/valgrind-nginx-core-1.31.2.supp)
wird nicht aus Upstream kopiert. Sie matcht nur einen definiten
`Memcheck:Leak` auf `malloc -> ngx_alloc -> ngx_set_environment ->
ngx_worker_process_init -> ngx_worker_process_cycle -> ngx_spawn_process ->
ngx_start_worker_processes -> ngx_master_process_cycle -> main`. Das Artifact
zeichnet `suppressed: 1 from 1` auf. Mögliche Verluste bleiben in der payload-
freien Summary sichtbar, statt unterdrückt zu werden. Ein veränderter Stack,
eine Connector-/libmodsecurity-Diagnose oder eine Invalid-Access-Diagnose matcht
nicht und bleibt fehlschlagend.

Die source-controlled Suppression wird nur im opt-in-Modus `NGINX_MEMCHECK=1`
verwendet, nachdem die Distinct-Worker-Prüfung bei Root-Ausführung und alle
drei Binary-/Archive-Identitätsgates bestanden sind: Das ausgewählte
`NGINX_BINARY` entspricht `$NGINX_PREFIX/sbin/nginx`; die `nginx -v`-Ausgabe
lautet exakt `nginx version: nginx/1.31.2`; und
`$NGINX_BUILD_DIR/verified-archives/nginx-1.31.2.tar.gz` hat die
source-controlled SHA-256
`af2a957c41da636ddc4f883e4523c6d140b4784dbce42000c364ae5092aa473c`.
Außerhalb des Memcheck-Modus behalten normale Harness-Aufrufe das bestehende
vom Aufrufer gewählte `NGINX_BINARY`-Override-Verhalten bei.

Diese erhaltene Diagnose bleibt Pre-Hardening und nicht kanonisch, solange
kanonisches Provisioning/Lifecycle-Containment und die Worker-sichtbare
Docroot-Projektion in Arbeit sind. Sie belegt keinen Erfolg für
`runtime-smoke-nginx`, H2/H3, Remote-CI, SonarQube, Pull Request oder Delivery.
Der separate erhaltene Remediation-Beleg oben deckt nur die Harness-/Evidence-
Grenze mit einem `pre-current-C`-Artifact ab. Ein separater frischer C-Build
validierte vorherigen C-Code, aber keiner der Belege ersetzt den exakten finalen
Security-Scan oder die finale PR-Head-CI/Sonar-Evidence.

## Unterstützte Anweisungen

Der adaptereigene NGINX-Connector registriert derzeit Folgendes:

- `modsecurity on|off`
- `modsecurity_rules`
- `modsecurity_rules_file`
- `modsecurity_rules_remote` (abgelehnt: Remote-Regelladen ist durch die gemeinsame Sicherheitsrichtlinie deaktiviert)
- `modsecurity_transaction_id`
- `modsecurity_use_error_log on|off`
- `modsecurity_engine_call_budget_ms <milliseconds>` (NGINX-spezifisches weiches
  Budget ausgewählter Aufrufe; dezimale Ganzzahl, geerbter Standard `0` deaktiviert die Messung)
- `modsecurity_phase4_mode off|safe|strict`
- `modsecurity_phase4_log <path>` (nativer P4-JSONL-Sink; der dem Connector
  gehörende Deskriptor wird über den Common-No-Follow-Helper geöffnet und
  verlangt ein sicheres Elternverzeichnis, ein reguläres Blatt, geeignete
  Eigentümer und den privaten Modus `0600`)

### Native URI-Metadaten, vertrauenswürdige Event-Provenienz und weiches Budget ausgewählter Aufrufe

Der geprüfte native Quellstand begrenzt die Event-URI auf einen 256-Byte-Puffer
einschließlich abschließendem NUL und höchstens 255 Bytes nach JSON-Escaping.
Querys werden durch `?<redacted>` ersetzt; dieser 11-Byte-Marker bleibt bei
langen oder stark escapten Präfixen erhalten (höchstens 244 Präfixbytes bei einer
langen ASCII-URI mit Query). Redaktions- und Trunkierungsflags beschreiben die
Projektion. Andere Common-Felder behalten die strikte Validierung. Der feste
JSONL-Schreibpuffer bleibt 4096 Bytes groß; dies ist weder eine konfigurierbare
Eventgrößen-Direktive noch eine Erlaubnis für Payload-Logging.

Die physische Eventidentität kann ausschließlich über die vom Administrator
kontrollierte Prozessumgebung geliefert werden.
`MSCONNECTOR_NGINX_EVENT_RUN_ID` und
`MSCONNECTOR_NGINX_EVENT_TRANSPORT_CASE_ID` sind nur gemeinsam optional;
NGINX muss beide im Main-Kontext erhalten:

```nginx
env MSCONNECTOR_NGINX_EVENT_RUN_ID;
env MSCONNECTOR_NGINX_EVENT_TRANSPORT_CASE_ID;
```

Jeder Wert
besteht aus 1–128 ASCII-Zeichen aus `[A-Za-z0-9_.:-]`. Ein vollständig
fehlendes Paar lässt die bisherige Eventausgabe unverändert, während ein
unvollständiges oder ungültiges Paar den betreffenden Event-Write abweist. Das
Modul liest diese Werte niemals aus HTTP-Headern. Bei aktiver Provenienz ergänzt
der Writer außerdem `connection_id` aus der tatsächlichen NGINX-
Verbindungsnummer und setzt `connection_reused` nach dem ersten Request dieser
Verbindung. Diese Werte identifizieren einen vom Administrator festgelegten
Host-/Kampagnenprozess; eine andere Case-ID auf derselben Keepalive-Verbindung
erfordert einen getrennten NGINX-Prozesslauf.
Ungültige Provenienz erhält die bestehende Semantik der Aufrufstelle: Der
Request-Metadaten-Writer protokolliert eine Warnung und meldet keinen
erfolgreichen Write, während der für P3/P4 relevante Writer `NGX_ERROR`
zurückgibt.

`modsecurity_engine_call_budget_ms` akzeptiert dezimale Millisekunden in `http`,
`server` und `location`. Kinder erben den Elternwert; Standard `0` deaktiviert
die Messung. Duplikate im selben Kontext, negative Werte, Einheitensuffixe und
Überlauf sind ungültig. Nur `msc_process_request_headers()`,
`msc_process_request_body()`, `msc_process_response_headers()` und
`msc_process_response_body()` werden einzeln mit `CLOCK_MONOTONIC` gemessen.
Eine Dauer strikt größer als das Budget wird nach Rückkehr des synchronen
Aufrufs geprüft. Ein blockierter oder hängender Engine-Aufruf kann nicht
unterbrochen werden; dies ist weder eine harte Deadline noch ein
transaktionsweites Budget.

Verbindungsverarbeitung, URI-Verarbeitung, Body-Append, Logging, Header-Add-APIs,
Interventions-APIs, Cleanup und Getter werden **nicht gemessen**. Common beendet
eine Phase nur bei tatsächlichem nativem Ergebnis exakt `1` und akzeptiertem
Budget. Langsame ungültige Ergebnisse wie `0` oder `2` bleiben ungültige
Engine-Antworten und sind kein positiver Timeout-Nachweis. Common-Transaktions-
Cleanup erfolgt vor dem nativen void-Aufruf `msc_transaction_cleanup()`;
ein HTTP-Status allein beweist weder Cleanup noch die Rückkehr dieses Aufrufs.

Dies sind Quellverträge, kein neuer nativer Laufzeit-Pass. Das All-Required-
Tracking behält 97 RequiredIDs mit 45 offenen Einträgen; das neue Source/Build/
Runtime-Tupel ist `NOT_RUN`. Frühere Fallevidenz beweist dieses Tupel nicht.

`modsecurity_phase4_mode` hat den Standardwert `off`. `minimal` wird nicht
mehr akzeptiert. Die entfernte Direktive `modsecurity_phase4_content_types_file`
muss aus bestehenden NGINX-Konfigurationen entfernt werden; die MIME-Auswahl
wird stattdessen in libModSecurity konfiguriert.

| Phase-4-Modus | Connector-WAF-Body-Budget | Behandlung später Interventionen |
| --- | --- | --- |
| `off` (Standard) | Keines | Positive native Ergebnisse werden zurückgegeben; negative Ergebnisse verwenden wie vor PR #377 die NGINX-Fehlerfinalisierung mit `500`. |
| `safe` | Keines | `log_only` nach Response-Commit; der sichtbare Status bleibt unverändert. |
| `strict` | Keines | `abort_connection` nach Response-Commit; keine erfundene zweite Response. |

`off` deaktiviert weder ModSecurity noch dessen konfigurierte Phase-4-Inspection.
`SecResponseBodyAccess`, `SecResponseBodyMimeType`, `SecResponseBodyMimeTypesClear`
und die eigenen Body-Limit-Einstellungen der Bibliothek gelten weiterhin.
Damit wird nicht behauptet, dass sämtliche Fehlerpfade mit einem früheren
Upstream-Release identisch sind.

Der synchronisierte native First-Byte-Beweis des Parents wählt ausdrücklich
`NGINX_SYNCHRONIZED_PHASE4_MODE=safe` und den bestehenden nativen Phase-4-Log-Scope
`server_with_location_override`. Der Harness bewahrt diese literale
Caller-Policy über das Laden der portablen Case-Umgebung hinweg und wendet
sie ausschließlich bei `MSCONNECTOR_FULL_LIFECYCLE_SYNC=1` an. Fehlende,
`off`-, `strict`- oder ungültige synchronisierte Policy-Werte werden vor dem
NGINX-Start abgewiesen; ein synchronisierter Override außerhalb dieser Route
wird ebenfalls abgewiesen. Normale direkte Smoke-Defaults und Case-eigene
Modi bleiben unverändert. Ein vollständiger Test-Payload allein bedeutet
keinen Erfolg: Der Beweis verlangt weiterhin curl-Exit `0`, HTTP `200` und
tatsächliche native Phase-4-Evidence. Regel `1100301` bleibt disruptiv; die
späte Safe-Behandlung erhält die bereits committete Response, nicht eine
geänderte Regel oder eine Ausnahme für Transportfehler.

Die NGINX-No-CRS-Lifecycle-Stage des Parents wählt
`NGINX_PHASE4_LOG_SCOPE=location_if_missing`. Nach der Materialisierung jedes
Cases ergänzt der Harness genau eine `modsecurity_phase4_log`-Direktive im
Location-Kontext für dessen private `LOG_DIR/phase4.log`, falls das erzeugte
Location-Include keine solche Direktive enthält. Connector-spezifische
Phase-4-Fixtures behalten ihre eigene Direktive; die direkten Harness-Defaults
und der separate First-Byte-Pfad bleiben unverändert. Der Direktivenname
beschränkt den Sink nicht auf Phase 4: native Request- und Response-Phase-
Events nutzen denselben Deskriptor.

`modsecurity_phase4_body_limit` ist entfernt und wird nicht stillschweigend
ignoriert. Aus bestehenden Konfigurationen entfernen; auch ein früher gültiger
Wert ist eine unbekannte Direktive. Es gibt kein Ersatz-Limit als konfigurierbare
kumulierte Phase-4-Grenze des Connectors. Für die
ModSecurity-Inspection-Policy sind `SecResponseBodyLimit` und
`SecResponseBodyLimitAction` zu verwenden. Integer-Überlaufprüfungen,
Dateimetadaten-/Read-Prüfungen und der wiederverwendete 32768-Byte-
Dateilesepuffer bleiben aktiv. Eine fehlende Laufzeitkonfiguration führt
weiterhin zu `NGX_ERROR`.

Native NGINX-Phase-4-Event-Dateien sind nur über den beim Konfigurationsladen
erzeugten, dem Connector gehörenden Deskriptor verfügbar. Die generische
`cycle->open_files`-Registrierung wird nicht verwendet: unsichere Symlink- oder
nicht reguläre Ziele, unsichere Eltern/Eigentümer und unsichere Modi schlagen
fail-closed fehl. Ein normales Konfigurations-Reload öffnet für den neuen Zyklus
einen sicheren Deskriptor und ist der unterstützte Rotationsweg. Das generische
NGINX-`USR1`-Erneutöffnen wird für Rotation bewusst nicht unterstützt, weil es
diesen No-Follow-Vertrag nicht erhalten kann. Der Laufzeitnachweis für den
Functional-A-Pfad wird separat geführt; Protected-B-Attestierung und die externe
Abhängigkeit FND-PARENT-1036 werden hier nicht behauptet. Der Event-Pfad
der Common-Runtime bleibt durch seine eigene sichere Descriptor-Policy geregelt;
die NGINX-Direktive fällt nicht still auf diesen Pfad zurück.

`modsecurity_transaction_id` verwendet einen komplexen NGINX-Wert und kann
Variablen pro Anfrage auswerten. Die Auswertung der ID erhält nummerierte
Regex-Captures für spätere NGINX-Ausdrücke. Das Apache-artige
`modsecurity_transaction_id_expr` ist für NGINX nicht registriert; verwenden
Sie stattdessen `modsecurity_transaction_id` mit NGINX-Variablen. Die
Phase-4-Direktiven sind begrenzte Laufzeitsteuerungen.
Phase 4 / RESPONSE_BODY bleibt nicht hochgestuft. Die obigen fokussierten H1-
Beobachtungen belegen kein breites Late-Abort- oder kanonisches Lifecycle-
Ergebnis.

Primäre lokale Referenz: `<external-source-root>/ModSecurity-nginx`.
Upstream-Quelle: https://github.com/owasp-modsecurity/ModSecurity-nginx.

Das adaptereigene Build-Layout befindet sich unter `connectors/nginx/`: Das
Modul `config` liegt unter `connectors/nginx/config`, produktive Quellen unter
`connectors/nginx/src/`, und Support-Metadaten liegen im Connector-Stammverzeichnis.
Das frühere Verzeichnis `connectors/nginx/upstream/` wurde entfernt, nachdem
materialisierte NGINX-Builds und Smokes bestanden hatten. Die dauerhafte
Attribution bleibt in `licenses/nginx/`, `connectors/nginx/ORIGIN.md` und
`connectors/nginx/SOURCE_MAP.json`.

Der Build-Helfer ist
`modules/ModSecurity-test-Framework/ci/provisioning/prepare-nginx-build.sh`.
Im Monorepo-Standard materialisiert er
`$BUILD_ROOT/nginx-build/connector-src` ausschließlich aus den adaptereigenen
Dateien `connectors/nginx/config` und `connectors/nginx/src` und baut den
Connector dann als dynamisches NGINX-Modul gegen ein offizielles
`nginx/nginx`-GitHub-Release-Archiv. Explizite
`MODSECURITY_NGINX_SOURCE_DIR`-Overrides verwenden weiterhin eine bereinigte
externe Source-Kopie.

## Gepinnte Release-Provenance für Full-Smoke

Der Parent-Full-Smoke-Workflow baut das ausgewählte direkte GitHub-Release-Asset
mit diesem atomaren Tupel:

```sh
BUILD_NGINX_FROM_SOURCE=1
# Framework-synchronized NGINX release tuple; do not duplicate it here.
NGINX_REQUIRE_PINNED_PROVENANCE=1
```

Er löst die direkte Release-Asset-URL aus dem festen Repository, Tag und
Asset-Namen auf. Der Full-Smoke-Resolver weist `latest` und
`/releases/latest` vor jeder Cache-, Netzwerk-, Download- oder
Extraktionsoperation ab. Seine Cache-Identität bindet das vollständige
Provenance-Tupel einschließlich Tag-/Ref-Gleichheit und SHA-256; spätere
Updates müssen jeden Tupelwert atomar ändern und überprüfen.
`NGINX_REQUIRE_PINNED_PROVENANCE=1` weist geerbte native Binary-/Modul-Overrides
ab, sodass ein System- oder MRTS-NGINX-Binary nicht als Full-Smoke-Evidence
akzeptiert wird.

Ein Managed-Full-Smoke-Runtime-Evidence-Record muss Release, Ref und Asset;
erwartete und tatsächliche Archiv-SHA-256-Werte; Source-Version und
Verzeichnis; Binary-Pfad, SHA-256 und Versions-Readback; Configure-Argumente;
Build-, Framework- und Parent-IDs; sowie die Erstellungszeit identifizieren.
Dies ist das erforderliche Evidence-Schema und keine Behauptung, dass ein
aktueller Runtime-Record existiert.

Der aktuelle NGINX-Common- und Profile-Registry-Build-Vertrag besteht aus:

```sh
MSCONNECTOR_COMMON_INC=$CONNECTOR_ROOT/common/include
MSCONNECTOR_PROFILE_REGISTRY_ROOT=$CONNECTOR_ROOT
```

`connectors/nginx/config` verwendet diese Werte beim Erstellen der
NGINX-Include-Pfade. Der verwaltete Exact-Head-Build ersetzt
`MSCONNECTOR_PROFILE_REGISTRY_ROOT` durch seine an die Cache-Identität gebundene
gestagte Root; direkte Source-Builds verwenden die oben gezeigte kanonische
Checkout-Root.

Historisch beobachtet am 15.05.2026: `NGINX_RELEASE_TAG=latest` gelöst zu
`release-1.31.0`, gebaut `nginx/1.31.0`, gebaut
`ngx_http_modsecurity_module.so` und der Harness beobachteten die YAML-Erwartungen
HTTP-Status für alle aktuell freigegebenen Minimalfälle. Dies ist nicht aktuell kanonisch
Phase-4-Facettenbeweise und keine akzeptierte Full-Smoke-Provenance-Einstellung.

## Eigentums- und Laufzeitansprüche testen

Ausführbare NGINX-Connector-Tests werden nicht im Framework-Modul verwaltet
unter `connectors/nginx/tests`. Der lokale Connector-Testordner wurde entfernt und
darf nicht wieder eingeführt werden.

Relevante Framework-Pfade:

- `modules/ModSecurity-test-Framework/tests/cases/`
- `modules/ModSecurity-test-Framework/tests/cases/connector-specific/nginx/`
- `modules/ModSecurity-test-Framework/tests/runners/case_cli.py`

Der Legacy-Case-Request des Parent-Harness verlangt
`NGINX_DOWNSTREAM_PROTOCOL=http1`. Er übergibt Curl `-q --http1.1` als erste
Optionen, damit eine Benutzer-`curlrc` diesen begrenzten H1-Request nicht
verändert. Eigene `CURL`-Wrapper müssen beide Optionen akzeptieren. Direkte
H2/H3-Aufrufe dieser Request-Funktion werden blockiert; die getrennte H2/H3-
Protokollprobe bleibt nicht promotend. Der fokussierte Kommando-Test belegt die
Client-Optionen, nicht die ausgehandelte Version jedes Runtime-Requests.

Generierte leere Request-Header werden mit Curls `Header;`-Notation gesendet.
Die unveränderte Übergabe des materialisierten `Header: ` würde den Header
unterdrücken, nicht einen vorhandenen Leerwert senden. Eine echte Loopback-
Regression unterscheidet vorhandene leere von fehlenden, gewöhnlichen und
doppelten Headern. Das Framework-Fixture `empty_header_value` verlangt Präsenz
und Leerwert gemeinsam für einen Treffer der Regel `1100503`; HTTP `200`
allein reicht nicht. Der isolierte Host-Probe mit vorhandenem Cache erzeugte
dieses native Event, und der unveränderte Collector/Normalizer akzeptierte den
einzelnen Case. Sein Aggregat bleibt `FAIL`; kein neuer Exact-Head-E2E oder
vollständiger kanonischer PASS wird behauptet. Siehe den
[Leerheader-Change-Record](https://github.com/Easton97-Jens/ModSecurity-conector/blob/4639f982a8125f4150394e4d4f2e8af4e690f494/reports/audits/change-records/CR-20261001-nginx-empty-header-driver.de.md).

Eine isolierte `transaction_id_generated_or_fallback`-Diagnose beobachtete HTTP
`200`, eine tatsächliche Audit-Request-Zeile mit `HTTP/1.1`, einen Root-Master
mit `nobody`-Worker, die native Regel `1100502` und einen PASS für diesen Case
aus dem unveränderten Parent-Source-Collector. Ihr Ein-Case-Aggregat ist
`FAIL`; dies ist kein kanonischer oder Exact-Head-Lifecycle-PASS. Siehe den
[H1-Request-Binding-Change-Record](https://github.com/Easton97-Jens/ModSecurity-conector/blob/4639f982a8125f4150394e4d4f2e8af4e690f494/reports/audits/change-records/CR-20261001-nginx-h1-request-binding.de.md).

Historisch generierte Beweise halten NGINX `partial` fest:

- Standard-Laufzeitrauch: `60/60 PASS`.
- Alle Laufzeitbeweise erzwingen: `140 Versuche / 95 PASS / 39 FAIL /
  0 BLOCKIERT / 6 NOT_EXECUTABLE`.

## Abdeckungs-/Laufzeit-Entscheidungsmatrix

Siehe den [kanonischen NGINX-Guide](../../docs/connectors/nginx.de.md) für die
Evidence-Grenze und die aktuelle Konfigurationsreferenz.

NGINX bleibt derzeit `partial`: Der Standard-Smoke ist sauber, die
Force-all-Evidence zeichnet weiterhin FAIL- und NOT_EXECUTABLE-Zeilen auf,
die generierte Abdeckungsberichterstattung bewirkt keine automatische
Runtime-Hochstufung, und RESPONSE_BODY bleibt nicht hochgestuft.

Siehe [Konfiguration](../../docs/configuration.de.md) für die aktuelle
Apache/NGINX-Direktivenmatrix.

## Allgemeiner SDK-Einführungsbereich

NGINX bildet, soweit implementiert, connectorneutrale Semantik über `common/`
ab: Konfiguration, Direktivennamen/Spezifikationen/Adapter,
Request/Response-Mapper-Verträge, Header-Helper, ereignis- und limitbezogene
Verträge sowie C-Standard-Prüfungen. Die NGINX-spezifische API bleibt in
`ngx_command_t`, `ngx_http_request_t`, `ngx_chain_t`/`ngx_buf_t`,
Access-/Header-/Body-Filtern, Pools, Rückgabecodes und Modulbaukleber
verantwortet. Die C17-Prüfung ist compile-only und meldet `BLOCKED`/exit 77,
wenn NGINX- oder libmodsecurity-Header nicht verfügbar sind; optionale
C23/Future-C-Prüfungen hängen von der Compiler-Unterstützung ab. Hier wird
keine Produktions-, CRS-, Vollmatrix- oder Runtime-Verifikation behauptet.

NGINX-Common-SDK-Modul-Builds, die einen kopierten Connector-Quellbaum verwenden, müssen `MSCONNECTOR_COMMON_SRC` (oder `CONNECTOR_COMMON_SRC` / `COMMON_SRC_ROOT`) auf das Stammverzeichnis der gemeinsamen Quelle des Repositorys setzen; `MSCONNECTOR_COMMON_INC` bleibt der Common-Include-Root. Sie müssen außerdem `MSCONNECTOR_PROFILE_REGISTRY_ROOT` auf eine Root setzen, die `connectors/profile_registry.c` und `connectors/profile_registry.h` enthält. Der verwaltete Exact-Head-Koordinator stellt eine an die Cache-Identität gebundene gestagte Root bereit. Wenn die Variable nicht gesetzt ist, greift die Konfiguration nur dann auf `$ngx_addon_dir/../..` zurück, wenn dort beide Registry-Dateien existieren; dieser Fallback gilt für direkte Checkout-Builds, nicht für kopierte Trees.

Das Request-Mapping liefert einen typisierten Fehlerstatus. Ein ungültiger
serverseitiger Mapping-Zeiger oder eine fehlgeschlagene Host-Pool-Allokation
führt zu HTTP `500`; die bestehende clientseitige Headeranzahlgrenze führt zu
HTTP `400`. Der Grenzwert null behält seine bisherige unbegrenzte Bedeutung.
NGINX verantwortet weiterhin die Ablehnung ungültigen HTTPs und eines fehlenden
Host-Headers. Diese technischen Mappingfehler führen keine WAF-Bodygrenze oder
Regelentscheidung ein.

## Filter-Reihenfolge

NGINX führt Ausgabefilter in umgekehrter Reihenfolge ihrer Initialisierung aus.
Die Liste `ngx_module_order` in `config` ordnet den Connector so ein, dass eine
Response die Filter in dieser Reihenfolge durchläuft:

1. `ngx_http_copy_filter_module` und die Inhaltsfilter, etwa Headers, Userid,
   Gunzip, Addition, Sub, Image, XSLT, Charset, SSI und Postpone;
2. `ngx_http_modsecurity_module`;
3. Gzip, Range-Header, HTTP/2 und Chunked, danach das Schreiben auf den Socket.

Regeln sehen die Response daher, nachdem die Inhaltsfilter sie geändert haben
und bevor NGINX sie komprimiert oder rahmt. NGINX wendet diese Liste auf
dynamische Module an. Ein statischer Build trägt sich stattdessen in
`HTTP_FILTER_MODULES` ein.

## Kanonische Phase-4-Grenze

NGINX verwendet einen begrenzten nativen Response-Body-Filter. Seine
Anwesenheit beweist weder eine tatsächliche Phase-4-Regelauswertung noch einen
veränderlichen Response-Status zum Zeitpunkt der Intervention. In Safe und
Strict hält der Connector die Header einer lokalen Response des Haupt-Requests
mit einem `Content-Length` von höchstens 64 KiB bis zur ersten Body-Chain
zurück. Ist diese Chain vollständig, entscheidet Phase 4 vor jeder Ausgabe; das
beschreibt `phase4_pre_commit_deny`. Jede andere Response hat ihre Header dann
bereits freigegeben. `phase4_pre_commit_deny`, `response_body_buffered`,
`phase4`, `phase4_rule_evaluation`,
`late_intervention`, `late_intervention_log_only`, `late_intervention_abort`
und `late_intervention_status_metadata` bleiben `implemented_not_asserted`,
bis ein aktueller kanonischer Real-Host-Lauf das jeweilige Verhalten beweist.

Für einen file-only-NGINX-Buffer liest der Filter den sichtbaren Bereich
`file_pos..file_last` über genau einen wiederverwendeten 32-KiB-Scratch-Buffer
und bietet jeden begrenzten Chunk P4 genau einmal an. NGINXs speichermaßgebliche
Buffer-Semantik verhindert, dass ein gemischter Memory-/File-Buffer doppelt
gezählt wird. Ungültige Metadaten, ein Allokationsfehler sowie eine kurze oder
fehlgeschlagene Dateilesung liefern einen Connector-Fehler, bevor die aktuelle
Chain weitergeleitet wird; weder Scratch-Bytes noch Response-Payloads gelangen
in Event-JSONL.

`tests/run_nginx_body_buffer_fixture.py` ist eine reine Test-Fixture für die
native Grenzprüfung. Sie baut den ausgewählten sauberen Connector-Checkout und
eine separate reine Fixture in ein dediziertes NGINX-Test-Binary gegen die
gepinnte NGINX-Quelle neu und gibt echte Memory-, file-only- und gemischte
`ngx_buf_t`-Werte durch die installierte Filterkette aus. Ihr test-only Filter
steht unmittelbar vor dem statisch gelinkten Connector und zeichnet die echten
Flags an dieser Grenze auf. Für file-only- und injizierte File-Fehlerkontrollen
wählt er die file-only-Repräsentation dieses echten Buffers nur für den direkten
Connector-Aufruf und stellt die Upstream-Repräsentation vor der Rückkehr wieder
her; dies ist eine ausdrückliche Fixture-Grenze und keine Behauptung über jeden
Upstream-Output-Filter. Die Mixed-Kontrolle behält beide Repräsentationen und
verwendet unterschiedliches File-Backing: Die P4-Regel belegt die
memory-first-Inspektion, während der separat aufgezeichnete weitergeleitete Body
das NGINX-File-Backing bleibt. Jeder Fixture-Aufruf übergibt ausdrücklich `--response-body-limit` und
`--response-body-limit-action`; damit setzt seine Engine-Regelkonfiguration
`SecResponseBodyLimit` und `SecResponseBodyLimitAction`. Ihr Allokationsfehlerfall verändert nur das Test-Binary:
Dieselbe test-only Grenze aktiviert einen Fixture-Wrapper für die bekannte
32-KiB-`ngx_pnalloc`-Scratch-Anfrage und zeichnet genau einen Wrapper-Treffer
auf. Weder Connector-Code noch ein Produktions-Fault-Injection-Schalter werden
verändert. Das zurückgehaltene Ergebnis enthält nur exakten Head,
Build-Identitäten, verifizierte Filterreihenfolge, Buffer-Flags, Längen,
begrenzte Forwarding-Hashes und Accounting-Werte—keine Response-Nutzlasten.

Das GitHub-hosted-Functional-A-Gate veröffentlicht zusätzlich genau ein
begrenztes, payload-sicheres `result.json` erst nachdem beide echten
`modsecurity_use_error_log`-On-/Off-Zellen bestanden haben. Es enthält den
exakten Head, NGINX-Archiv-/Build-Identitäten, Redaction-/Truncation-/
Integrity-/Transaktionsfakten, die Raw-WAF-Canary-Beobachtung, Callback-Status
und Lifecycle-Fakten, aber keinen Raw-Log, Target, Canary, Nutzlast,
Transaktionskennung, Zeitstempel oder absoluten Pfad. Dies ist kandidaten-
eigene Integrations-Evidence und keine unabhängige Protected-Host-Attestation.

Eine Regelübereinstimmung muss unabhängig von einem sichtbaren 403 gemeldet
werden. Kanonische Ereignisse bewahren den ursprünglichen Host-Status, den
angeforderten WAF-Status, den sichtbaren Client-Status, die angeforderte und
die tatsächliche Aktion, Header-/Commit-Timing und das Ergebnis eines
Verbindungsabbruchs. Außerhalb des oben beschriebenen Pfads kleiner lokaler
Responses beansprucht dieser NGINX-Body-Filter kein Pre-Commit-Deny. Ein sicheres Post-Commit-Ergebnis ist `log_only` mit
unverändertem sichtbarem Status; ein striktes Ergebnis ist
`abort_connection` mit bereits sichtbarem Status und einem bestätigten
Verbindungsabbruch. Keines von beiden ist ein getarnter erfolgreicher
403-Fall.

Die kanonischen Phase-4-Fälle sind evidenzgebunden und umfassen
Regelbeobachtung, Pre-Commit-Deny, sicheres Log-only, strikten Abbruch sowie
Status-/Aktionsmetadaten. Keine Response-Body-Nutzlast darf in ein Ereignis
oder einen Bericht gelangen.

Final-Processing und Body-Ingestion haben unterschiedliche native
Rückgabeverträge. `msc_process_response_body()` muss exakt `1` zurückgeben;
ein Fehler bleibt in jedem Modus fail-closed. `msc_append_response_body()`
weist negative Ergebnisse zurück, behält bei einem Rückgabewert von null
aber die nichtfatale `ProcessPartial`-Behandlung bei. Kein gültiger
Phase-4-Modus fügt ein Connector-eigenes kumuliertes
Response-Inspection-Budget hinzu; Engine-Policy sowie Zähler- und
Datei-Read-Sicherheitsprüfungen gelten weiterhin.

## Phase-4-Ergebnis je Antworttyp

Eine Regel wie `phase:4,deny,status:403` kann den Status nur ändern, solange
noch kein Teil der Antwort weitergegeben wurde. Die Connectoren können
unterschiedlich lange warten. Dieselbe Regel kann deshalb je Host ein anderes
sichtbares Ergebnis haben. Vergleiche denselben Abschnitt in der README für
[Apache](../apache/README.de.md#phase-4-ergebnis-je-antworttyp),
[HAProxy](../haproxy/README.de.md#phase-4-ergebnis-je-antworttyp) und
[lighttpd](../lighttpd/README.de.md#phase-4-ergebnis-je-antworttyp).

| Antwort | `off` | `safe` | `strict` |
| --- | --- | --- | --- |
| Lokale Antwort mit einem `Content-Length` von höchstens 64 KiB, zum Beispiel eine kleine statische Datei | Die Verbindung wird ohne Antwort geschlossen | `403` | `403` |
| Größere lokale Antwort und jede `proxy_pass`-Antwort | Die Verbindung wird geschlossen | Vollständige Antwort mit ursprünglichem Status; der Treffer wird protokolliert | Die Verbindung wird geschlossen |

Wird die Verbindung geschlossen, hat der Client möglicherweise nichts, einen
Teil der Antwort oder bei einer Backend-Antwort schon den vollständigen Body
erhalten. Bereits gesendete Bytes lassen sich in keinem Modus zurückholen.

## Phase-4-Modus und Eigentümerschaft von Response-Body-Limits

Response-Body-Inspection-Limit und Limit-Aktion werden ausschließlich durch
`SecResponseBodyLimit` und `SecResponseBodyLimitAction` festgelegt. Der Connector
besitzt dafür keine eigene Option, keinen Default, keinen Fallback und keine
zweite Durchsetzungslogik.

Der Standardmodus ist `off`; erlaubt sind `off`, `safe` und `strict`. Kein
gültiger Phase-4-Modus fügt ein Connector-eigenes kumuliertes
Response-Inspection-Budget hinzu. libModSecurity besitzt die WAF-Auswahl und
-Limits über `SecResponseBodyAccess`, `SecResponseBodyMimeType`,
`SecResponseBodyMimeTypesClear`, `SecResponseBodyLimit` und
`SecResponseBodyLimitAction`.

Diese Regel gilt für native Integrationen und Response-Pfade über die Common
Runtime. Eine reine Request-Route benötigt für Phase 4 weiterhin den
unterstützten Response-Observer beziehungsweise Companion; die Wahl eines
Modus erzeugt keinen fehlenden Response-Pfad.

Es gibt keine Ersatz-Einstellung für Connector-Inspection-Bytes.
Common-Runtime-Speicherlimits sind keine WAF-Inspection-Policy. Unabhängige
Allokations-, Pufferspeicher-,
Chunk-/Message-/Frame-, Timeout-, Überlauf- und Transportlimits bleiben in
jedem Modus aktiv. Ein puffernder Sidecar darf deshalb weiterhin eine Response
ablehnen, die nicht in seinen begrenzten Host-Speicher passt; das ist
Host-Kapazität und keine WAF-Inspection-Policy.

Der [connectorübergreifende Vertrag zur Eigentümerschaft von Response-Limits](../../docs/phase4-mode-budget.de.md)
beschreibt den genauen Geltungsbereich, die Kompatibilitätsgrenze und die
Grenzen der Validierung.

Request-Tempdateien werden aus dem geprüften Host-Descriptor mit einem wiederverwendbaren 32768-Byte-Arbeitsbuffer gelesen. Jeder vollständige Chunk erreicht die Engine; die Buffergröße begrenzt nicht die gesamte Request-Größe. Leere terminale und andere spezielle NGINX-Steuerbuffer enthalten keine Bodybytes und werden übersprungen; der anschließende Aufruf von `msc_process_request_body` ist das native End-of-Stream-Signal. Nicht spezielle Speicherbuffer mit einem ungültigen Bereich bleiben vor der nativen Body-API ein technischer Fehler. Native Reject-Ergebnisse beim Append bleiben bis EOS erhalten; Append-Rückgabewert null setzt die Verarbeitung für natives ProcessPartial fort.

## Selektive Sicherheitsübernahme v1.0.5

Die [Upstream-Sicherheitsänderungen v1.0.5](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/452)
(Merge `8fc992d721b82261831f986d76187aa57d84ec95`) werden selektiv an
den Parent-Transaktionsvertrag angepasst, statt den Connector zu ersetzen.

- Asynchrone Body-Reads geben ihre Core-Request-Referenz beim Start des Reads
  frei. Bei Wiedereinstieg nach einem fehlgeschlagenen Read über einen internen
  Redirect wird der bereits geprüfte Eingangspräfix abgeschlossen und ein
  unvollständiger Body bei Allow nicht weitergeleitet. Retained Bodies nutzen
  weiterhin validierte Deskriptoren.
- Ursprüngliche geparste Methode und URI bleiben nach einem internen Redirect
  Eingabe der Inspektion. Fehlende Pflichtmetadaten oder abgelehntes Body-Framing
  werden zurückgewiesen, ohne technische Fehler über ein Backend-`error_page`
  weiterzuleiten. Dies weicht bewusst von der Upstream-Inspektion leerer Strings ab.
- Die lokale NGINX-Range-Verarbeitung ist bei aktiver Inspektion deaktiviert;
  der ursprüngliche Range-Header bleibt für P1 sichtbar. Ein Reverse Proxy
  kann Range weiterhin an seinen Upstream weiterleiten (bei Bedarf für die
  vollständige Upstream-Entität `proxy_set_header Range "";` und
  `proxy_set_header If-Range "";` konfigurieren).
- Antworten mit erkanntem komprimiertem `Content-Encoding` erhalten eine
  Headerprüfung; der komprimierte Body wird nicht als geprüfte Bytes an die
  Engine übergeben. Die native P4-Finalisierung kann mit leerem Body laufen;
  kein normales `phase4_completion`-Event behauptet eine Body-Prüfung.
  Wenn die Phase-4-Inhaltsprüfung benötigt wird, muss der Upstream einen
  unkomprimierten Body liefern (zum Beispiel `proxy_set_header Accept-Encoding "";`).
  Dies ist keine Dekompression; Response-Body-Limits schützen die ausgelassenen
  kodierten Bytes nicht.
- Subrequest-Ausgaben werden im Speicher gehalten, wenn der Main Request eine
  Transaktion besitzt; Subrequest-Chain-Grenzen finalisieren P4 der Hauptantwort
  nicht. Eine teilweise ausgelieferte Antwort ohne Terminalbuffer wird
  ausschließlich für das Audit geprüft, ohne Änderung der bereits
  committeten Antwort.
- Die Error-Page-Finalisierung lässt unsichere Upstream-Content-Handler nach
  gelöschtem Kontext nicht weiterlaufen. Fehler bei der Redirect-Installation
  ergeben technische HTTP-500-Antworten; erfolgreiche Redirects behalten
  ihren Auditstatus.
- Bei NGINX >= 1.29.0 verwirft der separate 103-Early-Hints-Filter mit
  `modsecurity_early_hints drop` standardmäßig Interim-Header;
  `modsecurity_early_hints pass` lässt sie ausdrücklich ungeprüft durch.
  Die Einstellung wird vererbt, gilt bei vorhandener Transaktion auch für
  DetectionOnly und hat ohne diesen Hook keine Filterwirkung.

Die fokussierte optionale C-Fixture ist
`python3 ci/tools/test-nginx-upstream-v105.py`. Sie kompiliert ausgewählte
produktive Funktionen mit simuliertem Hostzustand. Vollständiger nativer
Hostbuild, H1/H2/H3-Verhalten und CI sind separate, noch nicht nachgewiesene
Evidenz.
