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
| MTP1 qualified Parent revision | `02034754fe3927d92836903bed8fa230c722e186` |
| MTP1 qualified Framework revision | `09af377d815a7fa4bce955a19997c822cd91ed71` |

Status: `IN_PROGRESS`. Full profile acceptance: `0/9`.
This record follows the current Parent migration PR and is updated for later
packages in that same PR. The Apache results below qualify their recorded
source snapshot and Prefork/H1 conditions only. A later documentation commit
is not another runtime execution or a latest-HEAD qualification.

## lighttpd Rust host ABI library, 2027-01-01

The new `modsecurity-connectors/lighttpd/host-abi/` contains the real Rust host
ABI library, actual bindgen/layout generator, SDK declaration wrapper, provider
inventory, attribution and EN/DE guide. Its standalone workspace does not add
an SDK prerequisite or new default cases to the root workspace. The component
lock is Cargo-generated from existing Parent package identities; no third-party
version is upgraded. Normal Parent host production and its separate Framework
Rust-host admission remain unfinished; the old C-patched consumer is unchanged.

A fresh ordinary Cargo run on physical Rust1.100.1 passes all33 pure and all36
native owned methods with0failed/ignored/filtered. These represent36 unique
definitions across both feature selections. All21 real SDK type records produce
compiled Rust const assertions; bindgen emits0extra runtime layout tests.
Actual NM output defines each of the33required Rust exports exactly once.
Static archive `38a8c5cd70cb33c83599a1d6132497c0080b90b139205ae3fad284910cb13ea6`
and both real test ELFs are independently rehashed. Result `8437c90c` and
independent artifact review `95ed2180` bind source snapshot `1ec3ee2a`,685inputs,
five tools, selected lighttpd1.4.85 declarations and libclang21.1.8. The original
release C files stay unchanged; the fresh SDK projects only four declaration
headers. The selected native features include the actually defined HAVE_SPLICE.

Earlier failures remain retained: the existing range test first returned-2
instead of0after EOF; clamping the signed remainder fixes it without changing
assertions. The first native build then reported13SDK-name diagnostics; six
constant aliases now evaluate actual header macros, and the layout generator
maps C `proc` to actual Rust `proc_` without changing the C field/offset.
No handwritten numeric ABI layout or C implementation shim is introduced.

The first strict all-target Clippy follow-up retains its FAIL. The corrected
snapshot now passes the normal 33/36 tests,21SDKlayouts,33exports and all-target
Clippy with `-D warnings`. Result `3bac00b3` binds source `01cf5e07` and archive
`e9f0435d101066126af9f72514d14dacb7aa46d2fd8cb4d7e69d982623f630d1`.
The original V3 qualification is losslessly retained in a read-back-verified
47-member capsule. This follow-up uses normal Cargo dependency caching in the
current unsealed component workspace; it does not claim another cold target.
Owned API safety contracts, tuple initialization and an identical u32 cast are
corrected. Generated bindings use the same isolated generated-module lint
boundary as the existing Parent FFI modules; owned code retains strict linting.
The existing const assertion also rejects an actual SDK/feature mismatch.

Rust1.90, Parent9, actual external object/rebinding/delegate proof, final
host/module linkage and runtime acceptance are still open. This library
checkpoint does not replace the live C-hook path or accept a profile.
Full migration remains IN_PROGRESS,0/9. Source-pair admission and actual new-head
CI are separate delivery evidence; historical065cbdb3does not qualify new files.

### Public SDK projection and real external objects

The new offline project_sdk.py and byte-identical declarations-only.patch
make the source step reproducible through the checked-in version contract.
Eleven frozen Framework behavior methods first fail solely on the absent
implementation, then all pass without skips. Ruff and functional source review
pass. Scoped stdlib measurement covers217/268 executable projector lines
(80.9701%, line coverage, not branch coverage); no package is installed. The
normal55-test aggregate passes separately. The literal patch uses the same
exact-file Git whitespace data attribute as the existing release-pinned patch;
its context bytes and upstream indentation remain unchanged. The actual CLI
projects the selected official897120-byte archive:
340files/5632313original bytes, with a complete readback identical to the
configured SDK source (`0ca41296` receipt). Its source-only phase uses6537600B
within its separate16MiB reserve. A preliminary metadata-only forecast wrongly
assumed less than4MiB and stopped before creating an output; the measured
5.6MB size is retained and financed, not hidden by changing product limits.

A separate real CMake run now builds all59 fresh objects:58 active product
units and the original Lemon generator. Original release files, config.h,
nine configured recipes and actual BUILD_TESTING=ON stay unchanged. Original
warning/ABI flags and18additional section/inlining controls remain. Result
`bb8f0d88` binds actual object/tool/command identities and timestamps. The
observed SDK-stage peak is19925848B and compiler-TMP/other peak254154B; the
original140GiB/free-space limits remain. This is external object production,
not a Rust-bound final host or runtime qualification. Rebinding, six original
helper aliases, final33-provider link, Parent9 and host acceptance remain open.

### Parent owner: development and typecheck checkpoint (2027-01-01)

The opt-in `native-rust-host-abi2` feature activates `native-patched` and the
Parent owner registry/`Box` slot helpers. The seven-file OwnerV3 overlay covers
the lighttpd package manifest, build script, native adapter and its four owner/
slot implementation/test modules. It selects the actual generated SDK through
`LIGHTTPD_HOST_SOURCE`, `LIGHTTPD_HOST_BUILD` and the NUL-separated
`LIGHTTPD_HOST_CLANG_ARGS` file. The legacy build/reset code and three existing
native test definitions remain byte-identical when the new feature is absent;
no dependency or lockfile changes accompany this checkpoint.

The frozen Parent package passed `cargo clippy --all-targets` with
`--locked --offline`, `--no-default-features --features native-rust-host-abi2`
and `-- -D warnings` on physical Rust `1.100.1`, libclang `21`, lighttpd `1.4.85`
and libModSecurity `3.0.19`. Result `2ac2a5ec` and log `9d61382c` bind that private
source projection; later publication is not a new native run. All nine owned
native methods are type-checked, not executed as a complete native suite.
The four std-only slot methods actually passed separately on Rust `1.100.1`
and `1.90.0` (result `1ea0c1cb`). The earlier library-only command exited zero;
its wrapper retains its resource-limit FAIL (`0b252a5e`), independently of the
later successful all-target typecheck. No old failure is relabelled.

Full native-nine execution, full host-ABI MSRV qualification, final external
rebinding/delegate linkage, the Rust-host builder and Framework consumer, and
HTTP/profile acceptance remain open. Earlier host-ABI library results are not
rerun or renewed by this Parent checkpoint. This development feature is not a
completed Rust-host build/runtime entry point. Status stays `IN_PROGRESS`,
full acceptance `0/9`; other profile histories and existing consumers remain.

### Parent genuine Native9 test-link checkpoint (2027-01-01)

The public source now includes the exact three-file V3 overlay: the lighttpd
manifest, build script and `build-support/host-test-link.rs`. The opt-in
`native-rust-host-test-link` feature enables `native-rust-host-abi2` and consumes
an absolute `LIGHTTPD_HOST_TEST_LINK_ARGS` file of NUL-terminated UTF-8 arguments.
It preserves the selected 56-object order, ordinary Rust archive, the closed list of 53 permitted
retention names and library suffix. Genuine runner objects may use their
original basename or exactly two ASCII digits plus a hyphen and that basename.
Input SHA/SDK/compiler qualification remains producer-owned. The real server
`main` is renamed only in a separate test-link copy; no C provider or layout
fixture substitutes for the selected external C/Rust definitions.

The permanent `tests/host_test_link.rs` Cargo integration harness imports that
helper with `#[path = "../build-support/host-test-link.rs"]`, references `emit`
and retains all eleven V3 parser methods inline without changing assertions.
Those cases actually passed on physical Rust 1.100.1 and 1.90.0 (`9a73d87b`);
this source integration does not claim another execution of the new Cargo
harness. SPDX headers and physical Rust1.90 formatting are retained. The nine
target assertions, existing view/stock/patched tests, legacy route, Root lock,
dependencies, pins, gitlink and MRTS are unchanged.

A normal physical Rust 1.100.1 Parent run used `cargo test --locked --offline
--lib -p modsecurity-connector-lighttpd --no-default-features --features
native-rust-host-test-link` against the real generated SDK and genuine providers.
The raw test log `683f4740` reports 15/15, 0 failed/ignored/filtered: 9 target methods,
4 existing view methods and 2 stock/patched methods. The original aggregate result
`0af46b0e` remains FAIL because Root postprocessing mistakenly counted all 13
`native_patched::*` methods as exactly 9targets. That counting error occurred
after the successful Cargo test process; Clippy was not reached by that wrapper.

Independent readback `9158cc36` confirms the 15 names and exact 9 target subset,
all 115 NUL-file link arguments (56 genuine objects and 53 retention roots), the bound
Rust archive `e9f0435d` and 2260 rehashed protected files. Its claim is bounded to
actual tests/link-input/artifact readback. The registry-before comparison was
Root-owned process state and is not independently repeated by that review.
Separate result `1c1c09a3` / log `671070ed` records actual all-target Clippy
`-D warnings` PASS for the same library/test-link scope; the independent readback
has not rerun or independently qualified that Clippy command. The source
projection uses lighttpd 1.4.85, libclang 21 and libModSecurity 3.0.19.

Earlier object result `6421835e` and independent review `435280a0` qualify the
23 rebindings, six pure-C helpers and 20 genuine C aliases before test linking.
A separate six-tool link run now produces the real host and two separate module
DSOs from the 56/1/1 inputs (`0f23fb0d`), verifying all 33 Rust exports, 20 genuine
C aliases and `main` with original inputs retained. Normal Parent
`cargo build --lib` with `native-rust-host-abi2` and without the test-link feature
also passes (`9fcdb7f5`): native module
`619c4a1db65d487bc70eff310cdefe3721bced1960d48839244e2ae205680ef1`,
1687440 bytes. Independent actual-artifact review of these new link/module
outputs remains pending. No host was executed. Full native MSRV,
Rust-host builder/Framework consumer integration and HTTP/profile acceptance
remain open.
The source metadata adds only the helper and permanent harness:358 Parent plus
127 Framework inputs, 485 complete references, 13 Core+1 offline and unchanged
70 selectors/92 default cases. No new public profile is introduced. Formatting
and canonical metadata authors are the integration checks; current-source
Cargo/harness/docs/admission and hosted CI checks remain separate Root work.
Full migration remains `IN_PROGRESS`, 0/9.

## NGINX buffered-response integration, 2026-12-30

Ten Rust files integrate explicit body modes, bounded anonymous response capture,
single-use allow replay and generated precommit denial. Default streaming and
original Core ownership remain. Body/header close controls follow the selected
unchanged NGINX1.31.11 caller contracts; no-body P4 explicitly keeps header-only
semantics and pending generated output permits only empty drains.

The final private output tests are identical across actual Rust1.90.0 and1.100.1:
27 run,0failed/ignored/filtered after real RED20pass/7semantic assertion failures.
The earlier26-test checkpoint remains retained. Root checks all ten source hashes,
reviews the two prior functional blockers and formats only the integrated copies
with physical1.90; private source/tests remain immutable.

The following normal Stable qualification is recorded on 2026-12-31.
The qualified Stable checkpoint uses Parent
`1064c09d57a9bff3aadb779c19247e619bf56c72` and Framework
`9e7ff47907235a625252c8d49d4c35175318943f`, unmodified stock NGINX
`1.31.11`/H3, SDK `3.0.19` and physical Rust `1.100.1`. The full normal
package/FFI build passes; all 36 lib tests pass with 0 failed/ignored/filtered,
and all-target Clippy passes with `-D warnings`. Module
`682bcb6965ba43f28388ef3edd100dd24656fa3b3b9745354e6c0b042415b4ab`
remains unchanged after qualification.

Result `nginx-buffered-stable-resume-v1/result.json` (`4ceff5c9`) and independent
`independent-qualified-review-v1.json` (`be2a21ac`, 53 checks/0 findings) record this
checkpoint. The new
`productions/nginx-1.31.11-rust-1.100.1-BUILD-REVIEW.json` (`fbae259d`) passes the
ordinary Framework `select_artifacts` consumer with 26 inputs and no rebuild.
The historical DRAFT, initial STOP and 58 product keepers remain unchanged.

The subsequent Framework startup correction keeps all 35 existing catalogue tests,
15 original-phase tests and 5 new startup regressions; the integrated 55-test run
and Ruff pass. This does not change the build's recorded source identity.
The MSRV result `c1f82228` passes the full normal package/FFI build on physical
Rust `1.90.0`, all 36 unfiltered lib tests with 0 failed/ignored/filtered and
all-target Clippy with `-D warnings`. Its module is
`ab99bb9c3a4ccbc3077926126f3477d4a2a21da89c744f68a7a4ed4ce4314d21`.
Independent data review `d54902f5` covers 15 groups and remains a partial review.
Root completed its seven remaining groups in
`root-completed-qualified-review-v1.json`; no independent overall PASS is claimed.
The MSRV PASS BuildReview `16defc2c` passes the actual ordinary consumer.

The actual H1 original-case run uses Parent
`e6f4249c3bd1b8cad53c5eeaccbfe56ac922e0e5` and Framework
`95b29e1945740bf0d96f0948dba54f9ae12d1da8`. Each compiler runs four normal CLI
lanes with five unchanged denial originals: the P1 pair and P2/P3/P4.
Together these are eight CLI runs, 10 transactions, 42 events, 10 normal P5
cleanups and four Origin requests; HTTP and native readiness transactions are
both 0. Every cleanup group ends with 0 PIDs. Result `f810d043` and independent
stored host review `f0c430fe` pass; compiler results remain separately identified
as Stable `0382161d` and MSRV `d60d1fe9`.

The new H3 run on Parent `2b82f642` / Framework `a24fa31a` passes both
physical compilers using the unchanged qualified modules: two normal CLI runs,
42 HTTP cases, 40 native transactions, 192 events and 40 normal P5 cleanups.
Each Buffered-Allow returns exactly18 body bytes with digest `c09c17ba` and
retains its original worker/transaction owner through precommit P4/EOS and P5.
Result `53551cd9` and independent stored-data review `920d67dc` pass. All initial
and reloaded workers use65534; cleanup is unforced, with0 remaining host PIDs.
The first preflight BLOCKED77 result `26a3602e` remains unchanged; one explicit
public www chmod0755 fixes umask0077, with genuine RED/GREEN and101 lane tests.
The new H2 runs on Parent `dd3f2899` / Framework `6a373347` pass on both
compilers: two normal CLI runs,36 HTTP cases,34 native transactions,162 events
and34 normal P5 cleanups. Initial/reload TLS1.3/h2 wire data, physical Strict/
default-Off resets, HEAD, parallel/follow-up traffic and original owners pass.
Result `03f8e073` and independent stored-data review `c95b5d01` pass. Artifacts,
worker UID/GID65534, mappings and complete unforced cleanup are verified; all
prior H3 evidence remains unchanged. This H2 lane adds no Buffered-Allow claim.
Remaining profile and legacy-retirement criteria stay open; full acceptance
remains `IN_PROGRESS`, `0/9`. Source closure stays `321+127/full448`.
Raw data, STOPs,58 keepers and partial reviews remain preserved. The retired
Stable Target must never again be a compiler target. Earlier dated host results
retain their own source/artifact identities.

The Framework original-case adapter, preceding-phase event correction and source
registration are separate Framework work. No C reference is retired on these
build/unit results alone.

## Motivation and problem statement

The user requires complete replacement of project-owned C/C++/Go implementations
with functionally equivalent Rust and completion of all nine retained profiles.
The starting worklist inventoried 273 C-family/Go paths; embedded implementations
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

Separately, the Framework Rust MTP1 test peer now passes Stable/MSRV component,
service, four-unit and strict-Clippy gates with independent data reviews. Root
removed only its qualified Go test fixture locally; productive Go middleware
and the native-UDS external-API requirement above are not retired.

## Changed files

- Parent implementation: `modsecurity-connectors/apache/src/ffi/response.rs`; integration is owned by Root.
- `modsecurity-connectors/README.md` / `modsecurity-connectors/README.de.md` and `docs/AI-HANDOFF.md` / `docs/AI-HANDOFF.de.md`: current nine-profile scope, source-bound peer results and remaining requirements.
- `reports/audits/change-records/CR-20261230-rust-profile-completion.md` and `reports/audits/change-records/CR-20261230-rust-profile-completion.de.md`: this paired progress record.

Later Parent packages update this same record and file list. Framework
GET/P4 callers, tests and metadata remain a separate change. The Traefik API
proposal is private task material, not another versioned report or product
implementation. This Parent record is updated alongside the existing Framework record pair;
the Framework fixture removal belongs to its separate source change.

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
| Recorded Stable/MSRV Rust-peer tests and all-target Clippy `-- -D warnings` | Exit 0 on each compiler; 4 Rust tests each, 0 failed/ignored; scoped Clippy PASS. | Peer source pair and receipts below. |
| Recorded Stable/MSRV component and product-service peer runs | Four runs PASS; 16 normal transactions / 64 original events / 16 normal P5 in total. | Signal controls counted separately; no Traefik-host qualification. |
| Independent Stable/MSRV stored-data reviews | PASS for both retained result sets; no new native execution. | Exact independent review hashes below. |

The table reproduces the literal native argv from the retained result. Framework PR `345` retains
its own source boundary; none of the Parent PASS results is inferred from it.

## Security impact

This package concerns migration behavior and evidence tracking. No C findings
or new security assessment are included. Existing validation and test
requirements remain applicable.

## Runtime evidence

The Apache observations below are bound to implementation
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

The Rust MTP1 component/service peer is qualified on the separate recorded
Parent `02034754fe3927d92836903bed8fa230c722e186` / Framework
`09af377d815a7fa4bce955a19997c822cd91ed71` source pair, with SDK `3.0.19`.
Stable physically uses Rust `1.100.1` / LLVM `23.1.5`; MSRV uses Rust `1.90.0`
/ LLVM `20.1.8`. Each compiler passes the four `mtp1-rust-client` Rust tests
(0 failed/ignored) and warnings-denied `mtp1-peer-fixture` all-target Clippy.
Each compiler also passes both component and actual product-service peer mode:
each run has 4 original native transactions, 16 original events and 4 normal
P5 cleanups. Across these four runs: 16 normal transactions, 64 original events,
16 normal P5 cleanups.

Each normal service run records 13 observer frames and 2 expected EOF
observations. Its separate admission/signal controls are not normal-run counts:
each compiler has one signal-control transaction with 4 events on its error/cleanup
path and native P5 cleanup. These two controls remain separate from the
16/64/16 total. All recorded owned processes, sockets and worker projections
are gone at completion. Independent stored-data reviews pass for both compiler
runs; these readbacks are not additional native executions.

The summaries bind Parent Rust source digest
`554b3b13fc0dbfb246318f93d6537f39791849a600b766425129c4fd1d5ec621`
and Framework source digest
`946a49fa07e44a7e41e1e422ede3bb251d9ccb5949f29fe64f9e89f7d2714b73`,
recording Parent dirty/Framework clean. This is peer-contract qualification
of those snapshots, not a clean/latest-HEAD or actual Traefik-host result.

After both qualifications and independent reviews, Root locally removed only
`connector_native_tests/fixtures/traefik_mtp1/rust_peer_test.go`.
Its original bytes remain at historical Framework Git reference
`09af377d815a7fa4bce955a19997c822cd91ed71:connector_native_tests/fixtures/traefik_mtp1/rust_peer_test.go`,
SHA256 `ae31180b603b802ed4fb9bed047c91103ea6ea77d25b906dd799fe622bea4a7a`.
This closes that test-peer replacement gate; productive Go middleware, actual
Traefik host acceptance and all nine-profile completion remain open.
No current source-delivery or later-HEAD runtime result is inferred.

| Peer receipt | SHA256 |
| --- | --- |
| `traefik-rust-peer-stable-v1/result.json` | `6139692ac01fa8f4558ca3945f27b412f24d86f886af87b308413364e62777a6` |
| `resources/mtp1-stable-independent-data-review.json` | `a78223aa279e95f2d09c68bbec2d3837eb5490268c11aaaf2eaa07851be69551` |
| `traefik-rust-peer-msrv-v1/result.json` | `491395b59d90bba1dfa2df300017431a0a2270965632dd2fdacc98015715b5ac` |
| `resources/mtp1-msrv-independent-data-review.json` | `4419720b958f03858fea34dc93588f9bf0cf783353ddbc7dcfbada657c57e4d8` |

## Known limitations

The full migration remains unfinished. Remaining C-family/Go, embedded and
patch implementations and all nine full-profile gates remain open; the current
tracked C-family/Go/include count is272 (Parent123/Framework149), after the
one qualified test-fixture removal. Apache Worker/Event,
MSRV and additional original P2/P4 catalogue cases at its response-source
checkpoint remain NOT_RUN. The MTP1 peer component/service/compiler gates above
are closed for their exact pair; they do not close actual Traefik/productive
middleware or full native-UDS acceptance. Its full requirement and external API
prerequisite remain unchanged, without buffered reduction.

## Remaining risks

The passing package does not cover every MPM, compiler, protocol, lifecycle,
concurrency, load or remaining implementation requirement. Host effects and
original cases outside the bound runs require their own evidence. The private
Traefik proposal specifies a prerequisite, not its availability or successful
runtime implementation.

## Checks not run and rationale

The retained Apache and later Stable/MSRV peer results are observed successes;
none was rerun for this four-record documentation update. Apache Worker/Event,
MSRV and further original P2/P4/full-profile checks remain NOT_RUN at its bound
checkpoint. All 35 external Traefik-API proposal vectors remain NOT_RUN and
that API remains NOT_IMPLEMENTED. Actual Traefik host/productive middleware
and complete profile acceptance remain open.

The official archive author now includes direct Rust fixture tests without
selecting them automatically: genuine RED then the same eight Python tests
GREEN, Ruff/AST PASS. Its generated archive records 9863 available definitions
in744 source records, including the four actual MTP1 Rust tests; the retired
Go definition is absent. Default70 selectors/92 cases and Rust13 selectors/13
cases remain unchanged; both official binding authors pass unchanged. The
13 peer Python tests also pass after Go removal. All five standalone Framework
documentation checks and the Parent bilingual/link and record-schema checks
pass. The first Parent bilingual invocation lacked CONNECTOR_REVISION and
stopped before checking; the explicit0203/09af context-correct invocation passes.
Final delivery/current-head CI remains pending. No new native execution,
coverage, full migration, merge or later-HEAD runtime result is inferred.

## Final diff and review status

The existing bilingual record identity is preserved. The bounded MTP1 peer
compiler/component/service gates are closed on their exact recorded source
pair; the qualified local Go-fixture removal is recorded separately from
unproved actual Traefik/productive middleware/full-profile acceptance.
Apache evidence retains its original source pair and scope. Root owns current
authors, documentation, Git/delivery and CI. Status IN_PROGRESS, full acceptance 0/9.

### Retire the unused embedded C-mock driver

Parent removes only `tests/cargo-test.rs`, an orphan Rust script embedding a
C mock. No executing Cargo/Make/CLI/CI caller was found in the reviewed project
paths. The active `mock` feature continues selecting
`modsecurity-rs/src/mock.rs`; the real caller remains
`ci/tools/run-rust-tests.sh`. The ten existing `mock_ffi_test.rs` tests passed
on Stable/MSRV in existing Rust CI52730684124 at02034754; the eight reviewed
replacement/caller blobs are unchanged. This removal adds no C/Go fallback,
dependency or change to the actual Rust mock implementation. The exact retired
source remains available at preceding Parent9827d4df.

The separate Framework change removes precisely this canonical registry path
and derives311Parent+124Framework bindings (14complete rows of435) with the
new explicitly selected `--refresh-rust-membership`. Its normal digest-only
authoring and source-admission guards remain intact. Eleven meaningful new
regressions retain all eleven old tests: observed22tests/24assertion-failure
RED, then identical22GREEN/0skips, independent functional review, Ruff and
93.617% author line coverage. These are Framework checks, not Parent host
acceptance. Final committed combination validation and normal checkpoint
delivery remain pending until the exact new source pair is recorded below.

The separate prior Framework resource-smoke retirement is f01bd965; together
with its Go-peer retirement the current tracked C-family/Go/include count is
123Parent+148Framework=271. Removing this embedded fragment's `.rs` container
does not change that extension-based count. Productive Traefik Go, lighttpd
C hooks and remaining connector work stay open, with full acceptance0/9.

### Authenticated retirement checkpoint

Actual CLI source admission passes on Parent
`7c0970a1a5ab6d5af1fa551aa693575ac6034866` and selected Framework
`c74759603dc4d93bc947d464e2ee3a04fe8a59c5`, using explicit exact development
revision, `rust-product-v1` and `--check`. It admits13core cases and1separate
offline definition, selecting13cases/13executions; admission SHA256
`bf456257c98e87abd400366cb92616a6e9945d1eba1bd65f0349a92070446c5e`.
This validates sources/catalogue, not native execution or a profile. The
production gitlink remains42f34b33 and still requires its separate workflow.

The strict check first found24public source files in the task-owned Parent
checkout with private-umask permissions. All311contents were blob-identical.
Root restored only their exact Git-recorded644/755modes, with per-file
identity/hash rechecks; no original-user checkout or source bytes changed.
Mode validation remains strict. All47focused units, Ruff, canonical authors/
archive and five Framework documentation checks pass; Parent bilingual and
record checks also passed. Full migration remainsIN_PROGRESS,0/9accepted.
Further documentation heads preserve this exact source-proof identity.

### Sonar configuration after Root test retirement

Actual Parent109 CI run52767016253/job163321867376 verified the bound source
then failed before analysis: sonar.tests referred to the removed Root tests
directory. Remove only that obsolete property and the unused test-inclusions
property, with matching strict workflow expectations. The same three source
roots still contain all217tracked retained Rust files, including crate-local
tests, with the same **/*.rs inclusion. The inline verifier now rejects a
missing configured source directory and a new Root test outside those scopes.
No coverage exclusion, source exclusion or scanner option is added; exact SHA,
clean checkout, official signed scanner and terminal Quality Gate stay intact.

Framework executes the real inline Python with a bounded read-only Git index
fixture. Eight methods show RED(5previousPASS/3newassertions/0errors/skips)
then GREEN8/0errors/skips; all eight method ASTs are preserved. Only the old
helper's exact property-key set changes7→5. Ruff and diff checks pass. No local
scanner runs; the ordinary next-head workflow remains the actual analysis and
Quality Gate proof. Other failing current gates are not overridden.

### Buffered Apache response: integrated source and bounded qualification

The next Parent increment adds opt-in `modsecurity_response_body_mode buffered`
and explicit/inherited `modsecurity_response_capture_limit` in `1..=67108864`
bytes; `streaming` remains the default. APR spooling holds original output until
EOS and completed P4, then allow replays once. HTTP replacements retain Apache's
error handler and real transport decisions retain its connection-abort path;
limits/errors do not select a streaming fallback. Native engine limits stay
separate. The three new Rust files under `modsecurity-connectors/apache/` are
`src/buffered.rs`, `src/buffered/tests.rs` and `src/ffi/buffered.rs`. Eight existing
Rust files wire configuration, context, generated SDK declarations and request/
response handling. The paired [Apache README](../../../modsecurity-connectors/apache/README.md)
documents modes, limits, child quotas and remaining host obligations.

The actual v4 qualification uses the isolated source basis Parent
`473098e2863d36e2c58f1f38990d8fc375884478` / Framework
`2a906c39591068317d5b058005f9d89caa744634` plus full implementation patch SHA256
`6c498b96fa7e8062e23bc872037d3353da391227a10961b68ae86a2f05114811`.
All eleven integrated Rust files now match that qualified snapshot; the README
changes are documentation follow-up. This is not a new committed source-pair
admission. The earlier v3 candidate passed the build and all 30 library tests but stopped
Clippy on two immutable-loop-condition diagnostics. V4 reads each APR-mutated
ring head afresh and explicitly breaks at its sentinel. No warning suppression
or changed loop body replaces that correction; all 30 test definitions remain byte-identical.

The observed physical tools are Rust/Cargo/rustdoc `1.100.1`, Apache SDK
`2.4.72` and external libModSecurity `3.0.19`. These exact commands each exited0:

```sh
cargo build --locked --offline -p modsecurity-connector-apache --all-targets --message-format=json-render-diagnostics
cargo test --locked --offline -p modsecurity-connector-apache --lib --message-format=json-render-diagnostics
cargo clippy --locked --offline -p modsecurity-connector-apache --all-targets --message-format=json-render-diagnostics -- -D warnings
```

All-target build and all-target Clippy with warnings denied pass. The library
run passes 30 tests with 0 failures, 0 ignored and 0 filtered. The four transport-status
regressions are included in the always-built module:

- `buffered::transport_rejection_tests::done_routes_each_real_transport_decision_to_abort`
- `buffered::transport_rejection_tests::done_does_not_make_another_terminal_action_a_success`
- `buffered::transport_rejection_tests::other_negative_and_nonterminal_statuses_stay_errors`
- `buffered::transport_rejection_tests::http_replacements_keep_the_existing_status`

The run finished in `49.103774 s`; all task-owned child processes exited.
Result SHA256: `0eea5b216d63fb3cb6e58289774564703f9851ba03067c0105aeb688ef14db6f`.
Built module SHA256: `334bb974af50d2b085f6983bfe0664cd33f64eacf52c2caa6aa693307ffa034f`.
Executed test ELF SHA256: `8e8480a22130b056a75c3c86321ad77f3c013fe8db4699d94463ff1645a2d953`.

The separate Framework registry changes 311→314 Parent paths. Its derived target
is 314 Parent + 124 Framework bindings, with 14 full rows of 438 indices. Official author
refresh and admission of the new committed pair remain separate checks;
no such PASS is claimed here. Default 70 selectors/92 cases and 13 core + 1 offline
remain unchanged. The production gitlink/pins require their separate workflow.

This qualification proves isolated build/unit/Clippy only. No new Apache host
run, original full-body P4 success, Worker/Event runtime, complete new-change
MSRV, protocol or load acceptance follows. Earlier host evidence retains its
original pair. Full migration remains IN_PROGRESS, with 0/9 profiles accepted.

### Shared phase-release gate and qualified C-reference retirement

The integrated `modsecurity-core::phase_release` contract reuses the unchanged
`Phase` type. `PhaseRelease` records ordered P1/P2/P3 only for exact final_allow1;
other records latch Stop. P4 is not a valid record. `check` accepts P2/P3;
unsupported boundaries, including a P4 query, return Stop without mutation.
Explicit stop is idempotent. Host buffering/finality/lifetime remain external.
The new module/tests are wired through the existing Core `lib.rs`, without a
C ABI shim. All14frozen new tests remain byte-identical; the existing two Phase
tests remain unchanged. After no active consumers in the current Parent and Framework checkouts were found
and the full Core check below passed, the matching reference files
`common/include/msconnector/phase_release.h` and
`common/tests/phase_release_test.c` are retired. Retirement receipt SHA256:
`fc58895d2c2c34522700927f3e0f8e5b1ab97237b1022c85981dd9549811a931`.

The actual physical Rust/Cargo/rustdoc `1.100.1` qualification executes:

```sh
cargo build --locked --offline -p modsecurity-core --all-targets --message-format=json-render-diagnostics
cargo test --locked --offline -p modsecurity-core --lib --message-format=json-render-diagnostics -- --test-threads=1
cargo clippy --locked --offline -p modsecurity-core --all-targets --message-format=json-render-diagnostics -- -D warnings
```

All-target build and all-target Clippy with warnings denied pass. The entire
unfiltered Core library suite passes561tests, including all14phase-release
methods, with0failures,0ignored and0filtered. Run duration is `57.986263 s`;
all owned child processes exited. Result SHA256:
`e00168763cfd5c61f52717127f8c76f8e8746acc7c11fc8e593002b52044a881`.
Executed Core test ELF SHA256:
`db6c27501aecc9347dad94ea1106d6f5a5d888aa227f126809843e17281f25f1`.
Built Core rlib SHA256:
`02fd989aa2913f838202604381a587dfa7649536cdad3a994a3333310ab0d55c`.
Independent stored-data review passes, SHA256:
`752ecfa83e0fcde3314219dccaa7a156fa94f1f7a1368354a92e6ba33437114e`.

Earlier real standalone tests passed16cases per compiler on `1.100.1` and
`1.90.0` (14new contract cases plus2existing Phase cases). They are not a full
Core-MSRV result. Whole-Core MSRV on this source and host execution remain
`NOT_RUN`. This is Core build/unit/Clippy evidence, not product-pair admission,
a new Apache host result, original full-body P4 acceptance or complete profile
qualification. Existing Apache evidence above is unchanged; overall acceptance
remains open at `0/9`.

The Core README pair documents the API and host obligations, corrects the
registry to nine canonical profiles plus the separate stock-translation route,
and replaces obsolete Go-test-peer descriptions with the qualified Rust MTP1
fixture. Productive Go middleware is still separate. The handoff records the
three-file Framework original-P2/P4 caller's36unit/Ruff result without claiming
a host run. Prior official Default/Rust/archive checks pass for316Parent+
124Framework,14rows of440sources (9886available definitions/744sources,
87native sources); five Framework documentation checks also pass before this
Parent-only documentation update. Parent documentation checks, new committed
combination admission and current-head CI remain separate follow-up; no future
revision or PASS is invented here.

### Original Framework intervention vectors retained in Rust

Four test methods appended to `intervention.rs::tests` preserve every original
input and expected result of the Framework intervention-normalization fixture:
38 CHECK sites expand to 41 vectors (3 redirect, 14 status, 7 request-limit and
17 response-limit). The production module, helpers and ten earlier methods
remain byte-identical. An independent source review matches all constructors,
field mutations and assertions, including raw disruptive=2 and None/empty
distinctions. This adds explicit coverage of existing behavior; no artificial
implementation RED or C execution is claimed. Rustfmt 1.90 check passes.

A real physical Rust 1.100.1 all-target Core build, all 565 unfiltered library
tests and all-target Clippy with `-D warnings` pass, with zero failed, ignored
or filtered tests. All fourteen phase-release and four new original-vector
methods are observed. Result `56bdb656f4564a1edbac07812b1fd958aca867ddcce26ce1e02c993003baf243`
retains overall STOP: its final artifact-metadata check omitted the exact
Cargo-generated `debug/libmodsecurity_core.d` sidecar. Independent stored-data
review `b56bc70c70286408363ecd353ab02521504f427c9ea125b69039d077bcbd949a`
confirms all stage logs, source316, artifacts, process cleanup and resource
guards. That sidecar's bytes/hash/mode/inode/link count are unchanged; only
timestamps changed. No other unexpected Target change exists. This supports
the stated code qualification without rewriting the original supervisor STOP.

The first attempt stopped before tests because its conservative reserve
calculation counted initial bytes twice after Cargo removed a temporary old
library. The separately reviewed next run reserves those initial bytes once,
retains every absolute limit and preserves the first STOP. Neither run changes
source guards, tests, warnings or quality gates.

Executed test ELF: `2749fa5fae39bc5e55280802fe8aafb1075e703a2815c89b2f215e00b661df7d`.
Built Core rlib: `0ce00a5b3895fc4e56a17826837d827119eca5b1c75b124cc3ec012f00014c1a`.
Full Core MSRV qualification of these four new methods and the Framework
caller/catalogue retirement follow separately. The C fixture remains present
at this checkpoint. No new host/profile result follows; full acceptance stays
IN_PROGRESS, 0/9.

### Original-vector MSRV qualification and Framework retirement

Parent CI run `52811779793` passes Stable and MSRV. The actual Rust/Cargo
`1.90.0` log confirms all 565 Core tests, zero failed/ignored/filtered cases,
and the four original-vector methods exactly once. Its tested PR merge is
`cc421f38caa0b1b27b1dcc7046aa24e4ae00982c`; the intervention source hash is
`b95ddb6ef255ebafb2002d7fa37efb6f13da9df5db07143c9eb55d0050a23092`,
byte-identical to Parent `5c513add`.

The separately delivered Framework `9cdc6549c569cb7301a91a73051e5460dbb4a9a6`
then retires the one matching C fixture and native recipe and updates its
Common caller to verified four-name Rust selection/execution. Nine behavioral
caller regressions pass after RED. Actual staged native inventory equality
passes with82 entries, retaining the existing equality assertion. Official
authors keep316 Parent paths plus124 Framework bindings; the archive contains
9,895 available definitions/744 sources/86 native sources. All five Framework
documentation checks pass. These are test/source facts; the entire legacy
Common lane, new real dispatch and full profile acceptance remain open. The
Parent recorded Framework gitlink and production revision pins stay unchanged.

### Preserve original event/JSON byte vectors

The original Framework `event_json_utf8_smoke.c` has 36 individual conditions.
Four new Rust methods preserve its exact escape inputs, provenance projection
and hash equality, JSONL state sequence, return/truncation flags and URI bound.
The tests were frozen before the production change; old methods retain their
bytes apart from one required `as_bytes()` fixture assignment.

`event::Protocol::requested_protocol` now borrows `Option<&[u8]>`, allowing the
original non-UTF-8 input to reach existing bytewise escaping. The writer checks
NUL bytes explicitly and retains every destination bound and validation step.
Hashing keeps the same field position and existing first-NUL-plus-terminator
helper. Core EN/DE documentation explains the caller's `as_bytes()` conversion.
No alternate event type, C shim, lossy conversion or unchecked conversion is added.

Source receipt `d0325eaa0f30b3801c2e6d043fb7333eda8b54c7fa848f94464402b3b1fd1546`
and Rust 1.90 formatting/parse checks cover this source increment. Actual
bounded static review `5e522ab5c220bf41943cd04364ce8b1d7f9201ee26b8cac9fcba5e31b2dc9872`
finds no concrete functional blocker. The actual
compiler, type, new-test, full-Core and host qualification are still NOT_RUN
at this checkpoint; an expected old-API type conflict is not a recorded RED.
The C fixture and its callers remain until matching qualification and migration.

### Subsequent verified Core and Apache checkpoint

Five unchanged Apache Framework originals now pass through three normal CLI lanes on Parent `9ef44f6b` / Framework `7b048479`, physical Rust `1.100.1`, Apache `2.4.72` Prefork/H1 and SDK `3.0.19`. The first lane covers header403, alternative429 and the26-byte P2-body403 case. Buffered P4 denies the27-byte original200 response before commit and replays the24-byte allow response exactly once.

The actual run takes94.133seconds: five originals plus three readiness transactions,36events,8normalP5 cleanups and8client/access/owner joins. All three lanes use ABI `e66a15ee` and module `c3441547`. Full EOS and all three precommit flags are checked for P4. All host groups/backends/projections are stopped;23 independently archived executable/project products retain their hashes/modes. Result `c2a3fb91` and independent stored-data review `0bb1b25c` pass. The original startup FAIL/STOP remains historical; it is not relabelled.

The Framework startup helper preserves the existing8s deadline, one successful readiness HTTP transaction and unchanged strict worker/reload checks. Fourteen identical regression tests produce genuine RED then73-test GREEN; Ruff passes. The reviewed source contract has316Parent+126Framework inputs in14complete unions; source admission `5429a1f6` passes on the published9ef/7b development pair. The recorded production gitlink remains unchanged. Framework7b passes five ordinary CI workflows; its Sonar gate still fails. Parent9ef CI has569Core tests passing on actual1.90.0 and1.101.0; the original event/JSON C fixture was retired separately in Framework5de8b419 after qualification.

Full profile acceptance remains0/9. These five Prefork/H1 originals do not close remaining MPM/MSRV/protocol/load requirements. The next NGINX private source revision addresses two observed functional draft blockers: valid close-status propagation and pending generated-deny output. Full package/FFI and NGINX host qualification remain open. The user-selected full Traefik native-UDS capability/API hold and private-local C-findings rule remain unchanged. Preserve all prior raw/source/product evidence and never reuse the four partially released targets.

### Public test harness and dynamic symbols (2027-01-01)

Root executed integrated `tests/host_test_link.rs` with `rustc --test` and
`-D warnings` on physical compilers 1.100.1 and 1.90.0: 11/11 passed per compiler,
without ignored or filtered cases. All seven compiler, test and NM processes
exited0 and were reaped. Receipt `5e313705` also confirms all 33 dynamic
Rust exports and 20 C aliases in the host and module entry
`mod_msconnector_plugin_init`. The real Rust module contains no bundled host;
an independent copy (`619c4a1d`) is retained. Independent host/DSO artifact review
`81a8dcff` confirms original inputs, order, flags, ELF and symbol bindings.
Standalone harness and symbol checks are not host execution or full native
MSRV/profile acceptance.

### Workspace format correction after CI (2027-01-01)

Stable/MSRV CI stopped before compilation and tests on import ordering in the
new harness. The earlier local format check selected edition2024, while the
workspace uses edition2021. Only the order of two imported names was corrected;
all eleven method bodies and assertions remain byte-identical. The actual
workspace command `cargo fmt --all -- --check` passes with physical
Cargo/rustfmt1.90. Earlier native receipts retain their original source identity;
this does not claim another native execution.

### Rust-host review consumer and import adapter, 2027-01-01

The public Framework now has a separate build-only Rust ABI-2 reader, its
SHA-pinned JSON contract and a focused dispatcher in the existing patched lane.
All 47 original reader methods and 11 existing lane methods are preserved.
The complete 69-method run passes without failures or skips. Eight new reader
methods cover ordinary-archive retention, exact 33 undefined export roots,
unique actual text-symbol evidence and relative object argument ordering; three
new lane methods exercise explicit dispatch. The legacy branch and shared
compiler/SDK/preflight/configuration gates remain unchanged. Scoped original-
source line coverage is 724/726 (99.72%) across the two new modules, not branch
or native coverage. Ruff and format checks pass.

Parent tools/build-rust-host-abi2.py imports only an explicitly digest-selected
existing complete review. It uses the actual Framework context/source binding
and complete reader twice, preserves the exact review bytes and historical
producer references, and publishes atomically without overwriting. It never
mints stage receipts, compiles or starts a host. Its 23 synthetic tests pass
after genuine RED; scoped line coverage is 146/147 (99.32%), with Ruff and
format checks passing. This is source/test qualification, not an actual import
of the product evidence graph.

Source membership now explicitly includes the Parent adapter and all three
consumed Framework reader/contract files: 359 Parent + 130 Framework = 489
inputs in every existing Rust core/offline row. The 13 core cases, separate
offline case and default 70-selector/92-case selection remain unchanged.
Official inventory and archive authors refresh the corresponding metadata.
Production gitlink, dependency pins and MRTS are unchanged.

The actual separate host-ABI library passes normal offline Rust1.90.0 runs
33/33 pure and 36/36 native, plus all-target Clippy with -D warnings. Result
4a4591df and independent review9c020be6 bind the tests; Clippy result345440c6,
raw log682c468f and independent review2dcea037 bind the successful follow-up.
Earlier resource failures remain retained. These results do not qualify MSRV
Parent15, an MSRV archive/host or a full profile.

A genuine new host/two-DSO link records actual cwd and controller-call-envelope
wall times: three GNU links and three NM processes exit0 and are reaped.
Resultfb2ebc56 and independent actual review61c7a33c confirm exact56/1/1 object
groups,33Rust exports,20genuine C aliases, originalmain and two DSO loader
entries. Original inputs and prior artifacts remain unchanged. The separate
Rust module was copied byte-identically to the common module directory
(staging118fe57f); no host was executed.

Actual typed evidence import remains open. The old module619c4a1d has the same
105 production Rust/build sources, but the new public integration test changes
the complete current Rust source set. Revieweda75f53 confirms that distinction:
the strict consumer requires a fresh normal --lib producer receipt rather than
restamping the old whole-source identity. A fresh-target forecast already
contains238.93MiB of actual production dependency closure, before compiler
transients. No underfunded build is started and no storage/quality guard is
weakened. Independent live no-CRS provenance and real host/original-case/profile
acceptance remain separate prerequisites. Full acceptance is still0/9.
