# AI handoff

**Language:** English | [Deutsch](AI-HANDOFF.de.md)

## Snapshot and goal

Snapshot **2026-12-17 UTC** (Claude Code). Goal: rewrite the Parent's own
connector code in Rust (Common logic, native host adapters, protocols) while
libmodsecurity stays the unchanged external engine. The working plan is the
local, git-ignored `RUST_MIGRATION_PLAN.local.md`; the task log is
`.codex/plans/rust-migration-sprint-2026-12-14.md`.

Parent branch: `rewrite-rust-connector`. Framework pin: `1fdfcf41`
(`easton97-jens-framework-rust-inventory`). Current `origin/master`
(`b74a6c56`) is merged into the branch (`92f4740f`). No pull request exists;
no merge is authorized.

## Relevant components and completed work

- Root `Cargo.toml`: workspace with `modsecurity-rs`, `modsecurity-core` and
  `modsecurity-connectors/engvoyext_proc`; `rust-version` 1.88 (required by
  `envoy-types` 0.8).
- `modsecurity-rs`: FFI declarations transcribed from the installed
  libmodsecurity 3.0.14 headers; RAII wrappers `Engine`, `RuleSet` and
  `Transaction` (`!Send`/`!Sync`); owned `Intervention`; build adapter for
  `MODSECURITY_INCLUDE_DIR`/`MODSECURITY_LIB_DIR`, then `pkg-config`, then
  system directories; mock backend behind the `mock` feature.
- `modsecurity-core`: ports of `status`, `http_status`, `block_statuses`,
  `error` (without `msconnector_error_to_event`), `headers` and
  `transaction_id`, each with tests against the C semantics.
- `modsecurity-connectors/engvoyext_proc`: Envoy ext_proc skeleton (see its
  README). No libmodsecurity inspection yet.

The C, Go and Python connectors in `connectors/` and `common/` are unchanged
and remain the product implementation.

## Decisions, findings and rejected approaches

- **Rule loading is process-global.** Parallel rule loading into independent
  rule sets crashed the test process (SIGSEGV) and produced cross-talk parse
  errors. Every rules-set operation now runs under one process-wide lock;
  `concurrent_rule_loading_is_sound` (8 threads × 25 rounds) pins this.
- **Return codes.** Transaction calls return a positive value on success.
  Rules calls return the number of loaded rules; only a negative value is an
  error (a directive-only configuration returns 0).
- **`msc_process_uri`.** The installed header names the third parameter
  `protocol`; it carries the HTTP method (a `REQUEST_METHOD` rule matches
  `GET`).
- **Enforcement needs `SecRuleEngine On`.** Without it a rule matches but
  `deny` is not executed. The engine tests pin match, no-match and the
  engine-off case.
- **Framework pins.** The master merge keeps the gitlink,
  `ci/tooling/project-versions.lock.json` and every workflow pin on `1fdfcf41`.
  The merge commit itself still carried master's `07e233d` in five
  `expected_framework`/caller-revision lines; a follow-up commit corrects them.
- Rejected: hand-vendoring the Envoy protos (replaced by `envoy-types`);
  `bindgen` (opaque types and hand-written declarations suffice).

## Executed checks and limitations

| Scope | Result and boundary |
| --- | --- |
| `cargo test --workspace` (engine backend, libmodsecurity 3.0.14) | passed: 50 tests, 0 warnings |
| engine tests, three consecutive parallel runs | passed: 10/10 each, including the concurrency test |
| `cargo test -p modsecurity-rs --no-default-features --features mock` | passed: 7 tests |
| `cargo fmt --all -- --check` | passed |
| `cargo clippy` | not run: clippy is not installed (no rustup) |
| Parent doc checks via `make` | not run: `make` stops at the Python 3.15.2 pin (3.15.3 installed); EN/DE parity checked by hand |

The build used the system toolchain (Rust 1.93.1); no 1.88 toolchain was
available, so the declared minimum version is not verified by a build.
Build output lives under `/var/tmp/codex/ModSecurity-conector/rust-target`.

## Open work

1. Port the remaining Common modules (about 50 C files, including `event`,
   `decision`, `intervention`, `config`, `body_policy` and
   `transaction_state`) in dependency order.
2. Drive libmodsecurity from `engvoyext_proc` (all phases, Phase-4 semantics
   from `.codex/context/phase4-target-semantics.md`), then add the other nine
   host profiles.
3. Framework extension and acceptance (plan phases 5 and 6).
4. Untracked leftovers from the earlier draft, not committed:
   `tests/cargo-test.rs`, `modsecurity-core/src/transaction.rs` and
   `modsecurity-connectors/Cargo.toml`. Their deletion needs the user's
   approval.
5. Before a pull request: a Parent PR that depends on Framework changes keeps
   the gitlink and revision pins out of its diff (`update-submodules`
   workflow). Generated documents projected from the Framework may still
   reflect master's Framework revision.

## Repository-derived start, build and test commands

```sh
CARGO_TARGET_DIR=/var/tmp/codex/ModSecurity-conector/rust-target rtk bypass cargo test --workspace
rtk bypass cargo test -p modsecurity-rs --no-default-features --features mock
rtk bypass cargo fmt --all -- --check
rtk bypass git diff --check
```
