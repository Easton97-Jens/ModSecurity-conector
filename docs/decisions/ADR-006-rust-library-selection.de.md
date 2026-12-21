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

Die folgenden Crates werden als direkte Workspace-Abhängigkeiten aufgenommen, da sie konkreten funktionalen Nutzen bieten und keine redundanten Abstraktionen einführen:

| Crate | Version | Kategorie | Begründung |
|---|---|---|---|
| `thiserror` | 2 | Runtime | Strukturierte Bibliotheks-Fehler-Typen mit `#[source]`-Chains für alle Fehlerpfade (FFI-Return-Codes, Body-Limits, Audit-Ereignisse, Host-Aktionen). Ersetzt den aktuellen `String`-basierten Fehler-Rückgabewert in `modsecurity-core` und `modsecurity-rs`. |
| `num-enum` | 0.7 | Runtime | Numerische Enum-Konvertierung (`From`/`TryFrom`) für C-kompatible Discriminanten bei Phasen P1–P4 (`Phase`), Entscheidungen (`DecisionKind`) und Fehlercodes (`ErrorCode`). Ersetzt manuelle `from_raw()` Implementierungen. |

Die folgenden Security-Crates werden als empfohlene Ergänzungen bei konkretem Bedarf dokumentiert (nicht automatisch als direkte Dependency aufgenommen, da aktuell nicht im Code verwendet):

| Crate | Kategorie | Begründung (bei Bedarf) |
|---|---|---|
| `secrecy` | Sicherheit | `Secret<T>`-Wrapper verhindert, dass Geheimdaten (Passwörter, API-Keys, Regeln) in `Debug`-Ausgaben, Logs oder Panik-Meldungen landen. Baut auf `zeroize` auf. |
| `subtle` | Sicherheit | Konstante-Zeit-Vergleiche (`ConstantTimeEq`, `Choice`) für timing-attack-resistente Vergleiche von Secrets und Regel-Identifikatoren. |
| `getrandom` | Sicherheit | Einzige sinnvolle Abstraktion für kryptografisch sichere Zufallszahlen (Nonces, Token, Salts). |
| `tempfile` | Sicherheit | Sichere temporäre Dateien/Verzeichnisse mit automatischer Aufräumung via `Drop`; vermeidet Symlink-/Race-Angriffe. |
| `ipnet` | Sicherheit | IPv4/IPv6-Netzwerkadressen und CIDR-Blöcke für IP-Regeln, Whitelists/Blacklists, ModSecurity `SecRule` IP-Operatoren. |

Alle übrigen Crates aus dem Evaluationskatalog werden **nicht** als Runtime-Dependency aufgenommen:

| Kategorie | Crates | Begründung |
|---|---|---|
| Runtime | `bytes`, `http`, `bitflags`, `smallvec`, `memchr` | Bereits transitiv im Lockfile vorhanden; keine direkte Dependency nötig. |
| Runtime | `scopeguard` | Rust `Drop` deckt RAII-Cleanup ab; Crate im Wartungsmodus. |
| Transport | `rustls` | TLS wird vom Host bereitgestellt; kein Connector baut eigene TLS-Verbindungen auf. |
| FFI | `bindgen`, `cbindgen`, `libloading`, `static_assertions`, `trybuild` | Manuelle FFI-Bindings in `modsecurity-rs` bevorzugt; Build-Zeit-Linking mit `rpath` reicht. |
| Framework | `serde`, `serde_json`, `toml`, `schemars`, `jsonschema`, `clap`, `tracing-subscriber`, `metrics`, `metrics-exporter-prometheus`, `arc-swap` | Kein funktionaler Nutzen bei bestehendem Code (eigener JSONL-Writer, manuelles Config-Parsing, `log` für Logging, Audit-Events als Metriken, keine CLI, Config einmalig geladen). |
| Apache | `apache-rs`, `apr`, `apr-sys`, `misc-conf` | Keine crate bietet ein natives Apache-Modul (cdylib). `apache-rs` vernachlässigt (letzte Aktivität 2024). `apr`/`apr-sys` aktiv aber rohe FFI-Bindings ohne cdylib. `misc-conf` vernachlässigt. |
| HAProxy | `haproxy-brotli`, `haproxy-geoip2`, `mlua`, `ppp` | Kein zusätzlicher Nutzen gegenüber den bereits ausgewählten Crates (`proxy-header`, `spop`, `haproxy-api`, `haproxy-spoa-hub-plugin-api`). |
| Traefik/Envoy | `http-wasm-guest`, `proxy-wasm`, `envoy-sdk` | Kein zwingender Bedarf. `http-wasm-guest` aktiv aber nicht erforderlich für aktuelle Architektur. |
| Lighttpd/Infra | `bindgen`, `pingora-proxy`, `modsecurity`, `modsecurity-sys`, `libmodsecurity3-rs` | Kein Mehrwert gegenüber bestehenden Lösungen (`rustix` für POSIX, eigene FFI-Bindings in `modsecurity-rs`). |

**QA-Crates für CI hinzufügen** (nur CI, keine Runtime-Abhängigkeit):
- `cargo-audit`: Sicherheits-Scan von Abhängigkeiten (CI)
- `cargo-deny`: Lizenz- und Sicherheits-Richtlinien (CI)
- `cargo-geiger`: Unsicherer Code-Scan (CI)
- `cargo-nextest`: Schnellerer Test-Runner (CI)
- `cargo-llvm-cov`: Code-Coverage (CI)

Nicht für CI aufgenommen: `cargo-mutants` (zu rechenintensiv bei bestehendem differentiellen Test), `cargo-fuzz` (benötigt Nightly, separater Job), `proptest` (neues Test-Paradigma ohne Bedarf), `arbitrary` (nur mit cargo-fuzz), `insta` (byte-genaue C-Referenz-Vergleiche existieren), `loom` (gezielte Concurrency-Tests optional), `criterion` (separater Benchmark-Job optional), `testcontainers` (Integrationstests mit echten Hosts werden manuell durchgeführt).

## Alternativen

- **Alle geforderten Crates als Runtime-Dependency hinzufügen**: Abgelehnt. Würde redundante Abhängigkeiten, unnötige Abstraktionen und doppelte Implementierungen einführen.
- **serde für JSON-Events**: Abgelehnt. Der eigene Writer garantiert byte-exakte C-Kompatibilität, die `serde_json` nicht bietet.
- **Keine neuen Runtime-Abhängigkeiten**: Überarbeitet. `thiserror` und `num-enum` bieten konkreten Nutzen für strukturierte Fehlerbehandlung und numerische Enum-Konvertierung bei C-kompatiblen Discriminanten.

## Konsequenzen

- Positiv: `thiserror` liefert typsichere Fehler mit Source-Chains; `num-enum` reduziert Boilerplate bei numerischen Enum-Konvertierungen. Beide passen zur `forbid(unsafe_code)`-Richtlinie.
- Positiv: Bestehende Abhängigkeiten (tokio, hyper, rustix, zeroize, etc.) bleiben unverändert.
- Negativ: Zwei neue Runtime-Abhängigkeiten (`thiserror`, `num-enum`) vergrößern die Supply-Chain-Angriffsfläche geringfügig; beide sind MIT/Apache-2.0 lizenziert und aktiv gewartet.
- Negativ: QA-Crates müssen separat in die CI aufgenommen werden (kein Cargo.toml-Eintrag).

## Sicherheitsauswirkung

- `thiserror` und `num-enum` bringen kein eigenes `unsafe` mit und passen zur `forbid(unsafe_code)`-Richtlinie der Connector-Crates.
- Beide Crates sind MIT/Apache-2.0 lizenziert, kompatibel zur Workspace-Lizenz `Apache-2.0`.
- OSV-Scan (bereits in CI) deckt vorhandene Abhängigkeiten ab; `cargo-audit` ergänzt dies in CI.

## Test- und Evidence-Auswirkung

- Alle 516 Tests bestehen mit bestehenden Abhängigkeiten.
- Nach Hinzufügen von `thiserror` und `num-enum` muss `cargo build --locked --workspace --all-targets` und `cargo test --locked --workspace` erneut erfolgreich durchlaufen.
- QA-Crates in CI liefern zusätzliche Sicherheits- und Qualitätssignale.

## Betroffene Dokumentation

- `RUST_MIGRATION_PLAN.local.md` — Bibliotheksauswahl dokumentiert.
- `RUST_MIGRATION_PROGRESS.md` — Status aktualisiert.
- `.github/workflows/` — QA-Crates in CI-Workflows einbinden.
- `modsecurity-core/Cargo.toml` — `thiserror` und `num-enum` als direkte Dependencies hinzugefügt.

---

*Die Bibliotheksauswahl ist dokumentiert und leitet die Implementierung aller Connector-Profile.*
