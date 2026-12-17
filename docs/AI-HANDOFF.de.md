# KI-Übergabe

**Sprache:** [English](AI-HANDOFF.md) | Deutsch

## Stand und Ziel

Stand **2026-12-17 UTC** (Claude Code). Ziel: den eigenen Connector-Code des
Parent in Rust neu schreiben (Common-Logik, native Host-Adapter, Protokolle),
während libmodsecurity die unveränderte externe Engine bleibt. Arbeitsplan ist
die lokale, von Git ignorierte `RUST_MIGRATION_PLAN.local.md`; das
Aufgabenprotokoll ist `.codex/plans/rust-migration-sprint-2026-12-14.md`.

Parent-Branch: `rewrite-rust-connector`. Framework-Pin: `1fdfcf41`
(`easton97-jens-framework-rust-inventory`). Der aktuelle `origin/master`
(`b74a6c56`) ist in den Branch gemergt (`92f4740f`). Es gibt keinen Pull
Request; kein Merge ist freigegeben.

## Relevante Komponenten und erledigte Arbeit

- Wurzel-`Cargo.toml`: Workspace mit `modsecurity-rs`, `modsecurity-core` und
  `modsecurity-connectors/engvoyext_proc`; `rust-version` 1.88 (von
  `envoy-types` 0.8 verlangt).
- `modsecurity-rs`: FFI-Deklarationen, aus den installierten
  libmodsecurity-3.0.14-Headern übertragen; RAII-Wrapper `Engine`, `RuleSet`
  und `Transaction` (`!Send`/`!Sync`); eigenständige `Intervention`;
  Build-Adapter für `MODSECURITY_INCLUDE_DIR`/`MODSECURITY_LIB_DIR`, danach
  `pkg-config`, danach Systemverzeichnisse; Mock-Backend hinter dem Feature
  `mock`.
- `modsecurity-core`: Portierungen von `status`, `http_status`,
  `block_statuses`, `error` (ohne `msconnector_error_to_event`), `headers` und
  `transaction_id`, jeweils mit Tests gegen die C-Semantik.
- `modsecurity-connectors/engvoyext_proc`: Envoy-ext_proc-Gerüst (siehe dessen
  README). Noch keine Prüfung durch libmodsecurity.

Die C-, Go- und Python-Connectoren in `connectors/` und `common/` sind
unverändert und bleiben die Produktimplementierung.

## Entscheidungen, Befunde und verworfene Ansätze

- **Regel-Laden ist prozessglobal.** Paralleles Laden in unabhängige
  Regelsätze brachte den Testprozess zum Absturz (SIGSEGV) und erzeugte
  vermischte Parser-Fehler. Jede Regelsatz-Operation läuft jetzt unter einer
  prozessweiten Sperre; `concurrent_rule_loading_is_sound` (8 Threads × 25
  Runden) hält das fest.
- **Rückgabewerte.** Transaktionsaufrufe liefern bei Erfolg einen positiven
  Wert. Regelaufrufe liefern die Zahl geladener Regeln; nur ein negativer Wert
  ist ein Fehler (eine Konfiguration nur aus Direktiven liefert 0).
- **`msc_process_uri`.** Der installierte Header nennt den dritten Parameter
  `protocol`; er trägt die HTTP-Methode (eine `REQUEST_METHOD`-Regel trifft
  `GET`).
- **Durchsetzung braucht `SecRuleEngine On`.** Ohne die Direktive trifft eine
  Regel, aber `deny` wird nicht ausgeführt. Die Engine-Tests halten Treffer,
  Nicht-Treffer und den Fall ohne Engine fest.
- **Framework-Pins.** Der Master-Merge hält Gitlink,
  `ci/tooling/project-versions.lock.json` und jeden Workflow-Pin auf
  `1fdfcf41`. Der Merge-Commit selbst enthielt in fünf
  `expected_framework`-/Caller-Revision-Zeilen noch Masters `07e233d`; ein
  Folge-Commit korrigiert sie.
- Verworfen: die Envoy-Protos von Hand einbinden (ersetzt durch
  `envoy-types`); `bindgen` (opake Typen und handgeschriebene Deklarationen
  genügen).

## Ausgeführte Prüfungen und Grenzen

| Umfang | Ergebnis und Grenze |
| --- | --- |
| `cargo test --workspace` (Engine-Backend, libmodsecurity 3.0.14) | bestanden: 50 Tests, 0 Warnungen |
| Engine-Tests, drei parallele Läufe nacheinander | bestanden: je 10/10, einschließlich Nebenläufigkeitstest |
| `cargo test -p modsecurity-rs --no-default-features --features mock` | bestanden: 7 Tests |
| `cargo fmt --all -- --check` | bestanden |
| `cargo clippy` | nicht ausgeführt: clippy ist nicht installiert (kein rustup) |
| Parent-Doku-Prüfungen über `make` | nicht ausgeführt: `make` bricht am Python-3.15.2-Pin ab (3.15.3 installiert); EN/DE-Parität von Hand geprüft |

Gebaut wurde mit der System-Toolchain (Rust 1.93.1); eine 1.88-Toolchain war
nicht verfügbar, die deklarierte Mindestversion ist also nicht durch einen
Build belegt. Build-Ausgaben liegen unter
`/var/tmp/codex/ModSecurity-conector/rust-target`.

## Offene Arbeit

1. Die übrigen Common-Module portieren (etwa 50 C-Dateien, darunter `event`,
   `decision`, `intervention`, `config`, `body_policy` und
   `transaction_state`), in Abhängigkeitsreihenfolge.
2. libmodsecurity aus `engvoyext_proc` ansteuern (alle Phasen,
   Phase-4-Semantik aus `.codex/context/phase4-target-semantics.md`), danach
   die anderen neun Host-Profile.
3. Framework-Erweiterung und Abnahme (Plan-Phasen 5 und 6).
4. Nicht versionierte Reste des früheren Entwurfs, nicht committet:
   `tests/cargo-test.rs`, `modsecurity-core/src/transaction.rs` und
   `modsecurity-connectors/Cargo.toml`. Ihre Löschung braucht die Freigabe des
   Nutzers.
5. Vor einem Pull Request: ein Parent-PR, der von Framework-Änderungen
   abhängt, hält Gitlink und Revisions-Pins aus seinem Diff heraus
   (Workflow `update-submodules`). Aus dem Framework projizierte generierte
   Dokumente können noch Masters Framework-Revision widerspiegeln.

## Aus dem Repository abgeleitete Start-, Build- und Testbefehle

```sh
CARGO_TARGET_DIR=/var/tmp/codex/ModSecurity-conector/rust-target rtk bypass cargo test --workspace
rtk bypass cargo test -p modsecurity-rs --no-default-features --features mock
rtk bypass cargo fmt --all -- --check
rtk bypass git diff --check
```
