# modsecurity-connectors

**Sprache:** [English](README.md) | Deutsch

Status: Rust-Migration in Arbeit; ein Connector-Gerüst, noch kein
produktiver Ersatz.

Jedes Host-Profil wird ein eigenes Crate unterhalb dieses Verzeichnisses. Die
Wurzel-`Cargo.toml` führt jedes Connector-Crate als Workspace-Mitglied; dieses
Verzeichnis selbst ist kein Crate.

| Crate | Host-Profil | Aktueller Stand |
| --- | --- | --- |
| `engvoyext_proc` | Envoy ext_proc (gRPC) | Gerüst. Noch keine Prüfung durch libModSecurity. Siehe unten. |

`engvoyext_proc` nutzt die offiziellen Envoy-Protos über `envoy-types` 0.8 und
`tonic` 0.14:

- Header-Werte werden aus `raw_value` gelesen, dem Feld, das Envoy füllt;
  `value` dient als Rückfall für andere Sender.
- Die Request-Header-Phase läuft über die Schnittstelle `RequestInspector`. Der
  Standard-Inspector ermittelt die Transaction-ID mit der portierten
  Common-Logik und liefert `Continue`; ein blockierender Inspector erzeugt eine
  `ImmediateResponse`, deren Status mit der Common-Block-Status-Tabelle
  normalisiert wird (`0` wird 403, ungültige oder nicht erlaubte Codes werden
  500).
- Die Transaction-ID geht als dynamische Metadaten (`msconnector` /
  `transaction.id`) mit, im Continue- und im Block-Pfad. Envoy übernimmt sie
  nur, wenn `metadata_options.receiving_namespaces.untyped` den Namensraum
  `msconnector` enthält.
- Body-Chunks erhalten eine Continue-Antwort. Im Modus `FULL_DUPLEX_STREAMED`,
  den Envoy in `protocol_config` der ersten Nachricht ankündigt, geht jeder
  Chunk unverändert als Streamed-Body-Antwort zurück, weil Envoy ihn nicht
  mehr vorhält.
- Nachrichten mit `observability_mode` und reine Flusskontroll-Nachrichten
  bleiben unbeantwortet; eine Nachricht ohne bekannten Request-Fall beendet den
  Stream mit `UNIMPLEMENTED`.
- Das Binary lauscht auf `ENGVOYEXT_PROC_LISTEN` (Standard `127.0.0.1:9903`,
  unverschlüsselt, ohne Authentifizierung), nimmt Nachrichten bis
  `ENGVOYEXT_PROC_MAX_MESSAGE_BYTES` an (Standard 4 MiB), nutzt TCP- und
  HTTP/2-Keepalive und beendet sich bei SIGTERM und SIGINT geordnet.

Die übrigen neun Host-Profile (Apache, NGINX, HAProxy HTX, HAProxy
SPOE/SPOP, Envoy ext_authz, Traefik native UDS, Traefik forwardAuth,
lighttpd gepatcht, lighttpd stock/Sidecar) haben noch kein Rust-Crate.

Die bestehenden C-, Go- und Python-Connectoren in `../connectors/` bleiben die
Produktimplementierung. Sie werden erst entfernt, wenn ein Rust-Connector
nachgewiesene Parität erreicht und die Entfernung ausdrücklich freigegeben ist.

## Bauen und testen

`modsecurity-rs` ist gegen **libModSecurity v3.0.18** geschrieben; sein Build
verweigert ältere Versionen. Den Build auf einen v3.0.18-Build zeigen lassen:

```sh
MODSECURITY_INCLUDE_DIR=<prefix>/include MODSECURITY_LIB_DIR=<prefix>/lib \
OUTPUT_ROOT=<absoluter Pfad außerhalb des Checkouts> make test-rust
```

`make test-rust` führt `ci/tools/run-rust-tests.sh` aus: die rustfmt-Prüfung,
die Workspace-Tests mit dem libModSecurity-Backend, clippy, sofern installiert
(sonst als übersprungen gemeldet; `CLIPPY=require` macht es verpflichtend), und
die Tests mit dem Mock-Backend. `MODE=engine` oder `MODE=mock` führt nur eine
Hälfte aus. Cargo schreibt seine Build-Ausgabe unterhalb von `OUTPUT_ROOT`.
Cargo direkt aufzurufen funktioniert ebenfalls:

```sh
CARGO_TARGET_DIR=<externes Build-Verzeichnis> cargo test --workspace
```

Der Build-Adapter beachtet die Framework-Vertragsvariablen
`MODSECURITY_INCLUDE_DIR` und `MODSECURITY_LIB_DIR`, versucht danach
`pkg-config` und zuletzt die Systemverzeichnisse. Ist `MODSECURITY_LIB_DIR`
gesetzt, trägt er dieses Verzeichnis zusätzlich als Laufzeit-Suchpfad ein,
sodass die Binaries die Bibliothek laden, gegen die sie gelinkt wurden. Ohne
SDK wird der Wrapper mit dem Mock-Backend getestet:

```sh
cargo test -p modsecurity-rs --no-default-features --features mock
```
