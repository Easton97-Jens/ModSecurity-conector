# AI handoff

**Language:** English | [Deutsch](AI-HANDOFF.de.md)

## Snapshot and goal

Snapshot **2026-12-20 UTC** (Codex). The goal is to replace the Parent's
legacy connector implementations with Rust across all ten host profiles.
The Rust connectors use libModSecurity **v3.0.18** as the external engine.
The working plan is the local, git-ignored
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
- `modsecurity-core`: Common waves A–D and runtime through E2d1 are recorded
  in the migration log. Shared work required by the connector ports is tracked
  in the plan.
- `modsecurity-connectors`: All six crates build against the current workspace
  and libModSecurity 3.0.18 SDK. Envoy ext_proc loads real rules and drives P1–P4
  in the `STREAMED` profile. HAProxy has a runnable request-only SPOP service and
  a minimal Allow/Deny PoC (`modsecurity-connector-haproxy`) using modsecurity-core
  request structures and the modsecurity-rs mock engine.
  The bounded stock lighttpd sidecar evaluates P1–P4 before returning the
  response. The Native Engine crate shares the existing safe FFI binding
  across the connector binaries. Apache and NGINX passed HTTP tests through
  the sidecar. Their native host callbacks are pending, as are HAProxy HTX
  and patched lighttpd. Traefik has a Rust MSE1 engine service for the
  existing Go host plugin. The Envoy gRPC composite path carries one native
  transaction across ext_authz and response-only ext_proc. Traefik
  forwardAuth and Envoy's separate HTTP/MRC1 service remain open.
- The connector crates forbid `unsafe` code. Existing Core memory clearing and
  the libModSecurity FFI and mock still contain `unsafe` and are tracked in the plan.
- `make test-rust` → `ci/tools/run-rust-tests.sh`.

The code in `connectors/` serves as the behavioral reference. Each legacy
implementation is retired after the matching Rust profile demonstrates parity.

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
- **Return codes.** Transaction calls: only 1 is success. Body appends:
  1 accepted, 0 means the `ProcessPartial` limit was reached (not an error).
  Rules calls: only negative is an error.
- **Engine semantics pinned by tests.** Deny needs `SecRuleEngine On`; the
  third `msc_process_uri` parameter is the method; an intervention is
  reported once; redirect URLs keep their exact bytes.
- **ext_proc.** Header values arrive in `raw_value`. The native entry point
  requires `ENGVOYEXT_PROC_RULES_FILE` and uses one engine owner thread.
  Observed messages get no answer. Before response headers pass, Envoy
  applies normalized block decisions. P4 uses the legacy `off` policy and
  logs late interventions.
- Independent reviews (FFI, ext_proc, port fidelity) and differential checks
  of every ported module against the C code back these points.

## Executed checks and limitations

| Scope | Result and boundary |
| --- | --- |
| `cargo build --offline --locked --workspace --all-targets` and `cargo build --offline --locked --workspace --release` | Passed against libModSecurity 3.0.18. Runnable binaries for Envoy, HAProxy SPOP request-only, stock lighttpd sidecar and Traefik native UDS. |
| `cargo test --offline --locked --workspace --exclude modsecurity-core` | 41 connector and 20 FFI tests passed, including startup with valid and invalid rules. |
| Local Envoy 1.40.2, HTTP/1.1 over TLS | P1, P2 and P3 returned 403. The allowed request and follow-up returned 200. Native audit rule 1004 matched in P4. |
| Local lighttpd 1.4.82, Apache 2.4.66 and NGINX 1.28.3, HTTP/1.1 sidecar | 18 cases passed. P1–P4 denied on each route, normal and follow-up requests passed. Native audit and origin access were verified per case. |
| Local HAProxy 3.2.25, SPOP 2.0 without response phases | Both request-phase denies returned 403 and stayed off the origin. Allow and follow-up returned 200. |
| Local Envoy gRPC composite and Traefik native UDS | HTTP/1.1, HTTP/2 and HTTP/3 passed in the tested profiles with separate P1/P2/P3 blocks and P4 audit. |
| NGINX sidecar front, Apache sidecar front and HAProxy SPOP | NGINX and HAProxy passed HTTP/2 and HTTP/3 in addition to prior HTTP/1.1. Apache passed HTTP/2 in addition to prior HTTP/1.1. The installed Apache had no HTTP/3 module. |
| `cargo test --offline --locked --package modsecurity-core` | 453 passed. Two ownership-change fixtures failed at `chown` with `EINVAL` in the mapped-user sandbox. |
| SDK-free `cargo test --offline --locked` for all six connector crates | 32 passed on Rust 1.93.1, including loopback gRPC. |
| `cargo build --package modsecurity-connector-haproxy` + `cargo test --package modsecurity-connector-haproxy` | Builds the cdylib/staticlib/rlib and 5 tests pass (Allow/Deny PoC, HTX mapping, SPOP codec). Requires mock backend due to installed libModSecurity 3.0.14 < 3.0.18. |
| Wire comparison against C | 4,096 SPOP and 8 MSE1 frames matched byte for byte. |
| Earlier `make test-rust` against v3.0.18 | passed: fmt; ext_proc 17, core 116, engine 17; mock 10 |
| Build against 3.0.14 headers | refused by the version gate (intended) |
| Race test with the read lock removed | SIGSEGV 3/3 (the test detects the race) |
| Differential checks C ↔ Rust (wave A) | 0 unintended differences |
| `cargo clippy` | not run: not installed (no rustup) |
| Parent doc checks via `make` | blocked by the Python 3.15.2 pin. Diagnostic runs on 3.15.3 reached both Framework checkers, which rejected the checkout. The targeted check of local links and technical literals in the updated documentation pairs passed. |
| CI on the branch | red since `bd3de150` (two deleted report files the Framework inventory needs); not caused by the Rust commits |

## Open work

1. Raise the Framework libModSecurity pin from v3.0.17 to v3.0.18
   (Framework repository); until then the Framework provisioning does not
   satisfy the Rust build.
2. Verify further Envoy body modes, host protocols, error cases and late
   host actions. Convert host-specific inputs and integrate the safe
   mappers and codecs into the remaining native and service entrypoints. The
   plan tracks shared response, authorization and finalization work separately.
3. Validate the local Rust CI workflow with MSRV and stable. The Envoy binary
   carries its Linux SDK runpath. The general downstream-binary runpath and
   `zeroize` decision remain open.
4. Before a pull request: keep the Framework gitlink and pins out of the
   diff (`update-submodules` workflow).

## Repository-derived start, build and test commands

```sh
P=/var/tmp/codex/ModSecurity-conector/libmodsecurity-v3.0.18/prefix
MODSECURITY_INCLUDE_DIR=$P/include MODSECURITY_LIB_DIR=$P/lib \
OUTPUT_ROOT=/var/tmp/codex/ModSecurity-conector rtk make test-rust
rtk bypass git diff --check
```
