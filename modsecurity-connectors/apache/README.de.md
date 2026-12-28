# Natives Rust-Apache-Modul

**Sprache:** [English](README.md) | Deutsch

Die Crate exportiert den echten Datendeskriptor `security3_module`. Die aktuelle
Aufnahme akzeptiert erfolgreiche bekannte Prefork-/Worker-/Event-Threading-
Abfragen für Server-/VHost- und Directory-/Location-Policies. Dynamische .htaccess-
Policies werden ausdrücklich abgewiesen. Der neue Besitzerthread-Kandidat benötigt
noch seine eigene tatsächliche MPM-Hostqualifikation. Das ist begrenzte
H1-Integration, keine vollständige Apache- oder Gesamtmigrationsabnahme. Die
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
`modsecurity_event_run_id` und `modsecurity_engine_call_budget_ms`.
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

Die Ausgabeinspektion leiht APR-Daten-/Dateibuckets, erhält progressive Präfixe
und wertet P4 an EOS aus. Safe verlangt die exakte abgeschlossene, bereits
gebundene Regelentscheidung und erfasst akzeptierte Fortsetzung. Strict und Off
stoppen einen disruptiven späten Ausgang; technische Fehler/Limits dürfen nicht
zu Safe werden. Absichtlicher Transportstopp erhält die Regelursache. Host-
Ereignisse erhalten ausdrücklich unbekannten HTTP-Status als null; vorbereiteter
Status ist kein Übertragungsnachweis. Das synchrone Budget wird nach Rückkehr
geprüft und unterbricht die Engine nicht hart.

## Beobachtete Prüfung und offene Arbeit

Der Besitzerthread-Kandidat baut und besteht native Unit- sowie Clippy-Prüfungen
mit verbotenen Warnungen unter den vorhandenen physischen Rust-Tools 1.100.1 und
1.90.0. Die Unit-Prüfungen umfassen tatsächliches natives Allow/Deny, Fortsetzung
auf einem anderen Thread, genau einmaliges Cleanup sowie begrenzte Entscheidungen
bei voller Mailbox und Shutdown. Das sind Build-/Unit-Belege; der Kandidat
benötigt eigene Hostläufe an eingefrorenen Quellen. Ausdrückliche Nutzerfreigabe
aktiviert jetzt erfolgreiche bekannte Threading-Abfragewerte 0/1; fehlerhafte oder
unbekannte Abfragen bleiben abgewiesen. Der Runner behält sechs echte Prüfungen
ungültiger Konfigurationen und erfasst zwei MPM-Syntaxakzeptanzen ausschließlich
als Konfigurationsbelege mit Laufzeit NOT_RUN. Hier werden weder eine gemessene
Coverage noch eine neue MPM-Laufzeitqualifikation behauptet.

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
haben acht Konfigurationsablehnungen. Private Preflight-Prüfung im selben Kontext und
sauberer Abbau sind Pflicht. Siehe [Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.de.md).

Vollständige Directory-/Regex-/VHost-Kombinationen, .htaccess-Unterstützung, Worker-/Event-Hostqualifikation, normale interne
Redirects und eigene ErrorDocuments, Subrequests, sämtliche Eingabe-/Filtermodi,
Streaming-/Limitfehler, Abbruch, vollständige Audit-/Fehlerlog-Weiterleitung,
ID-Ausdrücke, TLS/H2, breite Differential-/Sanitizer-/Fuzz-/Mutations-/Last- und
Langzeit-Ressourcenabnahme bleiben offen. Keine Referenzimplementierung wird
entfernt und keine vollständige Produktionsreife behauptet.
