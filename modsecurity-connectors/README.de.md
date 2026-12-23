# modsecurity-connectors

**Sprache:** [English](README.md) | Deutsch

Die Rust-Migration umfasst zehn Host-Profile. Das Root-`Cargo.toml` führt die
Connector-Crates als Workspace-Member. Die Tabelle erfasst den Stand der
Rust-Adapter und die Voraussetzungen für die Host-Anbindung.

Die unten genannten Host-Läufe sind historische Ergebnisse der Übergabe vom
2026-12-20, keine neue Abnahme späterer Änderungen. Native Apache-/NGINX-Exports
bleiben Gerüste; eine kompilierte `cdylib` belegt kein ladbares Host-Modul.
Das separate Crate `ext_authz` ist ein experimenteller Prototyp und ersetzt
weder den Composite-Dienst noch einen Nachweis der Produktionsreife.

| Crate | Host-Profil | Aktueller Stand |
| --- | --- | --- |
| `engvoyext_proc` | Envoy ext_proc (gRPC) | Native gRPC-Tests und begrenzte echte Envoy-TLS/H1-Tests bestehen. Vollständige Host-/Protokollparität bleibt offen. |
| `engvoyext_proc` | Envoy ext_authz (gRPC-Composite) | P1/P2-Autorisierung, danach Response-ext_proc auf derselben Rust-Transaktion. Frische Envoy-Host-Abnahme und separate HTTP-/MRC1-Dienstübernahme bleiben offen. |
| `apache` | Apache-httpd-Modul | Native Prefork-Hooks/-Filter und Bereichs-Merging implementiert; begrenzte H1-Nachweise. Vollständige Host-/MPM-/Konfigurationsparität bleibt offen. |
| `haproxy` | HAProxy HTX | Native direkte Core-Engine und separate Response-Companion-Callbacks. Begrenzte echte Host-Lanes bestehen; vollständige Profilabnahme bleibt erforderlich. |
| `haproxy` | HAProxy SPOE/SPOP | Gemeinsame Runtime, MRC1 auf ursprünglichem Kontext und optionaler nativer HTTP/1-Observer. Echte Host-Fixtures prüfen 45 HTTP/45 native Kontexte/220 Originalevents; vollständige Profilabnahme bleibt erforderlich. Die Request-Diagnose bleibt separat. |
| `lighttpd` | lighttpd gepatcht | Optionales echtes ABI-2-Rust-Plugin, gemeinsame native Core-Ownership und Request-/Response-/Body-/Abort-/Reset-Callbacks. Begrenzte H1-Lane besteht; vollständige Profilabnahme bleibt erforderlich. |
| `lighttpd` | lighttpd stock/Sidecar | Gemeinsame Runtime/CLI, privater Request-Spool, fortlaufende HTTP/1.1-Responses, beobachtete Schreibvorgänge und Receipts. Volle lighttpd-Host-/Differenz-/Last-/Mehrkernabnahme offen. |
| `nginx` | NGINX-HTTP-Modul | Native Registrierung, Hooks und Filter implementiert; begrenzte H1-Nachweise. Vollständige Protokoll-/Hostparität bleibt offen. |
| `traefik` | Traefik native UDS | MSE1-CLI mit gemeinsamer Runtime und native Komponentenprüfungen bestehen; Go-Middleware bleibt erhalten. Volle Traefik-Host-Abnahme ist offen. |
| `traefik` | Traefik forwardAuth | Echter asynchroner Controller/CLI, privates MTP1/MRC1 und begrenzte Go-Interoperabilität bestehen. Volle Startup-/Hostparität bleibt offen. |

Core erzwingt `#![forbid(unsafe_code)]` und verwendet `zeroize` für Speicherlöschung.
`NativeOps` verbietet ebenfalls unsafe. `LoadedEngine` bleibt Nicht-Send/Nicht-Sync;
Compile-fail-Tests schützen die Besitzerbindung. libModSecurity-FFI und native
Host-Zeigeroperationen bilden getrennte Prüfgrenzen. Es wird nicht behauptet, dass
workspaceweit jeder Connector unsafe-frei oder vollständig integriert sei.

## Gemeinsame Runtime

`NativeOps` implementiert `RuntimeOps` und `Ops`. Die generische Core-Runtime
bietet P1–P4-Verarbeitung, Streaming/EOS, Response-Commit, beobachtete Host-Aktionen,
Abbruch, Timeout, Logging, Finalisierung und Snapshots. Die Live-Companion-Registry
behält dieselbe Transaktion über den Request-/Response-Handoff mit getrennten
Pending-/Gesamtgrenzen, einmaligen Capabilities, Preclaim, TTL und Shutdown.
Engine-Callbacks und Cleanup laufen außerhalb des Registry-Mutex. MRC1-
Serververbindungen und ein privater Listener verwenden nun diese Live-Leases,
mit Peer-Prüfung, begrenzten Frames/Deadlines, Verbindungsaufnahme und
inodenbezogenem Cleanup. Die gemeinsame Request-Autorisierung verwendet echte
P1/P2 und behält Antwortbesitz bis zum vollständigen Schreiben, mit Rücknahme
bei Fehler. Der begrenzte HTTP-Parser erhält URI-/Host-/Versionsbytes;
Loopback-TCP-Adapter/-Listener verwenden echte Endpunkte, absolute I/O-Deadlines
und begrenzte Zulassung. Traefiks ForwardAuth-Controller/CLI, MSE1-Dienst,
Envoys nativer ext_proc-Besitzer und stock-lighttpd-Sidecar verwenden diese Runtime. Weitere Adapterübernahme, begrenzte Mehrkern-Worker
und vollständige Host-Abnahme bleiben offen. Historische Hostberichte
zertifizieren diese lokalen Änderungen nicht.

## Envoy ext_proc

`engvoyext_proc` nutzt die offiziellen Envoy-Protos über `envoy-types` 0.8 und
`tonic` 0.14. Genau einen nicht leeren Eingang wählen:
`ENGVOYEXT_PROC_RUNTIME_CONFIG` (gemeinsame Runtime-Konfiguration) oder
`ENGVOYEXT_PROC_RULES_FILE` (erhaltener reiner Regeleinstieg). Tatsächliche Core
Runtime/RuntimeTransaction und native Regeln bleiben auf einem eigenen
Besitzerthread mit einer Transaktion pro zugelassenem Processing-Stream.
Der bisherige Einstieg behält Streaming-Bodies, `phase4_mode=off` und
`x-request-id`. Konfiguration, Operator-Provenienz, Grenzen und Nachweisumfang
stehen im [Envoy-Diensthandbuch](engvoyext_proc/README.de.md).

- Header-Werte werden aus `raw_value` gelesen, dem Feld, das Envoy füllt;
  `value` dient als Rückfall für andere Sender.
- Der native Dienst verarbeitet Request-Header und -Body (P1–P2), dann
  Response-Header und -Body (P3–P4). Bis zur Freigabe der Response-Header
  führt eine eingreifende Entscheidung zu einer `ImmediateResponse`
  mit einem Status aus der Common-Block-Status-Tabelle.
- Die Transaction-ID geht als dynamische Metadaten (`msconnector` /
  `transaction.id`) mit, im Continue- und im Block-Pfad. Envoy übernimmt sie
  nur, wenn `metadata_options.receiving_namespaces.untyped` den Namensraum
  `msconnector` enthält.
- Request-Bodies dürfen streamen oder gepuffert sein; Response-Bodies müssen
  streamen. Envoys Verarbeitungsmodus an die tatsächliche Runtime-Konfiguration
  anpassen. Die [Envoy-Streaming-Vorlage](../connectors/envoy/config/envoy-ext-proc-streaming.yaml.in)
  liefert `STREAMED`-Modi und benötigte Request-Attribute. Der native Ablauf
  braucht geordnete Phasen und erklärtes EOS oder Trailer; vorgemerkte native
  Append-Entscheidungen erfinden kein EOS. Beobachtete Nachrichten bleiben
  unbeantwortet. Späte Regeln liefern RPC-Continue unter Off/Safe und gRPC
  `ABORTED` unter Strict. Nativer Response-Reject bleibt auch unter Safe
  terminal. Diese RPC-Ausgänge beweisen kein tatsächliches Downstream-HTTP-
  Schreiben, Reset oder Host-Aktion; volle Envoy-Host- und physische späte
  Durchsetzungsabnahme bleiben offen.
- `ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS` legt das gemeinsame Limit über alle
  gRPC-Verbindungen fest (Standard 64, Obergrenze 128). Ist das Limit erreicht,
  lehnt der Dienst einen neuen Stream mit `RESOURCE_EXHAUSTED` ab, bevor er
  dessen Zustand anlegt. Ein beendeter oder abgebrochener Stream gibt seinen
  Platz frei.
- `ENGVOYEXT_PROC_STREAM_IDLE_TIMEOUT_MS` (Standard `30000`) begrenzt jedes
  Warten auf Envoy. `ENGVOYEXT_PROC_STREAM_MAX_LIFETIME_MS` (Standard `300000`)
  setzt die Deadline ab Zulassung. Die frühere Deadline beendet den RPC mit
  `DEADLINE_EXCEEDED` und gibt seinen Platz frei. Alle drei Einstellungen
  erwarten positive Ganzzahlen.
- Das Binary lauscht auf `ENGVOYEXT_PROC_LISTEN` (Standard `127.0.0.1:9903`,
  unverschlüsselt, ohne Authentifizierung), nimmt Nachrichten bis
  `ENGVOYEXT_PROC_MAX_MESSAGE_BYTES` an (Standard 4 MiB), nutzt TCP- und
  HTTP/2-Keepalive und beendet sich bei SIGTERM und SIGINT geordnet.

Die bisherigen Connector-Implementierungen in `../connectors/` sind die
Verhaltensreferenz für ihren Ersatz in Rust. Die Migration umfasst alle zehn
logischen Profile einschließlich der nativen Host-Module und separaten
Dienste. Eine bisherige Implementierung wird entfernt, sobald der Rust-Ersatz
gleichwertiges Verhalten im zugehörigen Host-Profil nachgewiesen hat.

Für Envoys gRPC-Composite-Konfiguration den Loopback-Dienst mit
`ENGVOYEXT_PROC_COMPOSITE=1` starten. Beide Filter verwenden den Listener der
[Composite-Vorlage](../connectors/envoy/config/envoy-ext-authz-composite.yaml.in).
Envoy erhält den einmalig verwendbaren Lease in den untypisierten
Filtermetadaten. Dieselbe native Transaktion prüft anschließend die Antwort.
Eine terminale Autorisierungsantwort verwendet einen eigenen Marker und
hält keinen Response-Lease.
Die bestehende einmalige Zuordnung bleibt erhalten; kanonischer Core-ext_authz-
Registry-/Lease-Besitz und der separate HTTP-Dienst bleiben Migrationsarbeit.

## Traefik native UDS

```sh
TRAEFIK_ENGINE_SOCKET=/absolute/path/to/private/engine.sock \
TRAEFIK_ENGINE_RULES_FILE=/absolute/path/to/modsecurity.conf \
TRAEFIK_ENGINE_PHASE4_MODE=safe \
  "$CARGO_TARGET_DIR/debug/traefik_engine_service"
```

Das [lokale Plugin](../connectors/traefik/config/traefik-native-middleware-dynamic.yaml)
muss denselben Socket-Pfad und P4-Modus verwenden. Traefik und Engine müssen
unter demselben Benutzer laufen. Das kanonische Socket-Verzeichnis muss
diesem Benutzer gehören, Modus `0700` haben und unter geschützten
Verzeichnissen liegen. Die Engine prüft den Peer und entfernt bei Ende nur
ihren eigenen Socket. Der Dienst unterstützt außerdem die ausdrückliche
Konfigurations-/Serve-CLI und gemeinsame Runtime-Events;
siehe [MSE1-Befehle und begrenzte Nachweise](traefik/README.de.md#mse1-dienst-mit-gemeinsamer-runtime).
Safe-/Strict-Wire-Bestätigungen sind geprüft. Echter Traefik-Host/physische späte
Aktion und volle Konfigurations-/CLI-/Fehler-/Lastparität bleiben offen.

## Bauen und testen

`modsecurity-rs` benötigt mindestens die API von **libModSecurity v3.0.18**;
sein Build verweigert ältere Versionen. Aktuell gepinntes GitHub-SDK ist
**v3.0.19**. Den Build auf dieses Release zeigen lassen:

```sh
MODSECURITY_INCLUDE_DIR=<prefix>/include MODSECURITY_LIB_DIR=<prefix>/lib \
OUTPUT_ROOT=<absolute path outside the checkout> make test-rust
```

`make test-rust` führt `ci/tools/run-rust-tests.sh` aus: die rustfmt-Prüfung,
die Workspace-Tests mit dem libModSecurity-Backend, `cargo doc` mit Warnungen
als Fehler, clippy, sofern installiert (sonst als übersprungen gemeldet;
`CLIPPY=require` macht es verpflichtend), und die Tests mit dem Mock-Backend.
Die Mock-Hälfte umfasst FFI und HAProxy-Demonstration sowie die erwartete
Ablehnung gemischter oder fehlender Backends. `MODE=engine` oder `MODE=mock` führt nur eine
Hälfte aus. Cargo schreibt seine Build-Ausgabe unterhalb von `OUTPUT_ROOT`.
Cargo direkt aufzurufen funktioniert ebenfalls:

```sh
CARGO_TARGET_DIR=<external build root> cargo test --workspace --locked
```

Mit der SDK-Konfiguration von oben lassen sich alle Targets bauen und der
Envoy-ext_proc-Dienst starten:

```sh
export MODSECURITY_INCLUDE_DIR=/absolute/path/to/sdk/include
export MODSECURITY_LIB_DIR=/absolute/path/to/sdk/lib
export CARGO_TARGET_DIR=/absolute/path/to/external-build
cargo build --locked --workspace --all-targets
ENGVOYEXT_PROC_RULES_FILE=/absolute/path/to/modsecurity.conf \
  "$CARGO_TARGET_DIR/debug/engvoyext_proc"
```

`CARGO_TARGET_DIR` muss auf ein externes Verzeichnis zeigen. Der Workspace
baut außerdem `haproxy_modsecurity_spoa`, `haproxy_spop_request`, `lighttpd_stock_sidecar` und
`traefik_engine_service` und `traefik_forwardauth_service`. Diese Binaries
teilen die native Engine-Anbindung. Apache und NGINX liefern auch native
Rust-Modulartefakte mit begrenzten Host-Nachweisen; volle Profilabnahme bleibt offen.

## Stock-lighttpd-Sidecar

```sh
LIGHTTPD_STOCK_LISTEN=127.0.0.1:8081 \
LIGHTTPD_STOCK_UPSTREAM=127.0.0.1:8082 \
LIGHTTPD_STOCK_RUNTIME_CONFIG=/private/lighttpd/runtime.conf \
  "$CARGO_TARGET_DIR/debug/lighttpd_stock_sidecar"
```

Genau einen nicht leeren Eingang `LIGHTTPD_STOCK_RUNTIME_CONFIG` oder den
erhaltenen `LIGHTTPD_STOCK_RULES_FILE` wählen. Die echte Core-Runtime besitzt
native P1-P5, Konfiguration, Identität und Cleanup. Der Sidecar nimmt HTTP/1.1
auf Loopback an und verbindet sich mit einem festen Loopback-Origin. Ein
festgehaltener privater 0700-Spool reserviert Request-Dateiplatz vor Prüfung/
Wiedergabe; Responses fließen in 2 KiB-Blöcken mit beobachtetem Schreib-Commitment
und P4 am EOS. Späte Off-/Safe-Regeln laufen weiter; Strict/natives Reject
können Framing nach bereits angekommenen Nutzdaten stoppen. CLI und optionale
Receipts aus finalen Snapshots sind vorhanden. HTTP-Upgrades und Trailer werden
nicht unterstützt. Volle Host-/Differenz-/Fehler-/Last-/Mehrkernabnahme bleibt offen.
Die [Stock-Sidecar-Anleitung](lighttpd/README.de.md)
beschreibt Einstellungen, Programmtests und genaue Abnahmegrenzen. Frühere
Sidecar-Reverse-Proxy-Tests sind von heutigen nativen Apache-/NGINX-Modulnachweisen getrennt.

## HAProxy-Dienst mit gemeinsamer Runtime und SPOP/MRC1

`haproxy_modsecurity_spoa --config PATH --listen 127.0.0.1:PORT
--companion-socket PATH` führt kanonisches `haproxy-spoe-spop`-P1/P2 aus und
behält denselben nativen Kontext für private MRC1-P3/P4/Cleanup. Das ACK behält
ein unbeanspruchtes Handle bis zum vollständigen Socket-Schreiben, ohne
physische HTTP-Ausgabe zu behaupten. Das unveränderte Profil verweigert Strict
beim Start; Off/Safe und native Body-Limit-Protokollergebnisse bleiben getrennt.
Die [HAProxy-Anleitung](haproxy/README.de.md) beschreibt exakte Grenzen für
vollständige Samples, Credentials, CLI, Quoten/Deadlines und Abnahme.
Das optionale Feature `native-htx` liefert echte HTTP/1-Response-Callbacks; exakter
Host-Build und Grenzen stehen in der Anleitung. Reine HTX-Engine-Verarbeitung,
volle Betriebskompatibilität und vollständige Host-/Lastabnahme bleiben erforderlich.

## HAProxy-SPOE-Dienst für Requests

```sh
HAPROXY_SPOP_REQUEST_LISTEN=127.0.0.1:18190 \
HAPROXY_SPOP_REQUEST_RULES_FILE=/absolute/path/to/modsecurity.conf \
  "$CARGO_TARGET_DIR/debug/haproxy_spop_request"
```

SPOP 2.0 auf Loopback mit `check-request` und vollständigem Request-Sample
mit fester Länge konfigurieren. Die
[Framework-Request-Fixture](../modules/ModSecurity-test-Framework/connector_suite/adapters/haproxy/harness/i12_spop_host.py)
enthält die Argumente. Das Frontend muss die Transaktion als gesperrt
initialisieren und den ACK-Status sowie die Block-Variable auswerten, auch
wenn der Agent ausfällt. Die Frame-Grenze muss zum HAProxy-Puffer passen. Der
Host-Test prüfte Allow und regelbasierte Sperren in P1 und P2.
Die Diagnose bleibt requestseitig; separater Runtime-Dienst und nativer Observer
stellen die oben beschriebene Companion-Route bereit.

Der Build-Adapter beachtet die Framework-Vertragsvariablen
`MODSECURITY_INCLUDE_DIR` und `MODSECURITY_LIB_DIR`, versucht danach
`pkg-config` und zuletzt die Systemverzeichnisse. Ist `MODSECURITY_LIB_DIR`
gesetzt, trägt er dieses Verzeichnis zusätzlich als Laufzeit-Suchpfad ein,
sodass die Binaries die Bibliothek laden, gegen die sie gelinkt wurden. Ohne
SDK wird der Wrapper mit dem Mock-Backend getestet:

```sh
cargo test -p modsecurity-rs -p modsecurity-connector-haproxy --no-default-features --features mock --locked
```

`engine` und `mock` schließen sich aus. Nicht über `--all-features` kombinieren;
jedes Backend getrennt bauen/testen. Finale Linux-Artefakte erhalten SDK-
Laufzeitpfade über Cargo-Metadaten und eigene Buildskripte
([ADR-004](../docs/decisions/ADR-004-rpath-and-zeroize.de.md)).
