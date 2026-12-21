# ADR-006: Projektweite Rust-Bibliotheksauswahl für gemeinsame Funktionalitäten

**Sprache:** [English](ADR-006-rust-library-selection.md) | Deutsch

## ID

ADR-006

## Status

accepted

## Date

2026-12-21

## Context

Die Rust-Migration benötigt gemeinsame Rust-Bibliotheken für alle Connector-Profile. Eine projekteigene Evaluierung der folgenden Crate-Gruppen wurde durchgeführt:

- **Runtime**: bytes, http, bitflags, num_enum, thiserror, scopeguard, smallvec, memchr
- **Sicherheit**: zeroize, secrecy, subtle, getrandom, cap-std, tempfile, ipnet
- **Transport**: rustix, socket2, tokio, tokio-util, hyper, hyper-util, http-body, http-body-util, httparse, tower, rustls
- **FFI**: bindgen, cbindgen, libloading, static_assertions, trybuild
- **Framework/Konfiguration**: serde, serde_json, toml, schemars, jsonschema, clap, tracing, tracing-subscriber, metrics, metrics-exporter-prometheus, arc-swap
- **Qualitätssicherung**: cargo-audit, cargo-deny, cargo-geiger, cargo-nextest, cargo-llvm-cov, cargo-mutants, cargo-fuzz, proptest, arbitrary, insta, loom, criterion, testcontainers

Der aktuelle `Cargo.lock` enthält bereits (direkt oder transitiv): bytes, http, bitflags, smallvec, memchr, zeroize, rustix, socket2, tokio, tokio-util, hyper, hyper-util, http-body, http-body-util, httparse, tower, tracing.

## Entscheidung

**Keine neuen Runtime-Abhängigkeiten hinzufügen.** Die bestehenden Abhängigkeiten decken alle funktionalen Anforderungen ab:

| Kategorie | Bestehende Lösung | Begründung |
|---|---|---|
| Fehlerbehandlung | Eigenes `Error` Struct (modsecurity-core::error) | `Error` ist ein reiner Daten-Container, kein `std::error::Error`. `thiserror` würde keinen Mehrwert bringen. |
| Enums (Phase, DecisionKind, ErrorCode) | Manuelle `#[repr(i32)]` + `from_raw()` | Exakte C-Discriminanten müssen beibehalten werden. `num_enum` würde die C-Kompatibilität nicht verbessern. |
| RAII-Cleanup | `Drop` + `OnceLock` | Bereits korrekt implementiert. `scopeguard` nicht notwendig. |
| Geheimdaten | `zeroize` + `secure_zero` | Bereits direkt verwendet (ADR-004). `secrecy` redundant. |
| Konstante-Zeit-Vergleiche | Nicht erforderlich | Keine kryptografischen Vergleiche im Connector-Code. |
| Zufallszahlen | `rustix::fill_random` | Bereits über `os::fill_random` verfügbar. `getrandom` redundant. |
| Dateisystem-Zugriff | `rustix`/`os` Modul | Bereits über Entscheidung 7 implementiert. `cap-std`/`tempfile` redundant. |
| IP-Adressen | Strings | Als Strings behandelt, keine `ipnet` nötig. |
| TLS | Vom Host bereitgestellt | NGINX/Apache/etc. stellen TLS. Connector benötigt kein eigenes `rustls`. |
| FFI-Bindings | Manuell in `modsecurity-rs` | Dokumentiert als manuelle Transkription (kein bindgen). |
| JSON-Events | Eigener Writer (`event.rs`) | Garantiert byte-exakte C-Kompatibilität. `serde_json` würde dies nicht verbessern. |
| Konfiguration | Manuelles Parsing | Proprietäres Format, kein TOML/JSON. |
| CLI | Nicht erforderlich | Connector-Crates haben keine CLI (Sidecars sind einfach). |
| Logging | `log` Crate | Ausreichend für Connector-Logging. `tracing` nicht nötig. |
| Metriken | Audit-Events | Über JSONL-Events ausgegeben. `metrics` nicht nötig. |
| Atomare Konfig | Nicht erforderlich | Konfiguration wird einmal geladen. `arc-swap` nicht nötig. |

**QA-Crates für CI hinzufügen** (nur CI, keine Runtime-Abhängigkeit):
- `cargo-audit`: Sicherheits-Scan von Abhängigkeiten (CI)
- `cargo-deny`: Lizenz- und Sicherheits-Richtlinien (CI)
- `cargo-geiger`: Unsicherer Code-Scan (CI)
- `cargo-nextest`: Schnellerer Test-Runner (CI)
- `cargo-llvm-cov`: Code-Coverage (CI)
- `cargo-mutants`: Mutant Testing (CI, ergänzt manuelle Mutant-Analyse)
- `cargo-fuzz`: Fuzz-Testing (CI)
- `proptest`: Property-based Testing (CI)
- `arbitrary`: Für Fuzz-Testing (CI)
- `insta`: Snapshot-Testing (CI)
- `loom`: Concurrency Testing (CI)
- `criterion`: Benchmarking (CI)

Nicht für CI aufgenommen: `testcontainers` (Integrationstests mit echten Hosts werden manuell durchgeführt).

## Alternativen

- **Alle geforderten Crates als Runtime-Dependency hinzufügen**: Abgelehnt. Würde redundante Abhängigkeiten, unnötige Abstraktionen und doppelte Implementierungen einführen.
- **serde für JSON-Events**: Abgelehnt. Der eigene Writer garantiert byte-exakte C-Kompatibilität, die `serde_json` nicht bietet.
- **num_enum für Enums**: Abgelehnt. Manuelle `from_raw()` Implementierungen gewährleisten exakte C-Discriminanten.

## Konsequenzen

- Positiv: Keine neuen Runtime-Abhängigkeiten, geringere Supply-Chain-Angriffsfläche, keine redundanten Abstraktionen.
- Positiv: Bestehende Abhängigkeiten (tokio, hyper, rustix, zeroize, etc.) sind bereits geprüft und im Lockfile fixiert.
- Negativ: QA-Crates müssen separat in die CI aufgenommen werden (kein Cargo.toml-Eintrag).
- Negativ: Manche Muster (z. B. serde-basierte Serialisierung) müssen manuell implementiert bleiben.

## Sicherheitsauswirkung

- Geringere Supply-Chain-Angriffsfläche durch keine neuen Runtime-Abhängigkeiten.
- `zeroize` bleibt als direkte Dependency für sichere Speicherbereinigung (ADR-004).
- OSV-Scan (bereits in CI) deckt vorhandene Abhängigkeiten ab.

## Test- und Evidence-Auswirkung

- Alle 516 Tests bestehen mit bestehenden Abhängigkeiten.
- QA-Crates in CI liefern zusätzliche Sicherheits- und Qualitätssignale.
- Manuelle Mutant-Analyse wird durch `cargo-mutants` in CI ergänzt.

## Betroffene Dokumentation

- `RUST_MIGRATION_PLAN.local.md` — Bibliotheksauswahl dokumentiert.
- `RUST_MIGRATION_PROGRESS.md` — Status aktualisiert.
- `.github/workflows/` — QA-Crates in CI-Workflows einbinden.

---

*Die Bibliotheksauswahl ist dokumentiert und leitet die Implementierung aller Connector-Profile.*
