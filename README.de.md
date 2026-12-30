# ModSecurity Connector

**Sprache:** [English](README.md) | Deutsch

Rust-Neuschreibung des ModSecurity-Connectors. Der Connector übergibt
HTTP-Transaktionen eines Hosts (Proxy oder Webserver) an libModSecurity und
setzt die Entscheidung der Engine in eine Aktion um, die der Host ausführen
kann.

**Aktueller Stand:** Die Rust-Crates portieren die gemeinsame Common-C-Schicht
mit dem C-Verhalten als Portierungsvertrag (letzter vollständiger C-Stand:
`f6804b6f`). C-Dateien mit vollständigem Port sind entfernt.
[`common/`](common) enthält nur noch die noch nicht vollständig portierten
Einheiten als Vorlagen: Runtime-Kern, MRC1-Response-Companion-Transport und
-Client, HTTP-Authorization-Service und JSONL-Event-Writer. Sie bauen nicht
mehr. Die früheren
C/Go-Host-Connectoren bleiben in [`connectors/`](connectors) als Vorlage für
ihre Rust-Neuschreibung; sie bauen nicht mehr. Jeder Host hat ein Rust-Crate
unter `modsecurity-connectors/`; noch kein Host-Connector ist funktionsfähig
(das Envoy-ext_proc-Crate ist ein Protokollgerüst ohne libModSecurity, die
anderen sind Gerüste).

## Workspace

| Crate | Zweck |
| --- | --- |
| [`modsecurity-rs`](modsecurity-rs) | FFI-Anbindung an libModSecurity ≥ 3.0.18 (RAII-Handles, Sperre für gemeinsamen Zustand, Mock-Backend in reinem Rust) |
| [`modsecurity-core`](modsecurity-core) | Port der Common-Schicht: Konfigurations-Parser, Request-/Response-Mapping-Verträge, Entscheidungen, Events, Transaktionsvertrag, Engine-Hülle (generisch über den Trait `Ops`) und die Runtime-Teile ohne native Anbindung (MRC1-Response-Companion-Client) |
| [`modsecurity-connectors/engvoyext_proc`](modsecurity-connectors/engvoyext_proc) | Gerüst des Envoy-ext_proc-gRPC-Dienstes |
| `modsecurity-connectors/{apache,nginx,haproxy,lighttpd,traefik}` | Gerüste der übrigen Host-Connectoren; ihre C/Go-Vorlagen liegen in `connectors/<host>` |

Host-Connectoren sprechen direkt mit libModSecurity: Jedes Connector-Crate
implementiert die Engine-Operationen (`Ops`) über `modsecurity-rs`;
`modsecurity-core` bleibt unabhängig von der Engine.

## Bauen und testen

Voraussetzungen:

- Rust 1.90 (der Kanal aus [`rust-toolchain.toml`](rust-toolchain.toml)) mit
  rustfmt und clippy;
- das geprüfte libModSecurity v3.0.19 (API-Minimum v3.0.18), ausgewählt über `MODSECURITY_INCLUDE_DIR`
  und `MODSECURITY_LIB_DIR` (sonst pkg-config, dann die Systemverzeichnisse);
- ein absolutes `OUTPUT_ROOT` außerhalb des Checkouts für die Cargo-Ausgabe.

```sh
OUTPUT_ROOT=/var/tmp/modsecurity-connector \
MODSECURITY_INCLUDE_DIR=/opt/libmodsecurity/include \
MODSECURITY_LIB_DIR=/opt/libmodsecurity/lib \
LD_LIBRARY_PATH=/opt/libmodsecurity/lib \
make test-rust
```

`make test-rust` führt `cargo fmt --check`, die Workspace-Tests gegen
libModSecurity, `cargo doc` ohne zugelassene Warnungen, clippy
(`CLIPPY=require` macht es verpflichtend) und die Tests des Mock-Backends aus.

Der Workflow [`test-rust`](.github/workflows/test-rust.yml) baut das gepinnte
libModSecurity-Release (SHA-256 geprüft) und führt dieselben Prüfungen mit der
gepinnten Toolchain und mit stabilem Rust aus.

## Test-Framework

[`modules/ModSecurity-test-Framework`](modules/ModSecurity-test-Framework) ist
das getrennt versionierte Test-Framework. Rust-spezifische Adapter- und
Schutztests entstehen in seinem zugehörigen Branch. Der gewöhnliche Parent-
Gitlink bleibt eine unabhängige Revisionsauswahl; Framework-gestützte Jobs
brauchen Prüfungen am exakten gewählten Paar. Noch ist kein vollständiges
Connector-Profil abgenommen.

## Sicherheit und Lizenz

Schwachstellen bitte wie in [SECURITY.de.md](SECURITY.de.md) beschrieben
melden. Das Projekt steht unter Apache-2.0 ([LICENSE](LICENSE));
Drittanbieter-Hinweise stehen unter [licenses/](licenses/README.de.md).

## Dokumentation

Der [Dokumentationsindex](docs/README.de.md) führt zur Rust-Architektur,
zu Build- und Testbefehlen, Versionsquellen und offener Migrationsarbeit.
Englische und deutsche Fassungen werden gemeinsam gepflegt.
