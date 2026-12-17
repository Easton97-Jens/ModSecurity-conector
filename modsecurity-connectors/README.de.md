# modsecurity-connectors

**Sprache:** [English](README.md) | Deutsch

Status: Rust-Migration in Arbeit; ein Connector-Gerüst, noch kein
produktiver Ersatz.

Jedes Host-Profil wird ein eigenes Crate unterhalb dieses Verzeichnisses. Die
Wurzel-`Cargo.toml` führt jedes Connector-Crate als Workspace-Mitglied; dieses
Verzeichnis selbst ist kein Crate.

| Crate | Host-Profil | Aktueller Stand |
| --- | --- | --- |
| `engvoyext_proc` | Envoy ext_proc (gRPC) | Gerüst. Nutzt die offiziellen Envoy-Protos über `envoy-types` 0.8 und `tonic` 0.14. Die Request-Header-Phase läuft über die Schnittstelle `RequestInspector`; der Standard-Inspector ermittelt die Transaction-ID mit der portierten Common-Logik und liefert `Continue`. Die übrigen Phasen liefern protokollkorrekte Continue-Antworten. Noch keine Prüfung durch libmodsecurity. |

Die übrigen neun Host-Profile (Apache, NGINX, HAProxy HTX, HAProxy
SPOE/SPOP, Envoy ext_authz, Traefik native UDS, Traefik forwardAuth,
lighttpd gepatcht, lighttpd stock/Sidecar) haben noch kein Rust-Crate.

Die bestehenden C-, Go- und Python-Connectoren in `../connectors/` bleiben die
Produktimplementierung. Sie werden erst entfernt, wenn ein Rust-Connector
nachgewiesene Parität erreicht und die Entfernung ausdrücklich freigegeben ist.

## Bauen und testen

```sh
OUTPUT_ROOT=<absoluter Pfad außerhalb des Checkouts> make test-rust
```

`make test-rust` führt `ci/tools/run-rust-tests.sh` aus: die rustfmt-Prüfung,
die Workspace-Tests mit dem libmodsecurity-Backend, clippy, sofern installiert
(sonst als übersprungen gemeldet; `CLIPPY=require` macht es verpflichtend), und
die Tests mit dem Mock-Backend. `MODE=engine` oder `MODE=mock` führt nur eine
Hälfte aus. Cargo schreibt seine Build-Ausgabe unterhalb von `OUTPUT_ROOT`.
Cargo direkt aufzurufen funktioniert ebenfalls:

```sh
CARGO_TARGET_DIR=<externes Build-Verzeichnis> cargo test --workspace
```

`modsecurity-rs` linkt standardmäßig die installierte libmodsecurity. Der
Build-Adapter beachtet die Framework-Vertragsvariablen
`MODSECURITY_INCLUDE_DIR` und `MODSECURITY_LIB_DIR`, versucht danach
`pkg-config` und zuletzt die Systembibliotheksverzeichnisse. Ohne SDK wird der
Wrapper mit dem Mock-Backend getestet:

```sh
cargo test -p modsecurity-rs --no-default-features --features mock
```
