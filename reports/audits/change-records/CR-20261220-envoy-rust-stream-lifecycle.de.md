# Change Record: CR-20261220-envoy-rust-stream-lifecycle

**Sprache:** [English](CR-20261220-envoy-rust-stream-lifecycle.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261220-envoy-rust-stream-lifecycle |
| Datum (UTC) | 2026-12-20 |
| Basis-Revision | `f6804b6f6ac5c472fcde09735faa4cbafbc8a87d` |

## Motivation und Problemstellung

Envoys gRPC-Stream-Zulassung, Empfangs-Deadlines und Verarbeitung beobachteter Request-Header aus dem Go-Adapter in den Rust-Connector portieren. Der bisherige Rust-Handler nahm Streams ohne dienstweites Limit an und übersprang den Header-Inspector bei beobachteten Anfragen.

Die Migration mit Host- und Wire-Adaptern für acht der zehn Profile fortsetzen. Jeder Ersatz braucht seine eigene Host-Abnahme vor dem Entfernen der bisherigen Implementierung.

## Akzeptanzkriterien

Das Limit gilt über getrennte Verbindungen hinweg und gibt Plätze bei EOF und Timeout frei. Die frühere Deadline meldet `DEADLINE_EXCEEDED`. Beobachtete Header erreichen den Inspector einmal und der Stream unterdrückt die Antwort. Die Konfiguration weist ungültige Ganzzahlen beim Start ab.

Die portierten Host-Mapper und Codecs gegen das Altverhalten prüfen. Alle Connector-Crates verbieten `unsafe` beim Kompilieren. Gültige SPOP- und MSE1-Frames mit der C-Ausgabe vergleichen.

## Implementierungsentscheidung und Begründung

Envoy ext_proc, der Stock-lighttpd-Sidecar und der HAProxy-SPOP-Dienst für
Requests teilen die transportneutrale libModSecurity-Anbindung. Die
Request-Abbildung und Umsetzung der Entscheidung bleiben bei den
Transporten. Core und nativer FFI-Code werden über ihre vorhandenen APIs
verwendet.

Der Stream-Zustand besitzt eine Tokio-Semaphor-Reservierung. Beim Nachrichtenempfang gilt die frühere Leerlauf- oder Gesamtdauergrenze. Das bisherige Konfigurationsbeispiel liefert die Standards 64 Streams, `30000` ms Leerlauf und `300000` ms Gesamtdauer bei der bisherigen Obergrenze von 128. Der Inspector leiht die Request-Header aus der Wire-Nachricht. Andere beobachtete Nachrichten bleiben unbeantwortet.

Apache, NGINX, HAProxy HTX und gepatchtes lighttpd verwenden die gemeinsamen Mapper-Verträge. Stock-lighttpd klassifiziert Upstream-Responses. SPOP- und MSE1-Framing liegen in den jeweiligen Connectoren. Der Traefik-Reader unterscheidet EOF zwischen Frames von einem unvollständigen Frame. Envoy ermittelt Authority, Methode und Original-Target aus den Request-Headern.

## Geänderte Dateien

- `modsecurity-connectors/engvoyext_proc/build.rs`, `src/native/` und `tests/native_grpc.rs` binden das Binary an die bestehenden Core-Phasen-Callbacks und den sicheren Engine-Wrapper an.
- `modsecurity-connectors/native-engine/`, `lighttpd/src/bin/lighttpd_stock_sidecar.rs` und `haproxy/src/{bin/haproxy_spop_request.rs,spop/diagnostic.rs}` teilen die Anbindung und ergänzen zwei Host-Transporte.

- `modsecurity-connectors/engvoyext_proc/Cargo.toml`, `src/main.rs`, `src/lib.rs`, `src/server.rs`
- `modsecurity-connectors/engvoyext_proc/tests/grpc.rs`, `tests/service.rs`
- `Cargo.lock`, `modsecurity-connectors/engvoyext_proc/src/request_head.rs`
- Crate-Quellen und Manifeste unter `modsecurity-connectors/apache`, `modsecurity-connectors/nginx`, `modsecurity-connectors/haproxy`, `modsecurity-connectors/lighttpd` und `modsecurity-connectors/traefik`
- `modsecurity-connectors/README.md`, `modsecurity-connectors/README.de.md`, `docs/AI-HANDOFF.md`, `docs/AI-HANDOFF.de.md`
- Lokaler Migrationsplan und Fortschrittsprotokoll sowie dieses Change-Record-Paar

## Ausgeführte Befehle

- `cargo build --offline --locked --workspace --all-targets` bestand gegen libModSecurity 3.0.18.
- `cargo build --offline --locked --workspace --release` bestand mit den drei Host-Binaries.
- `cargo test --offline --locked --workspace --exclude modsecurity-core` bestand mit 34 Connector- und 20 FFI-Tests. Die beiden nativen gRPC-Fälle starteten das Binary mit gültigen und ungültigen Regeln. Der getrennte Core-Lauf bestand 453 von 455 Tests. Zwei Tests scheiterten bei `chown` mit `EINVAL` in der Sandbox mit nur einem gemappten Benutzer.
- `cargo test --offline --locked --package modsecurity-connector-envoy-ext-proc` bestand 19 Tests. Der Regressionstest für beobachtete Header schlug vor der Handler-Änderung fehl.
- Der spätere Lauf `cargo test --offline --locked --no-fail-fast` über alle sechs Connector-Crates bestand 32 Tests. Die erste Apache-Testanfrage scheiterte mit `missing client endpoint`. Die Testdaten wurden an den vorhandenen Vertrag angepasst.
- `cargo fmt --package modsecurity-connector-envoy-ext-proc -- --check` und das auf den Änderungssatz begrenzte `git diff --check` bestanden.
- `RUSTDOCFLAGS=-Dwarnings cargo doc --offline --locked --no-deps --package modsecurity-connector-envoy-ext-proc` bestand.
- Rustfmt und `RUSTDOCFLAGS=-Dwarnings cargo doc --offline --locked --no-deps` bestanden für alle sechs Connector-Crates.
- `cmp -s c.out rust.out` bestand für 4.096 SPOP- und acht MSE1-Frames mit 266.555 Bytes pro Implementierung. Der Harness verwendete die extrahierten C-Frame-Funktionen und die Rust-Codecs.
- Das Binary wies alle neun Prüfungen mit `0`, `-1` und `text` für die drei neuen Einstellungen ab. Eine lokale Prüfung glich technische Literale und relative Links in beiden Dokumentationspaaren ab.
- `make check-bilingual-docs check-doc-links` scheiterte am Python-Pin 3.15.2. Die Diagnoseläufe mit Python 3.15.3 erreichten beide Framework-Prüfungen, die den Checkout als Connector-Produkt-Checkout ablehnten.

## Security-Auswirkung

Der Adapter begrenzt aktive Verarbeitungsstreams und die Wartezeit auf eingehende Nachrichten. Im Beobachtungsmodus unterdrückt er die Antwort auch bei einer eingreifenden Entscheidung des Inspectors.

Die Adapter prüfen Frame-Längen vor dem Zugriff auf die Nutzlast. Die Connector-Crates verbieten `unsafe` beim Kompilieren. FFI und Core-Speicherlöschung enthalten noch bestehendes `unsafe`.

## Runtime-Evidence

Der generierte gRPC-Client verwendete den Rust-tonic-Dienst über Loopback. Die Tests prüften getrennte Verbindungen, Überlast, EOF, beide Deadline-Ursachen und die Wiederverwendung des freigegebenen Platzes. Das native Binary wertete zusätzlich Regeln in allen vier Phasen aus. Ein echter Envoy 1.40.2 mit der Streaming-Vorlage lieferte HTTP 403 für P1, P2 und P3 sowie HTTP 200 für eine erlaubte Anfrage und eine Folgeanfrage. Das native Audit-Log enthält den P4-Treffer.

Der Stock-lighttpd-Sidecar bestand 18 HTTP/1.1-Fälle mit echtem lighttpd
als Origin, direkt sowie über Stock-Apache und -NGINX. Jede Route lieferte
403 für getrennte P1–P4-Entscheidungen und 200 für die erlaubte Anfrage und
die Folgeanfrage. Origin-Zugriff und native Audit-Regel-IDs wurden pro Anfrage
geprüft. HAProxy erlaubte beziehungsweise sperrte echte Anfragen im bisherigen
reinen Request-Profil über den SPOP-Agenten, auch bei einer weiteren
untätigen SPOP-Verbindung.

Die nachfolgenden Hostläufe über HTTP/1.1, HTTP/2 und HTTP/3 bestanden für
Envoy ext_proc, Envoy gRPC-Composite, Traefik native UDS, HAProxy SPOP für
Requests und das NGINX-Sidecar-Frontend. Apache bestand HTTP/1.1 und
HTTP/2 im separaten Sidecar-Profil. Der Composite-Dienst hält dieselbe
native Transaktion über Request- und Response-Filter. Der Traefik-UDS-Dienst
verwendet das vorhandene Go-Hostplugin und prüfte den Commit-Modus `safe`.

## Bekannte Einschränkungen

Das native Binary braucht `ENGVOYEXT_PROC_RULES_FILE` und verwendet einen Engine-Thread. Sein nachgewiesener Hostpfad verwendet geordnete `STREAMED`-Ereignisse über HTTP/1.1 mit TLS. P4 verwendet nach Freigabe der Response-Header den bisherigen Modus `off`. Ein dauerhaft blockierter nativer Aufruf kann das Ende des Workers verzögern. Die Audit-Finalisierung bei Abbruch ist offen.

## Verbleibende Risiken

Der vollständige Ersatz setzt Parität pro Host-Profil voraus. Apache und
NGINX brauchen weiterhin native Module. Der Stock-Sidecar puffert Bodys und
weist Trailer zurück. Die HAProxy-Response-Verarbeitung und der native
Audit-Abschluss für eine erlaubte Anfrage im reinen Request-Profil stehen
aus.

Envoy ext_authz und Traefik forwardAuth benötigen denselben noch offenen HTTP-Autorisierungsdienst und Response-Companion-Lebenszyklus. Die bisherigen Pfade dienen weiterhin als Referenz für das vollständige Host-Verhalten.

## Nicht ausgeführte Prüfungen mit Begründung

Clippy fehlt in der lokalen Toolchain. Der Envoy-Lauf deckt ein Profil ab. H2, H3, weitere Body-Modi, späte Host-Eingriffe und die CI-Prüfung mit Rust 1.88 stehen aus.

## Finaler Diff- und Review-Status

Der betroffene Diff und die Lebensdauer des Stream-Zustands wurden geprüft. Die Ergebnisse beziehen sich auf den lokalen Arbeitsbaum und den Envoy-gRPC-Adapter.
