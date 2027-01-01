# Natives Rust-Apache-Modul

**Sprache:** [English](README.md) | Deutsch

Aktueller Umfang, 2026-12-29: HAProxy SPOP/SPOA entfällt auf Nutzerwunsch.
Neun Profile bleiben; vollständige Migrationsabnahme bleibt 0/9. Zehn-Profil-
Zähler in den datierten Ständen unten beschreiben deren historischen Umfang.

Die Crate exportiert den echten Datendeskriptor `security3_module`. Die aktuelle
Aufnahme akzeptiert erfolgreiche bekannte Prefork-/Worker-/Event-Threading-
Abfragen für Server-/VHost- und Directory-/Location-Policies. Dynamische .htaccess-
Policies werden ausdrücklich abgewiesen. Die ausgewählten Prefork-/Worker-/Event-
H1-Kohorten bestehen jetzt mit beiden physischen Compilern; genauer Umfang und
gemischte Quellenstände stehen unten. Das bleibt begrenzte H1-Integration, keine
vollständige Apache- oder Gesamtmigrationsabnahme. Die
[C-Referenz](../../connectors/apache/README.de.md) bleibt erhalten.

## Build und ABI-Auswahl

`APACHE_APXS` wählt das gewünschte SDK. Der Build ermittelt dessen Apache-/APR-
Includes und erzeugt Deklarationen mit bindgen 0.73.2. Optionale Overrides
`APACHE_INCLUDE_DIR` und `APR_INCLUDE_DIR` müssen passende Header auswählen.
Cargo-Targets für verschiedene SDK-/Header-Konfigurationen trennen; die native
Framework-Lane leitet ihre Target-Identität aus den gewählten Headern ab.
`LIBCLANG_PATH` kann eine vorhandene libclang-Installation auswählen.

Externe `CARGO_HOME`/`CARGO_TARGET_DIR` und die ausgewählten
`MODSECURITY_INCLUDE_DIR`/`MODSECURITY_LIB_DIR` setzen, anschließend:

```sh
cargo build --locked -p modsecurity-connector-apache
```

Die erzeugte `libmodsecurity_connector_apache.so` mit
`LoadModule security3_module` laden. Der historische
`IfModule mod_security3.c`-Bezeichner bleibt für bestehende Konfigurationen erhalten. Die finale DSO wählt dasselbe externe
Engine-SDK wie die Dienste; Engine-Zugriff bleibt hinter modsecurity-rs.

Beobachtetes SDK: unverändertes offizielles httpd 2.4.72, APR 1.7.6, APR-util
1.6.6, PCRE2 10.50 und Expat 2.11.0. Offizielle Archiv-Digests wurden vor dem
externen Build geprüft. Die Engine ist das unveränderte offizielle GitHub-
Release libModSecurity 3.0.19. Dieses explizite native SDK aktualisiert weder
die separaten kanonischen Framework-Host-Pins noch qualifiziert es jede ältere
C-/Profilkombination.

## Direktiven und Lebenszyklus

Server-/VHost- und Directory-/Location-Scopes akzeptieren `modsecurity on|off`, geordnete
`modsecurity_rules`/`modsecurity_rules_file`, `modsecurity_use_error_log`,
`modsecurity_transaction_id` oder `modsecurity_transaction_id_expr`,
`modsecurity_phase4_mode off|safe|strict`, `modsecurity_phase4_log`,
`modsecurity_event_run_id`, `modsecurity_engine_call_budget_ms`,
`modsecurity_response_body_mode streaming|buffered` und
`modsecurity_response_capture_limit`.
Remote-Regeln werden abgewiesen. Vererbung erhält explizites Off; Elternregeln
stehen zuerst. Statische und Ausdrucks-IDs schließen sich im selben Scope aus.
Ausdrucks-/Runtime-ID-Parität benötigt weiterhin eine eigene Host-Matrix.

Der Master validiert Regelfragmente, öffnet private Event-Ziele und zerstört
seinen nativen Validierungszustand auf demselben Thread. Das Child startet in
`drop_privileges` vor dem Unixd-Rechtewechsel genau einen nativen Besitzerthread
und wartet, bis dort alle statischen Regelquellen geladen sind. `child_init`
bindet den Abbau an den tatsächlichen Child-Pool; Event übergibt dem früheren
Privilege-Hook seinen Konfigurationspool. Apache-Konfiguration und Directory-
Merges enthalten nur eigene Daten und synchronisierte gemeinsame Konfiguration.
Request-Hooks adressieren vorbereitete Server-/Fragment-Identitäten, ohne Regel-/
Event-Pfade erneut zu öffnen. Alle konfigurierten
Event-Ziele eines anwendbaren Server-/Global-Scopes müssen bei aktiviertem
Scope die privaten Dateiprüfungen beim Start bestehen. Explizites Off verhindert
Request-Transaktionen; ein Child kann Inspektion erneut aktivieren. Ein fehlender
nativer Directory-Merge scheitert geschlossen statt auf Serverregeln zurückzufallen.
Ein aktivierter Server/VHost benötigt nach aktueller Core-Validierung weiterhin
eine eigene Regelquelle; ausschließlich in Verzeichnissen definierte Regeln
benötigen gesonderte Qualifikation.

Rc und self_cell halten Engine, Regeln und ursprüngliche Transaktionen allein
auf diesem Besitzerthread. Apache-Frontend und fortgesetzte Callbacks übertragen
kopierte Daten und eine Transaktionsidentität. Native Ausführung ist innerhalb
jedes Child-Prozesses serialisiert; mehrere Apache-Child-Prozesse ermöglichen
native Parallelität. Die Mailbox hält höchstens 32 wartende Aufrufe und 1.024
aktive Transaktionen. Kopierte Body-Stücke nutzen 16 KiB Arbeitspuffer ohne
kumulatives Inspektionsbytelimit. Einreihen und Antwort teilen eine 60-Sekunden-
Frist. Shutdown schließt die Neuaufnahme und entscheidet innerhalb 60 Sekunden.
Ein nativer C-Aufruf lässt sich nicht als Rust-Thread unterbrechen: Fristfehler
werden gemeldet; ein nicht abbaubares Child benötigt Prozessbeendigung.
APR-Shutdownfehler verhindern eine Hostabnahme.

Jede aufgenommene native Transaktion besitzt außerdem ein skalares Cleanup-Signal
außerhalb der Payload-Queue. Fehlgeschlagene Finish-Aufnahme oder APR-Abbau können
ihren nativen Slot nicht verlieren: der ursprüngliche Besitzer führt verzögertes
Finish-, Abbruch- oder Fehler-Cleanup aus. APR-Drop erfasst das Signal ohne zweite
blockierende RPC. Hostabschluss wird erst nach erfolgreichem nativen P5 bestätigt;
ein gescheitertes Finish wird bei Wiederholung nicht als erfolgreich gemeldet.
Owner-Drop wiederholt keine bereits abgelaufene Shutdown-Wartezeit.

Ein APR-Request-Cleanup besitzt genau einen Rust-Kontext. P1 beginnt
wie im erhaltenen Pfad in Fixups, nach Request-Aufbau und an derselben
Keepalive-Grenze. Eine private, beim Schließen gelöschte APR-Datei gibt den
inspizierten Request-Body an den Host-Handler weiter. Inspektion nutzt begrenzten
gelöschten Scratch ohne zusätzliche Connector-Body-Größenoption. Engine-Regeln
besitzen Inspektionslimits. Unbekannte Replay-Modi scheitern geschlossen;
GETLINE und die vollständige Filtermodusmatrix bleiben offen.

Im Defaultmodus `streaming` leiht die Ausgabeinspektion APR-Daten-/Dateibuckets, erhält progressive Präfixe
und wertet P4 an EOS aus. Safe verlangt die exakte abgeschlossene, bereits
gebundene Regelentscheidung und erfasst akzeptierte Fortsetzung. Strict und Off
stoppen einen disruptiven späten Ausgang; technische Fehler/Limits dürfen nicht
zu Safe werden. Absichtlicher Transportstopp erhält die Regelursache. Host-
Ereignisse erhalten ausdrücklich unbekannten HTTP-Status als null; vorbereiteter
Status ist kein Übertragungsnachweis. Das synchrone Budget wird nach Rückkehr
geprüft und unterbricht die Engine nicht hart.

### Gepufferte Response-Bodies (opt-in)

`modsecurity_response_body_mode` akzeptiert `streaming` (Default) oder `buffered`.
Die wirksame Buffered-Policy benötigt ein ausdrücklich konfiguriertes oder
geerbtes `modsecurity_response_capture_limit`: dezimale Bytes in `1..=67108864`
(`64 MiB`) ohne Größensuffix. Beide Einstellungen folgen der bestehenden
Skalarvererbung für Server/VHost und Directory/Location. Ein Child mit
`streaming` verwendet ein geerbtes Capture-Limit nicht mehr; unbekannte Modi,
ungültige Limits und doppelte Direktiven im selben Scope werden abgewiesen.
Für einen bereits aktivierten Scope mit gültigen Regeln gilt ein Capture-Limit
von 1 MiB beispielsweise so:

```apacheconf
modsecurity_response_body_mode buffered
modsecurity_response_capture_limit 1048576
```

Dieses Capture-Limit begrenzt gespeicherte Originalantwortbytes; es verändert
weder `SecResponseBodyLimit` der Engine noch ihre Inspektionsregeln. Buffered
spoolt Daten in eine exklusiv angelegte, beim Schließen gelöschte APR-Temporärdatei
unter dem Apache-Laufzeitverzeichnis. Der Host muss passende Verzeichnisrechte,
Speicherkapazität und Request-Pool-Cleanup für seine Worker-Identitäten bereitstellen.
Daten sowie FLUSH/Metadaten bleiben privat: Die normale Freigabe wartet auf das
ursprüngliche EOS und die abgeschlossene finale P4-Inspektion, bevor dieser
Filter die nachgelagerte Ausgabe aufruft. Bei Allow gibt genau ein nachgelagerter
Aufruf die gespeicherte Daten-/FLUSH-/EOS-Folge weiter, ohne den Body ein zweites
Mal zu inspizieren. Die normale Antwortauslieferung wartet dadurch auf dieses
vollständige Urteil.

Pro Antwort sind höchstens `4096` gespeicherte Buckets reservierbar. Alle aktiven
Captures eines Apache-Kindprozesses teilen sich `64 MiB` gespeicherte Bodybytes,
`16384` gespeicherte Buckets und `256` Capture-Slots, auch für leere Captures.
Reservierungen bleiben bis zum Verwerfen der gespeicherten Antwort oder zum
Ende des Request-Pools belegt; Replay gibt sie nicht vorzeitig frei. Diese Grenzen
betreffen die Capture-Buchführung und ersetzen keine übergreifenden Ressourcen-/
Zeitgrenzen des Hosts.

Eine disruptive P3-/P4-Entscheidung verwirft die gespeicherte Originalausgabe.
HTTP-Ersatzentscheidungen verwenden Apaches bestehende Fehlerantwortbehandlung
mit dem gewählten Status. `Drop`, `AbortConnection` und `StreamReset` verwenden
den bestehenden Apache-Verbindungsabbruch statt einer erzeugten HTTP-Ersatzantwort;
ein gültiger Transportstopp bleibt eine Policy-Unterbrechung. Der Aktionsname
allein belegt weder einen beim Client angekommenen HTTP-Status noch einen
HTTP/2-Stream-Reset. Upstreamfehler und Capture-/Quota-/I/O-/Reihenfolgefehler
behalten ihre bestehenden Fehler- oder Abbruchpfade, ohne normales Allow-Replay,
Safe-Fortsetzung oder einen Streaming-Fallback zu wählen.

Die echte Hostabnahme ursprünglicher vollständiger Body-P4-Fälle bleibt für
diesen Modus offen. Build-/Unit-Ergebnisse und die historischen Streaming-
Kohorten unten qualifizieren weder das gepufferte Hostverhalten noch sämtliche
MPM-/Protokollkombinationen oder das vollständige Profil.

## Beobachtete Prüfung und offene Arbeit

### Historische Quellen- und Prefork-Stände, 2026-12-28

Die folgenden Absätze erhalten den Besitzerthread-Quellstand vor dem Hostlauf und
frühere Prefork-Belege; die abgeschlossenen ausgewählten Kohorten stehen im
späteren Abschnitt mit begrenzten Ergebnissen.

Der Besitzerthread-Kandidat baut und besteht native Unit- sowie Clippy-Prüfungen
mit verbotenen Warnungen unter den vorhandenen physischen Rust-Tools 1.100.1 und
1.90.0. Die Unit-Prüfungen umfassen tatsächliches natives Allow/Deny, Fortsetzung
auf einem anderen Thread, genau einmaliges Cleanup sowie begrenzte Entscheidungen
bei voller Mailbox und Shutdown. Das sind Build-/Unit-Belege; an diesem Stand
benötigte der Kandidat eigene Hostläufe an eingefrorenen Quellen. Ausdrückliche
Nutzerfreigabe aktivierte erfolgreiche bekannte Threading-Abfragewerte 0/1; fehlerhafte oder
unbekannte Abfragen bleiben abgewiesen. Der Runner behält sechs echte Prüfungen
ungültiger Konfigurationen und erfasst zwei MPM-Syntaxakzeptanzen ausschließlich
als Konfigurationsbelege mit Laufzeit NOT_RUN. An diesem reinen Quellstand wurden
weder gemessene Coverage noch neue MPM-Laufzeitqualifikation behauptet.

Der erhaltene frühere Prefork-Checkpoint für Framework-Profil
`apache-rust-native-prefork-h1` prüft tatsächliches Modulladen,
zwei nobody/nogroup-Worker, P1/P2/P3, statisches/progressives Safe-P4, Strict-/Off-
Chunked-Trunkierung, HEAD, deaktivierten VHost, byteerhaltenden Redirect,
32.014-Byte-Spool/Replay, Keepalive, Parallelität und Graceful-Reload. Der
begrenzte Lauf hat 47 HTTP-Fälle, 203 geprüfte Ereignisse und 44 Logging-/Cleanups
über zwei private Event-Ziele. Directory-/Location-Vererbung, verschachteltes
Off/On, aktiviertes Verzeichnis im Off-VHost, Server-vor-Directory-vor-Location-
Regelreihenfolge, scoped P2/P4, Parallelität und Reload sind beobachtet. Eine
workerlesbare .htaccess-Datei wird trotz expliziter Host-AllowOverrideList abgewiesen.
Remote-Laden, ID-Konflikte, ungültige Run-IDs, unsichere Scope-Logs und Thread-MPMs
hatten am früheren Prefork-Stand acht Konfigurationsablehnungen. Private Preflight-Prüfung im selben Kontext und
sauberer Abbau sind Pflicht. Siehe [Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.de.md).

Vollständige Directory-/Regex-/VHost-Kombinationen, .htaccess-Unterstützung,
Worker-/Event-Qualifikation über die ausgewählten H1-Kohorten hinaus, normale interne
Redirects und eigene ErrorDocuments, Subrequests, sämtliche Eingabe-/Filtermodi,
Streaming-/Limitfehler, Abbruch, vollständige Audit-/Fehlerlog-Weiterleitung,
ID-Ausdrücke, TLS/H2, breite Differential-/Sanitizer-/Fuzz-/Mutations-/Last- und
Langzeit-Ressourcenabnahme bleiben offen. Keine Referenzimplementierung wird
entfernt und keine vollständige Produktionsreife behauptet.

## Begrenzte Apache-H1-Ergebnisse, 2026-12-29

- [x] Alle 24 ausgewählten Kohorten bestehen: Prefork, Worker und Event jeweils
  mit den physischen Rust-Compilern 1.100.1 und 1.90.0 sowie dem gewählten SDK
  aus httpd 2.4.72 / libModSecurity 3.0.19.
- [x] Fünf unveränderte ursprüngliche YAML-Definitionen haben 30 ausgewählte
  Ausführungen; 18 Readiness-HTTP-Anfragen des Katalogcallers sind separat.
  Die 47 synthetischen nativen legacy47-Definitionen haben 282 Ausführungen.
- [x] Die ausgewählten Läufe umfassen 330 HTTP-Anfragen, 312 native Transaktionen,
  1.428 verifizierte Common-Events und 312 normale P5-Cleanups. Das unabhängige
  Review prüft alle 24 tatsächlichen Summaries und alle 1.506 erhaltenen nativen
  Rohdateien.
- [ ] Vollständige Protokoll-, Konfigurations-/Versions-, Last-, Heap-/Ressourcen-,
  Hard-Hang- und C-Differentialabnahme sowie die übrigen alten YAML-Fälle bleiben
  offen. Die Vollprofilabnahme der Migration bleibt bei 0/10.

Jede erfolgreiche Kohorte verwendet Parent
`567686a62c49b58a8b84fe9508cebfb316c9a64d`. Die tatsächlichen Framework-Stände
sind `c33159394ed352fb766f98c53a30d24b193f8eeb` für Kohorten 1–16,
`6f3db1501da4057a90a67a785b00bf8c8a24d91f` für 17–20 und
`75778f3d5e606c0ad0cc532d3156e7b6258b6006` für 21–24: 16/4/4 erfolgreiche
Aufrufe. Spätere Reader-Heads übernehmen diese Runtime-Identitäten nicht.

| MPM | Physisches Rust | Ausgewählte Kohorten | Tatsächliches Framework | Ergebnis |
| --- | --- | --- | --- | --- |
| Prefork | 1.100.1 | 13–16 | c3315939 | 4 PASS |
| Prefork | 1.90.0 | 17–20 | 6f3db150 | 4 PASS |
| Worker | 1.100.1 | 1–3, 21 | c3315939 / 75778f3d | 4 PASS |
| Worker | 1.90.0 | 4–6, 22 | c3315939 / 75778f3d | 4 PASS |
| Event | 1.100.1 | 7–9, 23 | c3315939 / 75778f3d | 4 PASS |
| Event | 1.90.0 | 10–12, 24 | c3315939 / 75778f3d | 4 PASS |

Jedes MPM-/Compilerpaar wählt das Baseline-Trio, die ursprünglichen Einzeltests
für Body-Pass und Headernamen-Pass sowie einen synthetischen legacy47-Lauf.
Das sind genau fünf ursprüngliche YAML-Definitionen:
`deny_header_marker_403.yaml`, `deny_with_alternative_status.yaml`,
`deny_request_body_marker_403.yaml`, `response_body_pass.yaml` und
`v3_request_headers_names_pass_no_match.yaml`. Ihre ursprünglichen Eingaben,
Regeln, Header und Erwartungen bleiben unverändert. Die 30 Originalausführungen,
18 Readiness-Anfragen und 282 synthetischen Ausführungen sind keine zusätzlichen
Originaldefinitionen und kein vollständiger alter Katalog.

Die synthetischen Läufe qualifizieren nur ihre konkrete H1-Fixture:
Server-/VHost- und Directory-/Location-Vererbung, verschachteltes Off/On und
geordnete Scope-Regeln, Keepalive, P1–P4 einschließlich Safe/Strict/Off-Ausgängen,
32.014-Byte-Spool/Replay, parallele Anfragen und Graceful-Reload. Die sechs
ungültigen Kontrollen und zwei reinen Syntaxkontrollen bleiben von Runtime-
Belegen getrennt. Preflight im selben Kontext, exakte Quellen-/Artefakt-/SDK-
Bindungen, beobachtete Owner-/Frontend-Ausführung, Worker-UID/GID/PGID/TIDs,
reale Modul-/Engine-Mappings und normaler Abbau bleiben Pflicht. Legacy-Reloads
behalten zwei disjunkte Generationen mit je zwei Workern; beobachtete Threadzahlen
allein sind keine Zahlen tatsächlich ausgeführter Owner.

| Letzte synthetische Kohorte | MPM / Rust | Ausgeführte Frontend-TIDs | Ausgeführte Owner-TIDs |
| --- | --- | --- | --- |
| 22 | Worker / 1.90.0 | 7 | 4 |
| 23 | Event / 1.100.1 | 6 | 4 |
| 24 | Event / 1.90.0 | 6 | 3 |

Die letzten drei Läufe prüfen 141 HTTP-Anfragen, 132 Transaktionen, 609 Events
und 132 normale Cleanups. Alle 66 erfassten Prozess-/Threadidentitäten und sechs
Listener-Ports sind nach dem Abbau verschwunden; das Worker-Projektionsverzeichnis
ist leer und kein auftragseigener Prozess bleibt übrig.

Der frühere Fehler der anfänglichen Beobachtung in Kohorte 17 auf `c3315939`
und der Reloadfehler auf `197b44d3` behalten ihre Originalbelege und
unklassifizierten Ursachen. Der separate Worker-Kohorte-21-Fehler auf `6f3db150`
behält seine 44 bestandenen Prüfungen, `worker_reload_drain_timeout` und den
bereits gelesenen Snapshot mit einem neuen Worker mit korrekten Credentials.
Die späteren positiven Kohorten klassifizieren diese fehlgeschlagenen Aufrufe
nicht um. Nur die Worker-/Event-Fixture-Kapazität änderte sich auf
`MinSpareThreads 3` / `MaxSpareThreads 5` für den unveränderten Zwei-Worker-Guard;
Prefork, Rust, Core, SDK und Originalfälle änderten sich nicht. Dies ist ein
Fixture-Kapazitätsabgleich, kein nativer Rust- oder C-Fix.

Für synthetische legacy47-Antworten vergleichen unveränderte Prüfungen die
wirklichen Bodies während des Laufs; erhaltene Metadaten enthalten Länge/Framing,
keine gespeicherten Rohbodies oder Body-Hashes. Die ursprünglichen YAML-Body-
Assertions und das Audit-Readback der Baseline behalten ihre separaten Belege.
Breitere Body-/Differentialaussagen folgen nicht aus den synthetischen Metadaten.

Die eingefrorenen Belege gehören zum privaten Lauf
`finish-apache-mpm-20261228`, Phase `two-worker-spare-fixture-native`, Fortsetzung
`remaining3-20261229`. Der SHA256 der Tabelle `cohort-table.json` mit 24 Zeilen
lautet `b9b75f2dcf51fba98d4be0730e9899fb51141f3b4ec92e812b038a13bf314d39`;
CSV- und Markdown-Begleiter erhalten dieselben Zeilen. Der SHA256 des finalen
`final-manifest.json` lautet
`cee68eaddb185776e7cb13684322aacb7dc470c7d41722787f5f14811d05c7ef`.
Der unabhängige Beleg `result.json` aus `remaining3-independent-review` hat SHA256
`222cffba9aa6be7582dbf2d184f0da691bfbcce8f7199960eb41a37bdbb9a13a`
und meldet keine Befunde. Die ausgewählten Quellenzahlen bleiben bei 316
Parentpfaden, 123 Framework-Bindings und 14 Rust-Zeilen × 439 Quellindizes.
Defaultauswahl, Inventar, Archiv, Revisionspins und MRTS bleiben durch diesen
Reader-Nachtrag unverändert. Die vollständige Apache-/Profilabnahme bleibt offen.


### Main-Quellintegration, 2026-12-29

Die vorherigen Hostbelege bleiben dem isolierten Parent `567686a6` mit
16 Framework-Kohorten auf `c3315939`, vier auf `6f3db150` und vier auf `75778f3d`
zugeordnet. Seine Projektion umfasst 316 Parentpfade, 123 Framework-Bindings und
439 Quellindizes in jeder der 14 Rust-Zeilen (13 core plus eine offline). Die
kombinierte aktuelle Main-Projektion umfasst 316 Parentpfade, 126 Framework-
Bindings und 442 Quellindizes in jeder dieser 14 Rust-Zeilen. Der Default mit
75 Selektoren / 98 Fällen bleibt unverändert. Die gemeinsame Main-Readerhistorie
für HAProxy, Traefik und NGINX bleibt erhalten.

Die bereits aufgezeichneten Main-Quellprüfungen umfassen 55 Apache-/Infrastruktur-
Unitprüfungen, Ruff, offizielle Metadaten und Formatierung. Diese Quellintegration
liefert keine neue Main-Hostqualifikation: Native Main-Hostausführung ist NOT_RUN.
Die obigen 330 HTTP-Anfragen / 312 Transaktionen / 1.428 Events / 312 normalen
P5-Cleanups behalten ihre tatsächlichen isolierten Runtime-Quellenpaare. Die
vollständige Profilabnahme bleibt bei 0/10. Frühere Absätze über ausschließlich
Prefork oder abgewiesene Thread-MPMs in der erhaltenen Historie beschreiben ihre
aufgezeichneten Stände, nicht den integrierten Caller-Vertrag.
