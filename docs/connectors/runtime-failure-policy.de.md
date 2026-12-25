# Laufzeit-Fehlerpolicy der Connectoren

**Sprache:** [English](runtime-failure-policy.md) | Deutsch

**Scope:** Apache, NGINX, HAProxy HTX und lighttpd Patched.

Dieses Dokument ist der gemeinsame Vertrag für Fehler-, Verfügbarkeits- und
Cleanup-Pfade. Es trennt die beabsichtigte Policy (`implemented policy`) von
dem, was in diesem Checkout tatsächlich ausgeführt wurde (`local evidence`).
Ein Source-Check oder Connector-Selbsttest ist kein Nachweis, dass jeder
ausgewählte Host und jedes Protokoll ausgeführt wurde.

## Entscheidungsregeln

Die Standardsicherheitsentscheidung ist fail-closed. Ein protokollbezogener
Peer-Fehler darf nur den betroffenen Peer schließen, aber niemals für eine
Transaktion zu einer Allow-Entscheidung führen.

Jede fehlgeschlagene Transaktion bzw. jeder Stream muss Transaktionszustand,
Buffer, Dateideskriptoren, Goroutines/Threads sowie eigene Socket-/Port-
Ressourcen freigeben. Cleanup ist idempotent. Eine legitime Anfrage auf einer
neuen oder wiederverwendeten Verbindung muss nach einem Fehler möglich sein,
sofern der Host nicht absichtlich beendet wurde. Wenn ein nativer Engine-Aufruf
nicht unterbrechbar ist, verwendet der begrenzte Shutdown-Pfad einen
definierten kontrollierten Neustart, statt von einem Worker noch verwendeten
Zustand zu zerstören.

### Verhaltensklassen

| Klasse | Fail-Modus | Hostaktion | HTTP-/Protokollstatus | Event | Wirkung | Cleanup | Folgeanfrage |
|---|---|---|---|---|---|---|---|
| E — Engine-Fehler | closed | Aktuelle Entscheidung abbrechen und Transaktion beenden | Apache/NGINX/lighttpd: `500`; HAProxy: `500`/`503` | `engine_error` plus Fehlerlog | Anfrage scheitert sichtbar; Betreiber erhält Fehler | Engine-Transaktion, Buffer und fehlerhaften Stream freigeben | Neue Anfrage darf starten |
| P — Peer-/Protokollabbruch | closed für betroffene Transaktion | Nur betroffenen Peer/Stream schließen; keine Teilentscheidung fortsetzen | HTTP `400`/`502`/`503`. Sind HTTP-Header bereits committed, den unvollständigen Transfer mit diesem committed Status beenden; keinen rückwirkenden Statuswechsel erfinden. | Connector-eigener Peer: `peer_error` oder `protocol_error`; host-eigener Upstream: transaktionsgebundener Host-/Proxy-Error-Record. Fehlender Record ist eine Evidenzlücke und wird nie abgeleitet. | Ein Peer scheitert, andere bleiben verfügbar | Cancel, FD schließen, Teilframe verwerfen, Transaktionszustand entfernen | Frischer Peer wird angenommen; keine globale Blockade |
| I — Ungültiges/unvollständiges Ergebnis | closed | Ergebnis verwerfen und aktuelle Transaktion abbrechen | Wie E; kein teilweises Allow | `invalid_engine_response`/`incomplete_engine_response` | Fehlerhafte Engine-Daten werden nie vertraut | Parser-/Ergebnisbuffer freigeben, genau einmal zerstören | Neue Engine-Transaktion |
| C — Cancel/Shutdown | closed für laufende Arbeit | Cancel weitergeben, Stream schließen, neue Arbeit stoppen | HTTP `499`/`503` | `cancelled` oder `shutdown` | Laufende Arbeit endet; begrenzter Shutdown oder Neustart | Idempotentes Cancel, Worker-/FD-/UDS-Cleanup; ggf. Neustart | Nach Neustart neue Kontrollanfrage |
| L — Limit/Admission | closed | Überlimit vor unbounded State-Allokation ablehnen | HTTP `413`/`431`/`503` | `limit_rejected` | Begrenzte Ablehnung; Dienst bleibt verfügbar | Admission-Slot und Teilbuffer freigeben | Anfrage innerhalb des Limits gelingt |
| A — Legitime Kontrolle | konfigurierte Entscheidung | Allow-/Block-Entscheidung unverändert bewahren | Normaler konfigurierter Status | `decision` | Positiv bleibt positiv, Block bleibt blockiert | Normales Erfolgs-Cleanup | Muss nach Fehlern gelingen |
| U — Cleanup-Nachweis | n/a | Prozess, Port, UDS, Stream und Zustand prüfen | Kein veralteter Listener/Stream | `cleanup_complete`/`cleanup_error` | Sicherer Retry/Reload; Leaks sind Findings | Doppelte Bereinigung ist harmlos | Kein alter Zustand blockiert Folgeanfrage |

`SELF_TEST_PASS` bedeutet: lokaler Runtime-/Selbsttest lief erfolgreich.
`SOURCE_VALIDATED` bedeutet: fokussierter Source-/Contract-Test bestanden.
`BLOCKED_ENVIRONMENT` bezeichnet eine fehlende Host-/Runtime-Voraussetzung;
`NOT_EXECUTED` macht keinen Erfolgsclaim. `NOT_APPLICABLE` bezeichnet einen
Vektor, den die betreffende Protokollroute nicht besitzt.

## Connector-spezifische Policy und Evidence

Die folgenden Tabellen wiederholen die 17 Vektoren je Connector. Die
Klassen-Spalte verweist auf Host-Aktion, Status, Event, Auswirkung, Cleanup und
Folgeanfrage im vollständigen Vertrag oben. Die Evidence ist auf dieses
Repository begrenzt.

### Vektoren

| ID | Fehlervektor |
|---|---|
| V1 | Engine beim Start nicht verfügbar |
| V2 | Engine fällt während einer Transaktion aus |
| V3 | Engine überschreitet Operation-Timeout |
| V4 | Engine liefert ungültige Antwort |
| V5 | Engine liefert unvollständige Antwort |
| V6 | Client schließt vorzeitig |
| V7 | Backend/Upstream schließt vorzeitig |
| V8 | Peer sendet unvollständigen Handshake |
| V9 | TCP-, TLS-, UDS- oder gRPC-Verbindung wird zurückgesetzt |
| V10 | Request-Body endet vorzeitig |
| V11 | Response-Body endet vorzeitig |
| V12 | Host wird während aktiver Anfragen beendet |
| V13 | Connector oder Agent wird während aktiver Anfragen beendet |
| V14 | Mehrere Anfragen oder Streams laufen parallel |
| V15 | Größen-/Ressourcenlimits werden überschritten |
| V16 | Legitime Kontrollanfrage folgt dem Fehler |
| V17 | Cleanup nach Erfolg, Fehler, Timeout und Cancel |

In den Tabellen sind die Statusbegriffe technische Evidence-Literale und keine
Übersetzungsvarianten.

### Apache

| V | Klasse | Lokaler Nachweis |
|---|---|---|
| V1 | E | SOURCE_VALIDATED: Startup-Fehler liefert `500` und `AP_CONN_CLOSE` |
| V2 | E | SOURCE_VALIDATED: Native-API-Erfolg muss `1` sein |
| V3 | E | SOURCE_VALIDATED: terminaler Fehler; Timeout BLOCKED_ENVIRONMENT |
| V4 | I | SOURCE_VALIDATED: ungültiges Native-Ergebnis wird abgewiesen |
| V5 | I | SOURCE_VALIDATED: unvollständiges Body-/Header-Ergebnis wird abgewiesen |
| V6 | P | SOURCE_VALIDATED: Connection-/URI-Fehler schließen Anfrage |
| V7 | P | BLOCKED_ENVIRONMENT: diagnostisches Early-Close lieferte Proxy-`502`, aber valides Follow-up und Owner-verifizierbarer Cleanup sind durch nicht zuordenbare Listener auf den Task-Ports `29471/29472` blockiert |
| V8 | P | NOT_APPLICABLE: kein Agent-Handshake |
| V9 | P | NOT_EXECUTED: Live-TCP-/TLS-Reset |
| V10 | I | SOURCE_VALIDATED: Request-Body-Append-/File-Fehler schließen mit `500` |
| V11 | I | SOURCE_VALIDATED: Response-Body-Append-Fehler schließen mit `500` |
| V12 | C | NOT_EXECUTED: Live-Host-Terminierung |
| V13 | C | NOT_EXECUTED: Live-Modul-Terminierung |
| V14 | L | SOURCE_VALIDATED: Poolpfade begrenzt; paralleler Host-Run NOT_EXECUTED |
| V15 | L | SOURCE_VALIDATED: Limitpfade begrenzt; vollständiger Host-Limit-Run NOT_EXECUTED |
| V16 | A | BLOCKED_ENVIRONMENT: das V7-Diagnose-Follow-up-Backend war fehlerhaft geframt; keine valide Same-Host-Post-Fault-Kontrolle wird behauptet |
| V17 | U | BLOCKED_ENVIRONMENT: nach der V7-Diagnose blieben die Task-Ports `29471/29472` ohne zuordenbare PID im Listen; kein unsicheres Signal wurde gesendet und Live-FD-Audit bleibt NOT_EXECUTED |

Das beobachtete Apache-`502` ist nur diagnostische Evidence für den erwarteten
Proxy-Fehlermodus. Es ist kein V7-Abnahmeresultat: Die Follow-up-Fixture war
ungültig und die aktuelle Sandbox kann die zwei verbliebenen Listener nicht
sicher zuordnen oder bereinigen. Frühere isolierte Allow/Block-Fälle ersetzen
diese V7-spezifische Cleanup-Lücke nicht; sie wird als `FND-HOST-0007`
verfolgt.

### NGINX

| V | Klasse | Lokaler Nachweis |
|---|---|---|
| V1 | E | SOURCE_VALIDATED: Startup-Enginefehler finalisieren mit `500` |
| V2 | E | SOURCE_VALIDATED: Native-Enginefehler finalisieren mit `500` |
| V3 | E | SOURCE_VALIDATED: terminaler Fehler; Timeout BLOCKED_ENVIRONMENT |
| V4 | I | SOURCE_VALIDATED: ungültiges Ergebnis finalisiert mit `500` |
| V5 | I | SOURCE_VALIDATED: unvollständiges Ergebnis finalisiert mit `500` |
| V6 | P | SELF_TEST_PASS: deklarierter 100-Byte-Upload sendete 5 Byte und dann FIN; der Client erhielt keine Response-Bytes, NGINX loggte `400`, der Host überlebte und Same-Host-Controls blieben nutzbar |
| V7 | P | SELF_TEST_PASS: begrenzter Native-Host-Upstream sendete 21 von deklarierten 128 Byte; NGINX loggte frühes Upstream-Close, der Client sah committed `200` und danach Transferfehler (`curl_exit=18`, 107 Byte fehlend), der Host überlebte und valide `200 -> 403 -> 200`-Kontrollen folgten |
| V8 | P | NOT_APPLICABLE: NGINX-Modul hat keinen Agent-Handshake |
| V9 | P | NOT_EXECUTED: Live-TCP-/TLS-Reset |
| V10 | P | SELF_TEST_PASS: deklarierter 100-Byte-Upload sendete 5 Byte und dann TCP-RST; der Client erhielt keine Response-Bytes, NGINX loggte `400`, der Host überlebte und Same-Host-Controls blieben nutzbar; dies beweist V9 nicht separat |
| V11 | I | SOURCE_VALIDATED: Response-Body-Fehler finalisieren `500` |
| V12 | C | NOT_EXECUTED: Live-Worker-Terminierung |
| V13 | C | NOT_EXECUTED: Live-Modul-Terminierung |
| V14 | L | SELF_TEST_PASS: ein direkter Native-Host-Run bediente 16 parallele HTTP/1.1-Requests (8 Allow `200`, 8 Block `403`) in einem weiterlaufenden Prozess; dies ist nur Direct-Host-Evidence, während der Worker-Identity-Harness `BLOCKED_ENVIRONMENT` bleibt |
| V15 | L | SOURCE_VALIDATED: Body-Pfade begrenzt; vollständiger Host-Limit-Run NOT_EXECUTED |
| V16 | A | SELF_TEST_PASS: der V6/V10-Native-Host und der V7-Native-Host lieferten nach ihren fehlgeschlagenen Transfers jeweils Allow `200`, Block `403`, dann Allow `200`; derselbe Direct-Host bewahrte auch nach dem parallelen 16-Request-Batch `200 -> 403 -> 200` |
| V17 | U | SELF_TEST_PASS: V6/V10-Prozesse und -Port `29583`, V7-Prozesse und -Ports `29371/29372` sowie Direct-Parallel-Host/Prozess/Port `29671` fehlten nach begrenztem Stop; der separate aktuelle Port `29183` wurde ebenfalls freigegeben und ein späterer Recheck fand weder `29182` noch `29183` als Listener; Live-FD-Audit NOT_EXECUTED |

Für die NGINX-V7-Fixture hatte der Upstream bereits HTTP-`200`-Header
committed, bevor er schloss. Der Client beobachtet daher einen beendeten,
unvollständigen HTTP-Transfer statt eines nachträglich umgeschriebenen
`502`; `curl_exit=18` und die fehlenden Bytes sind die Fehler-Evidence.
Dies ist ein peer-lokales geschlossenes Transportergebnis, keine
fail-open-Autorisierungsentscheidung und keine stille Änderung des
ModSecurity-Sicherheitsmodells.

Bei der NGINX-V6/V10-Upload-Fixture hatte der Client bereits geschlossen,
bevor NGINX das serverseitige `400` senden konnte; null Client-Response-Bytes
und das Access-Log-`400` sind daher konsistent. Das Request-Level-TCP-RST
verwendet dieselbe unvollständige Upload-Form und wird nicht als separater
Transport-Reset-Nachweis V9 hochgestuft.

### HAProxy HTX

| V | Klasse | Lokaler Nachweis |
|---|---|---|
| V1 | E | SOURCE_VALIDATED: Binding weist Startup-Native-Fehler ab |
| V2 | E | SOURCE_VALIDATED: direkte Native-API erfordert Ergebnis `1` |
| V3 | E | SOURCE_VALIDATED: terminaler Binding-Fehler; Live-Timeout BLOCKED_ENVIRONMENT |
| V4 | I | SOURCE_VALIDATED: ungültiges Native-Ergebnis wird abgewiesen |
| V5 | I | SOURCE_VALIDATED: unvollständiges Ergebnis wird abgewiesen |
| V6 | P | SOURCE_VALIDATED: Transaktionslokaler Binding-Fehler |
| V7 | P | NOT_EXECUTED: Live-Upstream-Close |
| V8 | P | NOT_APPLICABLE: HTX-Route hat keinen SPOE-Handshake |
| V9 | P | NOT_EXECUTED: Live-TCP-/TLS-Reset |
| V10 | I | SELF_TEST_PASS: Ein aus `ProcessPartial` abgeleiteter nativer Append-Fehler liefert `-1`; aktuelle HAProxy-`3.2.22`-HTTP/1.1-Host-Evidence beobachtete `400`, null Backend-Dispatches, Same-Process-One-Byte-POST-Allow `200` und Listener-Cleanup |
| V11 | I | SELF_TEST_PASS: Ein aus `ProcessPartial` abgeleiteter nativer Append-Fehler liefert `-1`; aktuelle HAProxy-`3.2.22`-HTTP/1.1-Host-Evidence beobachtete ein Close des betroffenen Streams ohne HTTP-Response (`000`, `curl_exit=52`), einen Upstream-Fehlerrequest, Same-Process-HEAD-Allow `200` und Listener-Cleanup |
| V12 | C | NOT_EXECUTED: Live-HAProxy-Terminierung |
| V13 | C | NOT_EXECUTED: Live-Filter-Terminierung |
| V14 | L | SOURCE_VALIDATED: Binding-Selftest bestanden; paralleler Host-Run NOT_EXECUTED |
| V15 | L | SOURCE_VALIDATED: begrenztes Binding-Input; Host-Limit-Run NOT_EXECUTED |
| V16 | A | SELF_TEST_PASS: `self-test-modsecurity-binding` erhält Block `403` |
| V17 | U | SOURCE_VALIDATED: Transaktions-Cleanup; Live-FD-Audit NOT_EXECUTED |

Der begrenzte Host-Lauf
`runtime-continuation/haproxy-htx-current-retry-20260825T073000Z` ist als
`native_host_runtime_nonpromoted` erfasst und keine vollständige
17-Vektor-Abnahme. Seine P1--P4-Evidence ist auf folgende Sequenz begrenzt:
Legitimes Allow lieferte `200`; P1 lieferte `403`/`429`; P2 lieferte `403`
ohne Upstream-Anfrage; P3 lieferte `403` nach einer Upstream-Anfrage; und P4
lieferte ein committed safe `log_only` `200`. Der Host-Receipt zeichnete
`processes_stopped=yes` und task-owned Cleanup auf. Diese Evidence hebt keinen
nicht ausgeführten Vektor hoch und belegt keinen vollständigen nativen
HAProxy-FD-/Leak-Audit.

Ein nativer HTX-Payload-Append-Fehler hat einen expliziten separaten Fail-Modus.
Das Binding betrachtet nur exakten nativen Append-Erfolg als inspizierbar;
jedes andere Ergebnis bricht die betroffene Transaktion ab und liefert `-1`,
niemals eine positive Payload-Länge. Für V10 ist dies im aufbewahrten Run ein
pre-commit fail-closed `400` ohne Backend-Dispatch. Für V11 können Header
bereits committed sein; die fail-closed Hostaktion ist dann peer-lokale
Transportterminierung statt einer synthetischen HTTP-Response. Für keinen der
beiden Callback-Fehler existiert derzeit ein dediziertes strukturiertes
Connector-Error-Event; der payload-freie Host-Receipt liefert die Event-Evidence.
Run `haproxy-htx-append-failure-20260825T131500Z`, SHA-256
`12e4d30c68ff46f45f2f8481d810eb53099f6512f384520e3942fadb0434da9c`, belegt
Same-Process-Controls und Listener-Cleanup nur für diese HTTP/1.1-Fälle. Er
hebt keine H2/H3-, Reload-, Full-FD-, Engine-Timeout- oder vollständige
17-Vektor-Coverage hoch.

### lighttpd Patched

| V | Klasse | Lokaler Nachweis |
|---|---|---|
| V1 | E | SELF_TEST_PASS: Patched-Host-Smoke startete, lieferte Baseline `200` und zeichnete Connector-Event auf |
| V2 | E | NOT_EXECUTED: Engine-Fehler während Transaktion |
| V3 | E | NOT_EXECUTED: Live-Timeout |
| V4 | I | NOT_EXECUTED: ungültiges Engine-Ergebnis |
| V5 | I | NOT_EXECUTED: unvollständiges Engine-Ergebnis |
| V6 | P | SELF_TEST_PASS: 27/64 benigne und P2-Marker-TCP-RST-Fälle lassen den Host am Leben und ein frisches Follow-up liefert `200` |
| V7 | P | NOT_EXECUTED: kontrollierter Upstream-Receipt zeichnete 5/64 Byte und danach fünfsekündigen Frontend-Timeout auf, nicht EOF/definierten Fehler oder unmittelbares Cleanup vor Host-Stop; FND-PARENT-0311 |
| V8 | P | NOT_APPLICABLE: kein Agent-Handshake |
| V9 | P | SELF_TEST_PASS: TCP-RST während Request-Verarbeitung bleibt enthalten; normale und ASan/UBSan-Hosts haben keinen Abort/keine Sanitizer-Diagnostik |
| V10 | I | SELF_TEST_PASS: vorzeitiger Request-Body-TCP-RST erzeugt keinen synthetischen P2-Abbruch; unabhängiges Follow-up liefert `200` |
| V11 | P | NOT_EXECUTED: partieller Response-Receipt belegt nicht, dass der Frontend-Stream vor Host-Stop abschloss oder transaktionslokalen Zustand freigab; FND-PARENT-0311 |
| V12 | C | NOT_EXECUTED: Live-Host-Terminierung |
| V13 | C | NOT_EXECUTED: Live-Modul-Terminierung |
| V14 | L | NOT_EXECUTED: paralleler Host-Run |
| V15 | L | SELF_TEST_PASS: Request-Body mit 33/64 Byte überschreitet das konfigurierte 32-Byte-Limit und liefert `413`; 32 Byte bleibt `200` |
| V16 | A | SELF_TEST_PASS: Baseline-/32-Byte-Allow `200`, gewöhnlicher P2-Marker `403`, gleichlautende gewöhnliche `403`/`451` und Follow-up-Controls bestehen; V7/V11-Post-Fault-Control bleibt NOT_EXECUTED |
| V17 | U | SELF_TEST_PASS: normale und ASan/UBSan-Runs behalten Event-Evidence und entfernen PID/Listener nach RST-, Erfolgs- und Limit-Pfaden; V7/V11-unmittelbares Cleanup bleibt NOT_EXECUTED |

Der Resume-Callback des gepatchten Hosts erhöht `resp_fn_step` um
`sizeof(*plfd)` und entspricht damit dem Record-Pointer-Stride. Die Common
Runtime mappt nur eine roh disruptive Request-Body-Intervention mit
ursprünglichem `403`, keinem Redirect und exaktem Engine-Log
`Request body limit is marked to reject the request` auf `413`; gewöhnliche
`403`- und `451`-Rules behalten ihren Status. Dieser Nachweis ist Evidence des
aktuellen gepatchten-lighttpd-Hosts, keine vollständige
Cross-Connector-Common-Runtime-Consumer-Matrix.

Das schmale Patched-V7/V11-Fixture bewahrte in seinem JSONL nur ein
nachfolgendes legitimes Block-Event auf. Es beobachtete vor dem kontrollierten
Host-Stop weder Frontend-EOF/definierten Fehler noch ein separates Connector-
`peer_error`-Event oder unmittelbares Stream-/FD-/Transaktions-Cleanup. Seine
partielle Response, späteren Controls und Post-Stop-Cleanup sind keine V7/V11-
Hochstufungs-Evidence; FND-PARENT-0311 verfolgt den erforderlichen rohen
Upstream-/Frontend-Closure-Harness.

## Restrisiken und Folge-Evidence

Source- und fokussierte Selbsttests decken die implementierten Kontrollen ab.
Vollständige Live-Host-Runs für alle
aufgeführten Routen, TLS-/HTTP/2-/HTTP/3-Matrizen sowie Prozess-/FD-Leak-Audits bleiben oben als
`BLOCKED_ENVIRONMENT` oder `NOT_EXECUTED` markiert. Ein nicht unterbrechbarer
nativer Engine-Aufruf darf erst nach host-spezifischem Nachweis als graceful
In-Process-Cancel gelten; bis dahin gilt der kontrollierte Neustartpfad.

Ein Finding wird erst geschlossen, wenn Reproducer und positive Folgekontrolle
gegen den ausgewählten Host erneut laufen und Event-/Prozess-/Port-/UDS-Evidence
aufbewahrt wurde. Danach ist der Finding-Datensatz zu aktualisieren.
