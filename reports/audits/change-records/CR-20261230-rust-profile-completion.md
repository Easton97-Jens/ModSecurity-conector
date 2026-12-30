# Change Record: CR-20261230-rust-profile-completion

**Language:** English | [Deutsch](CR-20261230-rust-profile-completion.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261230-rust-profile-completion |
| Date (UTC) | 2026-12-30 |
| Base revision | `5c93451466c71a910254f68ee67d14451f488ca0` |
| Tested implementation revision | `ab813205e5a9b6d361314d9cb2c43e510dc28cd4` |
| Tested Framework revision | `df38935ade8ef9a1d0eea22f0e26b0abbc40519c` |

Status: `IN_PROGRESS`. Full profile acceptance: `0/9`.
This record follows the current Parent migration PR and is updated for later
packages in that same PR. The Apache results below qualify their recorded
source snapshot and Prefork/H1 conditions only. A later documentation commit
is not another runtime execution or a latest-HEAD qualification.

## Motivation and problem statement

The user requires complete replacement of project-owned C/C++/Go implementations
with functionally equivalent Rust and completion of all nine retained profiles.
The worklist contains 273 inventoried C-family/Go paths; embedded implementations
and patches still require classification and replacement review. Inventory or
source removal alone does not establish equivalence.

The first selected Parent package is the Apache response-filter change in
`modsecurity-connectors/apache/src/ffi/response.rs`, source transition
`d409` → `8b5`. It handles `AP_FILTER_ERROR` and empty data brigades and is
integrated in implementation revision `ab813205e5a9b6d361314d9cb2c43e510dc28cd4`.
The associated Framework GET/P4 caller and regression work are a separate
repository change; the actual host runs use Framework
`df38935ade8ef9a1d0eea22f0e26b0abbc40519c`.

## Acceptance criteria

The Apache increment requires current-source compilation, focused native tests,
Clippy and applicable actual-host observations. The recorded Stable Prefork/H1
package checks now pass under the exact identities below. Additional MPM,
MSRV, original-case and full-profile acceptance remain separate requirements.
Framework-only results do not substitute for Parent code or host checks.

Continue preserving behavior for Apache native, NGINX native, HAProxy HTX,
Envoy ext_proc, Envoy ext_authz, Traefik native-UDS, Traefik forwardAuth,
lighttpd patched native and lighttpd stock sidecar. Retire each project
implementation only after the applicable equivalence and host evidence for
its Rust replacement; retain exact-revision references outside the retired
active tree. Full completion still requires all remaining implementation work
and `9/9` accepted profiles.

## Implementation decision and rationale

Continue from the existing Rust implementations and reconcile missing behavior
package by package. HAProxy direct Rust already exists; HAProxy SPOP has been
removed from the retained scope. Traefik's own Go implementation and lighttpd's
own hook implementation remain replacement work. These facts alone qualify
none of their full profiles.

The Apache response delta uses the existing Rust/native callback contract.
Its bounded actual-host regression, original P3 case, ten Rust unit tests and
all-target Clippy now pass on Rust `1.100.1`, Apache `2.4.72` Prefork/H1 and
libModSecurity `3.0.19`. Both host runs use the same Rust DSO and Apache ABI.
The external engine remains accessed through `modsecurity-rs`; it is not
replaced. Root owns separate Framework callers/tests and official metadata.

For Traefik native-UDS, the user explicitly selected full functionality:
prepare the missing external host API and keep acceptance open until it is
available. Existing UDS socket support is not the blocker. A private EN/DE API
proposal and versioned regression contract were prepared: 112074 bytes and
35 `NOT_RUN` vectors. Streaming callbacks, bounded spool/backpressure, actual
write/abort effects and lifecycle requirements are specified; implementation
is `NOT_IMPLEMENTED`, no upstream publication occurred, and no buffered
reduction was selected. Full native-UDS acceptance remains open. A future H2
reset acknowledgement must also have explicit typed Rust/MSE1 service support;
the current H1 abort outcome cannot be relabeled as H2.

## Changed files

- Parent implementation: `modsecurity-connectors/apache/src/ffi/response.rs`; integration is owned by Root.
- `reports/audits/change-records/CR-20261230-rust-profile-completion.md` and `reports/audits/change-records/CR-20261230-rust-profile-completion.de.md`: this paired progress record.

Later Parent packages update this same record and file list. Framework
GET/P4 callers, tests and metadata remain a separate change. The Traefik API
proposal is private task material, not another versioned report or product
implementation. This documentation update changes only the two records.

## Commands executed

The following are retained observed results, not commands rerun by this
record update. Actual argv, selected environment and stage status are retained
in `finish-nine-profiles-20261230/apache-native-stable-prefork-v2/result.json`.

| Command or procedure | Actual status | Evidence layer |
| --- | --- | --- |
| Earlier native `ci/tools/new-change-record.py create` and `check` for this record | Exit 0; paired scaffolds and record schema PASS. | Documentation structure only. |
| Earlier Framework Apache regression | RED: one failure, `47 != 48`. | Caller/test regression, not Parent runtime evidence. |
| Earlier Framework Apache native/catalogue unit modules after the port | Exit 0; 51 PASS: 23 native-caller and 28 catalogue tests. | Framework unit layer, separately bound. |
| Earlier Ruff on both changed Framework Python files | Exit 0. | Scoped Python lint. |
| Earlier physical Rust 1.90 rustfmt, response.rs, edition 2021 | Exit 0; Stable rustfmt was unavailable at that checkpoint. | Source formatting only. |
| First private supervisor attempt | Setup `STOP`: `TypeError`, `'PosixPath' object is not callable`; zero child stages and zero native receipts. | Preserved setup failure before any child; not a product FAIL or native RED. |
| Physical `rustc`, Cargo, rustdoc, SDK and Apache identity checks in the v2 run | Exit 0; Rust/Cargo/rustdoc `1.100.1`, LLVM `23.1.5`, SDK `3.0.19`, Apache `2.4.72`. | Actual selected tool/host identities. |
| `cargo fetch --locked --target x86_64-unknown-linux-gnu` | Exit 0; one supervised dependency stage. | Dependency availability, not host qualification. |
| `/var/tmp/codex/ModSecurity-test-Framework/runs/rust-migration-20261222/venv3153-base-sync/bin/python -B -P -m connector_native_tests.apache_native --apache-prefix /var/tmp/codex/ModSecurity-conector/runs/rust-migration-20261222/apache-2.4.72/prefix --worker-parent /var/tmp/codex/ModSecurity-conector/finish-nine-apache-workers-20261230-v2 --mpm prefork --empty-p4-precommit` | Exit 0; 48 checks PASS, 45 original native transactions, 209 original events, 45 normal P5 cleanups. | Actual Apache Prefork/H1 package run. |
| `/var/tmp/codex/ModSecurity-test-Framework/runs/rust-migration-20261222/venv3153-base-sync/bin/python -B -P -m connector_native_tests.apache_catalog --apache-prefix /var/tmp/codex/ModSecurity-conector/runs/rust-migration-20261222/apache-2.4.72/prefix --worker-parent /var/tmp/codex/ModSecurity-conector/finish-nine-apache-workers-20261230-v2 --mpm prefork --case tests/cases/no-crs-baseline/deny_response_header_marker_403.yaml` | Exit 0; original P3 YAML case PASS; 1 original case plus 1 readiness transaction, 10 events, 2 normal P5 cleanups. | Original-case actual-host layer; client body 239 bytes equals access-log body 239 bytes. |
| `cargo test --locked --offline -p modsecurity-connector-apache --lib` | Exit 0; 10 passed, 0 failed, 0 ignored. | Rust component tests in the same emitted ABI target. |
| `cargo clippy --locked --offline -p modsecurity-connector-apache --all-targets -- -D warnings` | Exit 0. | Warnings-denied all-target Clippy in that ABI target. |
| v2 supervisor aggregate | `PASS`, exit 0; 2026-12-30 09:59:03–10:01:33 UTC. | This bounded local phase; no hosted CI or full-profile claim. |

The table reproduces the literal native argv from the retained result. Framework PR `345` retains
its own source boundary; none of the Parent PASS results is inferred from it.

## Security impact

This package concerns migration behavior and evidence tracking. No C findings
or new security assessment are included. Existing validation and test
requirements remain applicable.

## Runtime evidence

All statements in this section are bound to implementation
`ab813205e5a9b6d361314d9cb2c43e510dc28cd4` and Framework
`df38935ade8ef9a1d0eea22f0e26b0abbc40519c`, profile
`apache-rust-native-prefork-h1`, physical Rust `1.100.1`, Apache `2.4.72` and
libModSecurity `3.0.19`. Both summaries record the Parent worktree as dirty and
the Framework worktree as clean; the exact source digests below identify the
observed snapshot. These are not clean-HEAD or later-HEAD runtime claims.

| Binding | SHA256 |
| --- | --- |
| Parent Rust source bundle | `554b3b13fc0dbfb246318f93d6537f39791849a600b766425129c4fd1d5ec621` |
| Framework source bundle | `ea56fd4aacc918255ddd33d16e431271c64c9a26e44d3ccf3f1290c2d697b942` |
| Selected response.rs | `8b5b6951859700508fad0b2c8a65146c9a95cb0f2ec9676a661cd376e573b30e` |
| Rust DSO used by both host runs | `a67a6964fda00f31b63b02e2cdb14b7564d90ca342ac3d90d392836c54dff140` |
| Apache ABI identity in both runs | `e66a15ee315b183471d477271120baf6e9f7f6241db151585207f338d1f2848d` |

The empty-response GET/P4 check uses actual native rule `992006`. Its original
response record has 0 bytes seen/inspected, `eos_seen=true`, and
`headers_sent=false`, `body_started=false`, `response_committed=false` at the
native deny. The client receives HTTP 403. Zero inspected original entity
bytes do not mean the generated denial page has no bytes.

The unchanged original P3 YAML case produces HTTP 403 with 239 client body
bytes and 239 access-log body bytes. Its one original transaction is distinct
from the extra readiness transaction. Both host summaries verify original
Common projection/links and complete cleanup: master exit 0, process group
gone, private worker projection removed and echo backend stopped. The same
ABI target is used for the Rust tests and Clippy; the DSO digest stays unchanged.

Retained private receipts under `finish-nine-profiles-20261230/`:

| Receipt | SHA256 |
| --- | --- |
| `apache-native-stable-prefork/result.json`, preserved setup STOP | `cfc6e6449471a758068bc1f552e79cd957ce405aaffc6cd6a2ecbfdf2655b18e` |
| `apache-native-stable-prefork-v2/result.json` | `903a2d6524ccfe06d8c2415adaa1a70b03400613b1794ba295dc8a79f3bf38de` |
| `apache-native-stable-prefork-v2/output/native/apache-native-h9zt5lgf/summary.json` | `61dc97bbaffca1daac65f5c09748fe67786148911c7797680c2d346e9896c663` |
| `apache-native-stable-prefork-v2/output/catalogue/apache-native-4sag37f3/summary.json` | `17d07c1f74737b4bdd6523eb9f82b9bac4bc4306cacaed4392c1374da3a7ed25` |
| `traefik-external-host-api/SOURCE_READY.json`, private proposal only | `b720f78505006707b70186808e115d6cbc58a9dcf0d0e7a7c7e2d487ab43d874` |

No product code is changed by this record update. A subsequent documentation
revision does not extend the recorded runtime evidence to a different source
or profile. Full profile acceptance remains `0/9`.

## Known limitations

The full migration is unfinished. The 273-path worklist plus embedded and
patch implementations remains open. This package now has the bounded Stable
Prefork/H1 observations above; Worker/Event for this response-source checkpoint,
MSRV and additional original P2/P4 catalogue cases remain `NOT_RUN`. Further
Apache/profile acceptance and all remaining equivalence/retirement decisions
remain open. Traefik's full native-UDS requirement remains unchanged and blocked
on the external API and subsequent implementation/acceptance, not reduced to
bounded buffering.

## Remaining risks

The passing package does not cover every MPM, compiler, protocol, lifecycle,
concurrency, load or remaining implementation requirement. Host effects and
original cases outside the bound runs require their own evidence. The private
Traefik proposal specifies a prerequisite, not its availability or successful
runtime implementation.

## Checks not run and rationale

No test/build/Clippy/native command was rerun for this documentation update;
the actual v2 results above replace the earlier corresponding `NOT_RUN` entries.
Current-package Worker/Event, MSRV, additional original P2/P4 cases and broader
profile acceptance remain `NOT_RUN`. All 35 proposed Traefik API regression
vectors are `NOT_RUN` and the API remains `NOT_IMPLEMENTED`.

Root reran the native Change Record checker after this update: PASS (structure
only), and reviewed the scoped EN/DE diff; `git diff --check` passes. Independent
readback of the retained native results also passes without extending their
scope. Hosted CI for this documentation head, updater replay and full-repository
bilingual/link checks remain pending. No new build, native test or scan was
performed for these documentation changes. No coverage percentage, full
migration completion, merge or latest-HEAD runtime result is claimed.

## Final diff and review status

This English/German pair preserves the native scaffold's required headings and
identity fields. The update records actual source-bound Apache results,
separates the initial setup STOP, preserves the open work and records the
full-function Traefik decision. Both files are updated together as Root adds
later packages/results. Status remains `IN_PROGRESS`, `0/9`. Root owns final
validation, commit, push, PR progress and integration.
