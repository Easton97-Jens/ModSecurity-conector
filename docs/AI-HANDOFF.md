# AI handoff

**Language:** English | [Deutsch](AI-HANDOFF.de.md)

## Active task and checkout

Snapshot **2026-12-22 UTC**. The requested outcome is the complete replacement
of project-owned C/C++/Go with equivalent Rust across all ten profiles and the
Framework. External libModSecurity remains unchanged and is accessed only through
modsecurity-rs. **The overall task is incomplete.** Preserve legacy references
until the matching Rust profile has passed its full acceptance.

The original checkout remains on `rust`; its user changes were preserved. Current
implementation is isolated at
`/var/tmp/codex/ModSecurity-conector/worktrees/rust-migration-20261222`, branch
`codex/rust-migration-20261222`, selected base
`27fc0e59ffa14042a0fc8eac0930459797af3252` from `rewrite-rust-connector`.
The current user requests publication of the complete interim code/documentation
state as Draft PRs targeting `rust`. These snapshots are not merge or production
approval. C findings and raw evidence remain local and excluded from delivery.

Living contract: `.codex/plans/rust-migration.md`. Local progress, retained
historical plan and remaining-file mapping are `RUST_MIGRATION_PROGRESS.md`,
`RUST_MIGRATION_PLAN.local.md` and `RUST_C_MAPPING.local.md`.
Private logs, SDK, toolchains and evidence are under
`/var/tmp/codex/ModSecurity-conector/runs/rust-migration-20261222` (the run root).
Do not treat historical host results in the previous handoff as fresh evidence.

## Current implementation

- Workspace/toolchain MSRV is 1.90. Stable 1.100.1 is unchanged; 1.90.0 is
  installed task-locally. Cargo cache/build output stays outside source.
- Native and mock backends are mutually exclusive. Production HAProxy no longer
  enables the mock demonstration. Negative backend-selection checks remain active.
- Current SDK 3.0.19 was built externally from the digest-verified official
  GitHub release. The wrapper reports 3.0.19 at runtime; all 39 declared native
  symbols are exported. SDK 3.0.18 remains only for retained comparisons; the
  system SDK 3.0.14 is unchanged and remains refused by the FFI.
- Cargo link metadata reaches final binaries, cdylibs and native test artifacts;
  dependency rpath alone is not inherited. See corrected ADR-004.
- Core forbids its own unsafe code. Shared Runtime implements ordered request
  and response phases, streaming/EOS, commit state, separate observed host
  outcomes, cancellation/failure, logging, finalization and snapshots.
- CompanionRegistry owns live transactions, with separate pending/total limits,
  one-use opaque handles, preclaim, TTL and shutdown. Callbacks/cleanup run outside
  the mutex. Reservations persist through actual native cleanup.
- MRC1 server Connection uses live leases and the existing deadline-bounded
  FrameStream. Listener checks a private canonical directory/ancestors, creates
  a 0600 socket, self-probes kernel credentials, bounds connection admission and
  removes only its original inode. It creates no native engine threads.
- NativeOps implements RuntimeOps and retains its process ownership reservation
  until engine cleanup. Existing LoadedEngine Send/Sync assertions still require
  review; no project-wide safe multi-core worker architecture is certified.
- The E4 authorization pipeline is integrated: real P1/P2, streaming, private
  trusted-binding provenance and reply RAII/revocation on write failure. Its
  bounded HTTP head parser preserves bytes and passes 290 C-reference cases.
  Core/contract/events/FFI/MRC1 preserve URI, hostname and version bytes; temporary
  FFI C strings are wiped. TCP processing and a bounded loopback listener API
  now use actual endpoints, absolute deadlines and RAII admission. Controller/
  CLI, private-binding implementation and workers remain open. Existing host/service
  adapters do not yet all use the shared Runtime/MRC1 APIs. Apache/NGINX are
  native scaffolds, not accepted host modules. Traefik Go adapters remain.

## Observed validation

All results refer to local changes and the run root's numbered logs.

| Check | Result and boundary |
| --- | --- |
| Current workspace tests, approved host context | **585 passed, 0 failed, 0 ignored** (163 test step; SDK 3.0.19). Ordinary sandbox cannot run two unchanged chown fixtures; do not weaken them. |
| Current all-target workspace build | Exit 0 (163 build step), five final service linkage checks passed. Does not prove host loading. |
| Current workspace docs | Exit 0 with warnings denied (163 docs step). |
| Current fmt | Exit 0 (163 fmt step). |
| All eight service/Core/FFI crates, all-target Clippy | Exit 0 with warnings denied, Stable (169) and MSRV 1.90 (170). Apache/NGINX scaffolds are separate open failures. |
| Full repository-native make test-rust | Last full invocation exit 2 (163): Apache/NGINX scaffolds fail strict Clippy. Build/linkage/tests/docs passed; no warnings suppressed. |
| Separate current mock gate | Exit 0 (140), including expected rejection of mixed and absent backends. |
| Native Runtime and MRC1/HTTP | Nine Runtime tests and 21 further FFI tests passed (162); includes raw metadata and real TCP authorization with the original response transaction. |
| HTTP head differential | 290/290 parser/metadata cases equal (139); not complete HTTP service parity. |
| Cargo dependency audit | Exit 0, no known vulnerabilities or warnings (138, cargo-audit 0.23.0, fresh database, deny warnings). |
| Direct C/Rust Runtime differential | Five cases equal (164; SDK 3.0.19), same rules and SDK. Exact C reference and source fingerprints retained. Not all profiles/errors. |
| Deadline mutations | Full Core suite: 9 caught, 1 unviable, 1 timeout, exit 3 (127). Focused deterministic clock/poll tests: 10 caught, 1 unviable, exit 0 (132). |
| Response/registry mutation | 297 checked: 230 caught, 39 missed, 28 unviable; exit 2 (047). Before E3/latest cleanup; no mutation PASS. |
| Listener / cleanup reservation | Three listener cases (063), 52 lifecycle cases (065), concurrent cleanup-reservation test (068) passed. |

## Ownership and open work

Framework work starts at `1fdfcf412bb6bbedf88e423876d75ff4a1e1e5a3` on
branch `codex/rust-workspace-support-20261222`. Root/legacy Rust workspace
recognition is implemented; 12 focused layout/adapter tests passed (145).
MRTS is uninitialized/read-only. Parent inventory has 133 remaining C/C++/Go
paths; Framework has 146. Detailed classification/parity is still required.
No Parent gitlink or Framework revision pin was changed.

Current Framework follow-up implements real stable receipts and the GitHub
SDK update. It replaces synthetic Cargo test events with a complete nextest
inventory and actual unique test outcomes, and inventories/runs each doctest
package. Exact Python 3.15.2 and task-local nextest 0.9.154 are provisioned
outside source; system Python and Rust remain unchanged. Current source and
result details are in the checkpoint/follow-up section below. Remaining
Framework work is provenance/QA, generated bindings/archive and delivery.

Then complete E4 controller/CLI/private binding, E3/E4 service/differential evidence,
then complete native host APIs, Rust WASM replacement, reviewed bounded workers,
Framework/CI migration and all-profile host/fuzz/mutation/load acceptance.
ADRs 004–007 reflect current boundaries. ADR-005 corrects earlier candidate assertions against primary upstream references; complete version/license/MSRV/security evaluation remains open.

Full requirements and exact next commands are maintained in the local execution
plan and run ledger `validation.jsonl`. Use RTK for all shell commands, explicit
task-local SDK/Cargo roots, and repository-native commands. No merge is authorized.
Keep C findings only in the local `C_CODE_FINDINGS.local.md`, as the latest user
instruction requires; never include that file in commits or pull requests.

## Published checkpoint and current follow-up

Parent checkpoint `8417338e13935dc96232369f11c3f1394730370b` is secured in
[Draft PR #580](https://github.com/Easton97-Jens/ModSecurity-conector/pull/580).
Framework checkpoint `7fe3d96a0fe83f233b83d7edefe7da0547333da2` is secured in
[Draft PR #307](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/307).
Both target `rust`; neither is merged. Parent gitlink/pins remain unchanged.

The current follow-up uses official GitHub libModSecurity v3.0.19, commit
`3e7c72a5da28805b9b39b1f08da86eebe4b48aa1`, archive SHA-256
`4e8f62b55980e8fc922750878105be7720a8f3286faafa57a2bf8c3f5a68dc81`.
The FFI API minimum remains 3.0.18, distinct from the current validation SDK.
The CI workflow enables the Rust gate on `rust` and `codex/rust-*` pushes; existing checks
and permissions remain active. No C findings are part of delivery.

Framework now implements real inventory-bound nextest receipts, per-package
rustdoc inventory/execution, source bindings and separate child stdout/stderr.
Schema version 2 records ignored/filtered cases as blocked. All 31 focused
regressions passed (161). Real Framework runs passed 585 tests and checked nine
currently empty doctest packages on Stable and Rust 1.90 with SDK 3.0.19
(168/165); the earlier Stable run 159 used SDK 3.0.18. These are no host claims.
Framework pin topology, generated source bindings/archive and full QA are being
reconciled before its next commit. Full migration remains incomplete.
