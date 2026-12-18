# KI-Übergabe

**Sprache:** [English](AI-HANDOFF.md) | Deutsch

## Stand und Ziel

Stand **2026-12-18 UTC** (Claude Code). Ziel: den eigenen Connector-Code des
Parent in Rust neu schreiben (Common-Logik, native Host-Adapter, Protokolle),
aufbauend auf der neuesten libModSecurity, **v3.0.18**, die die unveränderte
externe Engine bleibt. Arbeitsplan ist die lokale, von Git ignorierte
`RUST_MIGRATION_PLAN.local.md`; das ausführliche Ausführungsprotokoll steht in
der lokalen `RUST_MIGRATION_PROGRESS.md`.

Parent-Branch: `rewrite-rust-connector`. Framework-Pin: `1fdfcf41`
(`easton97-jens-framework-rust-inventory`); er stellt libModSecurity **v3.0.17**
bereit. Es gibt keinen Pull Request; kein Merge ist freigegeben.

## Relevante Komponenten

- `modsecurity-rs`: FFI zu libModSecurity v3.0.18 (C-API ist Obermenge von
  3.0.14; neu sind `msc_get_rules_messages_size`/`_rule_ids`). `build.rs`
  verweigert Header älter als 3.0.18 und trägt `MODSECURITY_LIB_DIR` als rpath
  ein. RAII-Typen `Engine`, `RuleSet`, `Transaction`; ein prozessweiter
  `RwLock` ordnet alle Aufrufe; Mock-Backend hinter dem Feature `mock`.
- `modsecurity-core`: 25 portierte Common-Module (status, http_status,
  block_statuses, error, headers, transaction_id sowie Welle A: options, phase,
  directives, directive_spec, config_parser, limits, lifecycle_status,
  artifact_layout, body_policy, build_contract, capabilities,
  capability_matrix, crs, blocking, json_escape, log_sanitize, redaction,
  path_policy, origin). NUL-Bytes in `&str`-Eingaben werden abgelehnt
  (fehlschließend), wo C am NUL aufhören würde; jedes Modul dokumentiert das.
- `modsecurity-connectors/engvoyext_proc`: Envoy-ext_proc-Gerüst nach Envoys
  Wire-Protokoll (siehe dessen README). Noch keine Prüfung durch
  libModSecurity.
- `make test-rust` → `ci/tools/run-rust-tests.sh`.

Die C-, Go- und Python-Connectoren in `connectors/` und `common/` sind
unverändert.

## Entscheidungen und Befunde

- **Basis v3.0.18.** Sie behebt mehr als 15 Sicherheitshinweise und ändert
  Verhalten: Phase 4 läuft für jede Response, nicht gesetzte Body-Limits
  bekommen Standardwerte mit Aktion `Reject`, Phase 2 läuft auch bei
  `SecRequestBodyAccess Off`. Lokal aus dem Release-Tarball gebaut (SHA-256
  geprüft) nach `/var/tmp/codex/ModSecurity-conector/libmodsecurity-v3.0.18/prefix`.
- **Prozessweiter Engine-Zustand.** Paralleles Regel-Laden stürzte ab
  (SIGSEGV); Regeln mit `SecDebugLog` laden, während Transaktionen laufen,
  ebenso (SIGSEGV in 3 von 3 Läufen ohne Lese-Sperre). Der `RwLock` behebt
  beides; Tests halten beide Fälle fest. `msc_cleanup` baut GeoIP, libxml2
  und curl für den ganzen Prozess ab: eine Engine pro Prozess.
- **Rückgabewerte.** Transaktionsaufrufe: positiv ist Erfolg. Body-Appends:
  1 angenommen, 0 bedeutet erreichtes `ProcessPartial`-Limit (kein Fehler).
  Regelaufrufe: nur negativ ist ein Fehler.
- **Durch Tests festgehaltene Engine-Semantik.** Deny braucht
  `SecRuleEngine On`; der dritte `msc_process_uri`-Parameter ist die Methode;
  eine Intervention wird einmal gemeldet; Redirect-URLs behalten ihre genauen
  Bytes.
- **ext_proc.** Header-Werte kommen in `raw_value`; Full-Duplex-Bodies müssen
  zurückgegeben werden; Beobachtungsnachrichten bleiben unbeantwortet;
  Block-Status werden normalisiert.
- Unabhängige Reviews (FFI, ext_proc, Port-Treue) und Differentialvergleiche
  jedes portierten Moduls mit dem C-Code stützen diese Punkte.

## Ausgeführte Prüfungen und Grenzen

| Umfang | Ergebnis und Grenze |
| --- | --- |
| `make test-rust` gegen v3.0.18 | bestanden: fmt; ext_proc 17, Core 116, Engine 17; Mock 10 |
| Build gegen 3.0.14-Header | vom Versionsschutz verweigert (beabsichtigt) |
| Race-Test ohne Lese-Sperre | SIGSEGV 3/3 (der Test erkennt die Race) |
| Differentialvergleiche C ↔ Rust (Welle A) | 0 unbeabsichtigte Abweichungen |
| `cargo clippy` | nicht ausgeführt: nicht installiert (kein rustup) |
| Parent-Doku-Prüfungen über `make` | nicht ausgeführt: Python-Pin 3.15.2, installiert 3.15.3 |
| CI auf dem Branch | rot seit `bd3de150` (zwei gelöschte Report-Dateien, die das Framework-Inventar braucht); nicht durch die Rust-Commits verursacht |

## Offene Arbeit

1. Den libModSecurity-Pin im Framework von v3.0.17 auf v3.0.18 anheben
   (Framework-Repository); bis dahin erfüllt die Framework-Bereitstellung den
   Rust-Build nicht.
2. Portierungswellen B–D der Common-Module, danach libModSecurity aus
   `engvoyext_proc` ansteuern, danach die anderen neun Host-Profile.
3. Entscheiden, wo Rust-CI läuft, ob die zwei gelöschten Report-Dateien
   wiederhergestellt werden und ob drei ungetrackte Entwurfsreste gelöscht
   werden (`tests/cargo-test.rs`, `modsecurity-core/src/transaction.rs`,
   `modsecurity-connectors/Cargo.toml`).
4. Vor einem Pull Request: Framework-Gitlink und Pins aus dem Diff halten
   (Workflow `update-submodules`).

## Aus dem Repository abgeleitete Start-, Build- und Testbefehle

```sh
P=/var/tmp/codex/ModSecurity-conector/libmodsecurity-v3.0.18/prefix
MODSECURITY_INCLUDE_DIR=$P/include MODSECURITY_LIB_DIR=$P/lib \
OUTPUT_ROOT=/var/tmp/codex/ModSecurity-conector rtk make test-rust
rtk bypass git diff --check
```
