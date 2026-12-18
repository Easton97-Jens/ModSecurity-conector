# AI handoff

**Language:** English | [Deutsch](AI-HANDOFF.de.md)

## Snapshot and goal

Snapshot **2026-12-18 UTC** (Claude Code). Goal: rewrite the Parent's own
connector code in Rust (Common logic, native host adapters, protocols) on top
of the newest libModSecurity, **v3.0.18**, which stays the unchanged external
engine. The working plan is the local, git-ignored
`RUST_MIGRATION_PLAN.local.md`; the detailed execution log is in the local
`RUST_MIGRATION_PROGRESS.md`.

Parent branch: `rewrite-rust-connector`. Framework pin: `1fdfcf41`
(`easton97-jens-framework-rust-inventory`), which provisions libModSecurity
**v3.0.17**. No pull request exists; no merge is authorized.

## Relevant components

- `modsecurity-rs`: FFI to libModSecurity v3.0.18 (C API superset of 3.0.14;
  adds `msc_get_rules_messages_size`/`_rule_ids`). `build.rs` refuses headers
  older than 3.0.18 and records `MODSECURITY_LIB_DIR` as rpath. RAII types
  `Engine`, `RuleSet`, `Transaction`; one process-wide `RwLock` orders all
  calls; mock backend behind the `mock` feature.
- `modsecurity-core`: 25 ported Common modules (status, http_status,
  block_statuses, error, headers, transaction_id, plus wave A: options, phase,
  directives, directive_spec, config_parser, limits, lifecycle_status,
  artifact_layout, body_policy, build_contract, capabilities,
  capability_matrix, crs, blocking, json_escape, log_sanitize, redaction,
  path_policy, origin). Interior NUL bytes in `&str` inputs are rejected
  (fail closed) where C would stop at the NUL; each module documents it.
- `modsecurity-connectors/engvoyext_proc`: Envoy ext_proc skeleton following
  Envoy's wire protocol (see its README). No libModSecurity inspection yet.
- `make test-rust` → `ci/tools/run-rust-tests.sh`.

The C, Go and Python connectors in `connectors/` and `common/` are unchanged.

## Decisions and findings

- **Baseline v3.0.18.** It fixes more than 15 security advisories and changes
  behaviour: phase 4 runs for every response, unset body limits get defaults
  with action `Reject`, phase 2 runs with `SecRequestBodyAccess Off`. Built
  locally from the release tarball (SHA-256 verified) into
  `/var/tmp/codex/ModSecurity-conector/libmodsecurity-v3.0.18/prefix`.
- **Process-wide engine state.** Parallel rule loading crashed (SIGSEGV);
  loading rules with `SecDebugLog` while transactions run crashed too
  (SIGSEGV in 3 of 3 runs without the read lock). The `RwLock` fixes both;
  tests pin both cases. `msc_cleanup` tears down GeoIP, libxml2 and curl for
  the whole process: keep one engine per process.
- **Return codes.** Transaction calls: positive is success. Body appends:
  1 accepted, 0 means the `ProcessPartial` limit was reached (not an error).
  Rules calls: only negative is an error.
- **Engine semantics pinned by tests.** Deny needs `SecRuleEngine On`; the
  third `msc_process_uri` parameter is the method; an intervention is
  reported once; redirect URLs keep their exact bytes.
- **ext_proc.** Header values arrive in `raw_value`; full-duplex bodies must
  be echoed; observability messages get no answer; block statuses are
  normalized.
- Independent reviews (FFI, ext_proc, port fidelity) and differential checks
  of every ported module against the C code back these points.

## Executed checks and limitations

| Scope | Result and boundary |
| --- | --- |
| `make test-rust` against v3.0.18 | passed: fmt; ext_proc 17, core 116, engine 17; mock 10 |
| Build against 3.0.14 headers | refused by the version gate (intended) |
| Race test with the read lock removed | SIGSEGV 3/3 (the test detects the race) |
| Differential checks C ↔ Rust (wave A) | 0 unintended differences |
| `cargo clippy` | not run: not installed (no rustup) |
| Parent doc checks via `make` | not run: Python 3.15.2 pin, 3.15.3 installed |
| CI on the branch | red since `bd3de150` (two deleted report files the Framework inventory needs); not caused by the Rust commits |

## Open work

1. Raise the Framework libModSecurity pin from v3.0.17 to v3.0.18
   (Framework repository); until then the Framework provisioning does not
   satisfy the Rust build.
2. Port waves B–D of the Common modules, then drive libModSecurity from
   `engvoyext_proc`, then the other nine host profiles.
3. Decide where Rust CI runs, whether to restore the two deleted report
   files, and whether to delete three untracked draft leftovers
   (`tests/cargo-test.rs`, `modsecurity-core/src/transaction.rs`,
   `modsecurity-connectors/Cargo.toml`).
4. Before a pull request: keep the Framework gitlink and pins out of the
   diff (`update-submodules` workflow).

## Repository-derived start, build and test commands

```sh
P=/var/tmp/codex/ModSecurity-conector/libmodsecurity-v3.0.18/prefix
MODSECURITY_INCLUDE_DIR=$P/include MODSECURITY_LIB_DIR=$P/lib \
OUTPUT_ROOT=/var/tmp/codex/ModSecurity-conector rtk make test-rust
rtk bypass git diff --check
```
