# Natives Rust-Apache-Modul

**Sprache:** [English](README.md) | Deutsch

Die Crate exportiert den echten Datendeskriptor `security3_module`. Der aktuelle
Kandidat unterstützt Server-/VHost- und Directory-/Location-Policies mit Prefork.
Thread-MPMs Worker/Event und dynamische .htaccess-Policies werden ausdrücklich abgewiesen. Das ist begrenzte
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
rtk bypass cargo build --locked -p modsecurity-connector-apache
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

Der Master parst Regeln in wiederverwendbare threadgebundene Fragmente und öffnet
private Event-Ziele vor Fork/Rechtewechsel. Apache mergt Verzeichnis-Policies
zur Request-Zeit; ein Request-Ruleset mergt Server- und eindeutige geerbte
Fragmente geordnet, ohne Regel-/Event-Pfade erneut zu öffnen. Alle konfigurierten
Event-Ziele eines anwendbaren Server-/Global-Scopes müssen bei aktiviertem
Scope die privaten Dateiprüfungen beim Start bestehen. Explizites Off verhindert
Request-Transaktionen; ein Child kann Inspektion erneut aktivieren. Ein fehlender
nativer Directory-Merge scheitert geschlossen statt auf Serverregeln zurückzufallen.
Ein aktivierter Server/VHost benötigt nach aktueller Core-Validierung weiterhin
eine eigene Regelquelle; ausschließlich in Verzeichnissen definierte Regeln
benötigen gesonderte Qualifikation.

Rc/Weak und self_cell halten native Handles auf ihrem Prefork-Besitzerthread/-
prozess. Ein APR-Request-Cleanup besitzt genau einen Rust-Kontext. P1 beginnt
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

Framework-Profil `apache-rust-native-prefork-h1` prüft tatsächliches Modulladen,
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

Vollständige Directory-/Regex-/VHost-Kombinationen, .htaccess-Unterstützung, Worker-/Event-Besitz, normale interne
Redirects und eigene ErrorDocuments, Subrequests, sämtliche Eingabe-/Filtermodi,
Streaming-/Limitfehler, Abbruch, vollständige Audit-/Fehlerlog-Weiterleitung,
ID-Ausdrücke, TLS/H2, breite Differential-/Sanitizer-/Fuzz-/Mutations-/Last- und
Langzeit-Ressourcenabnahme bleiben offen. Keine Referenzimplementierung wird
entfernt und keine vollständige Produktionsreife behauptet.
