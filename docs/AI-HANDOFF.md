# AI handoff

**Language:** English | [Deutsch](AI-HANDOFF.de.md)


## Lighttpd Rust build-review source checkpoint, 2027-01-01

The current work adds the public Rust-host review reader/contract/dispatcher
and explicit byte-preserving import adapter.69 reader/lane and23 import tests
pass, scoped line coverage99.72%/99.32%; original47+11methods and legacy/shared
gates are preserved. Source closure359Parent+130Framework=489, core13+1offline
and default70/92; production gitlink/pins/MRTS unchanged. The separate native
Rust1.90 package tests33/36 and all-target Clippy-Dwarnings pass. Fresh measured
linkfb2ebc56/independent61c7a33c proves host+twoDSOs, not host execution.

Actual typed product import is still open: keep the strict whole-Rust-source
contract. Old module619c4a1d has equal105production sources but excludes the new
public integration test from its historical full source identity (eda75f53).
A fresh normal Parent --lib module build needs a financed target; actual
production closure alone is238.93MiB before compiler transients. Do not start
it under the earlier176MiB target/208MiB phase forecast. No new cache deletion
is authorized by the consumed39-file consent. Runtime no-CRS provenance and
original host/profile acceptance remain open. Full acceptance0/9, Traefik full-
function API hold and private-local C findings preserved. Published historical
CI results below do not qualify a later source head.


## NGINX qualification in progress, 2026-12-31

NGINX buffering is integrated in ten Rust files. The Framework original P2/P3/P4
adapter and complete preceding-phase event sequences are integrated. The private
27-test and physical1.90 formatting checkpoints retain their original scope.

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

## Latest verified checkpoint, 2026-12-30

Five unchanged Apache Framework originals now pass through three normal CLI lanes on Parent `9ef44f6b` / Framework `7b048479`, physical Rust `1.100.1`, Apache `2.4.72` Prefork/H1 and SDK `3.0.19`. The first lane covers header403, alternative429 and the26-byte P2-body403 case. Buffered P4 denies the27-byte original200 response before commit and replays the24-byte allow response exactly once.

The actual run takes94.133seconds: five originals plus three readiness transactions,36events,8normalP5 cleanups and8client/access/owner joins. All three lanes use ABI `e66a15ee` and module `c3441547`. Full EOS and all three precommit flags are checked for P4. All host groups/backends/projections are stopped;23 independently archived executable/project products retain their hashes/modes. Result `c2a3fb91` and independent stored-data review `0bb1b25c` pass. The original startup FAIL/STOP remains historical; it is not relabelled.

The Framework startup helper preserves the existing8s deadline, one successful readiness HTTP transaction and unchanged strict worker/reload checks. Fourteen identical regression tests produce genuine RED then73-test GREEN; Ruff passes. The reviewed source contract has316Parent+126Framework inputs in14complete unions; source admission `5429a1f6` passes on the published9ef/7b development pair. The recorded production gitlink remains unchanged. Framework7b passes five ordinary CI workflows; its Sonar gate still fails. Parent9ef CI has569Core tests passing on actual1.90.0 and1.101.0; the original event/JSON C fixture was retired separately in Framework5de8b419 after qualification.

Full profile acceptance remains0/9. These five Prefork/H1 originals do not close remaining MPM/MSRV/protocol/load requirements. The next NGINX private source revision addresses two observed functional draft blockers: valid close-status propagation and pending generated-deny output. Full package/FFI and NGINX host qualification remain open. The user-selected full Traefik native-UDS capability/API hold and private-local C-findings rule remain unchanged. Preserve all prior raw/source/product evidence and never reuse the four partially released targets.

## Current Rust migration checkpoint, 2026-12-30

The continuing goal replaces all project-owned C/C++/Go implementations with
equivalent Rust and completes the nine retained profiles. Full acceptance is
still `0/9`; HAProxy SPOP/SPOA is retired and HTX remains. Normal checkpoint
commits/pushes, Draft PRs and ordinary merges to `rust` in Parent/Framework are
authorized. No master/force/history rewrite or MRTS write is authorized.
Keep C findings private and local; do not start deeper security work.

Apache's bounded Stable/Prefork/H1 result belongs to Parent `ab813205` and
Framework `df38935a`: native48/45TX/209events/45normalP5, original P3 plus
readiness2TX/10events/2normalP5, Rust10 and Clippy PASS. Other MPM/compiler and
original full-body P4 requirements remain open.

Rust MTP1 peer validation belongs to Parent `02034754` / Framework `09af377d`,
SDK `3.0.19`, actual Stable `1.100.1` and Rust `1.90.0`. Each compiler passes
component and product-service lanes, four Rust unit tests and fixture all-target
Clippy with `-D warnings`. Each lane has4TX/16events/4normalP5; service retains
13frames/2expectedEOF errors and independent admission/signal controls. Both
stored-data reviews pass. The original Go fixture is retired in the separate
Framework development checkpoint `fbe3aa8f`;
its exact reference remains at Framework `09af377d`. Source retirement and
documentation commits are separate from that runtime pair. Productive Go
middleware and actual Traefik host acceptance remain open.

The user selected full Traefik native-UDS functionality. The private external
host-API proposal is prepared, with35 unexecuted regression vectors; acceptance
stays open until the required API and full implementation are available.
Never downgrade it to buffered-only behavior. Private NGINX buffering and
lighttpd Rust-host-ABI work are not compiled or host-qualified yet.

Apache buffered output is now integrated in this migration worktree. The exact
v4 Rust files pass an actual full package build,30 lib tests (including the four
transport-status regressions) and all-target Clippy with -D warnings on physical
Rust1.100.1, Apache2.4.72 and external SDK3.0.19. The private source qualification
is Parent473098e2/Framework2a906c39 plus patch6c498b96, result0eea5b21; module
334bb974 and testELF8e8480a2. The preceding v3 build/tests passed but Clippy failed
on two APR-list while conditions; v4 expresses fresh head reads explicitly and
keeps every test and warning policy. No actual buffered Original-P4/MPM/MSRV or
load/host acceptance follows from this type/link/unit check. All owned processes
exited. The two Apache READMEs describe the opt-in directives and boundaries.

Parent Draft PR635 targets `rust`. Framework PR345 has passing ordinary checks
but a failed Sonar gate and remains open; the additional Apache/MTP1 source
retirement/archive/author checkpoint `2a906c39` is pushed on its separate
development branch. Its native peer proof retains the earlier `09af377d` source
identity. Parent473098e2 Sonar and Rust CI passed; three other dependency/workflow
gates remain open. Keep the recorded
Framework gitlink/pins unchanged in the dependent Parent PR; use the official
Update submodules workflow after the separate Framework dependency is merged.
The original checkout's unrelated policy conflict remains preserved. The local
German decision overview and Traefik API draft are in that checkout's main
folder and are maintained separately from public records.

The unused Parent `tests/cargo-test.rs` driver containing a C mock is retired
at7c0970a1. The active Rust mock/caller retain their original Stable/MSRV ten-test
proof. Framework's explicit --refresh-rust-membership author passed22 real
RED/GREEN tests,93.617% measured line coverage and functional review. The previous
311Parent+124Framework closure passed source admission on473098e2/2a906c39,
with47focused tests and canonical authors. Retiring the empty Root tests/ scope
kept every extra-source/directory guard. Apache now adds exactly three Rust
paths:314Parent+124Framework,14x438. The official author was applied; the new
committed source pair and its CI still need their own final checks. Default
70selectors/92cases and13Core+1Offline definition stay unchanged.

The Rust `phase_release` gate is integrated; the matching C reference header
and test are retired after the actual full Core check. Physical Rust `1.100.1`
passes all-target build,561unfiltered library tests (14new gate tests), and
all-target Clippy with `-D warnings`, with0failed/ignored/filtered tests. Result
e0016876 and independent data review752ecfa8 retain that scope. Earlier standalone
16tests on `1.100.1`/`1.90.0` remain separate; full Core MSRV and host acceptance
on the new source are `NOT_RUN`. No complete connector/profile is accepted.

Official Default/Rust/archive checks pass for316Parent+124Framework bindings,
14x440; availability is9886definitions/744sources,87native sources. These are
source/catalogue checks; the new committed pair and CI need their own admission.
The separately integrated three-file Framework original-P2/P4 caller passes36
units and Ruff; the actual Apache original-P4 host run remains `NOT_RUN`.

Original intervention-vector coverage now adds four test-only methods/41 old
Framework vectors with unchanged production and old ten tests. Actual Stable
all-target build,565full Core tests and Clippy pass. Overall supervisor STOP
remains on a byte-identical Cargo dep-info timestamp check; independent stored
data review b56bc70c confirms code qualification. Parent CI52811779793 now
passes both compilers; the actual1.90.0 job passes565 tests and all four new
methods on mergecc421f38, with byte-identical intervention source. Framework
9cdc6549 retires the single C fixture and its recipe, replaces the single old
compile/run block with strict four-name Rust dispatch, and retains both general
Make callers. Nine real Shell-block stub tests pass after behavioral RED;
actual staged Git-index/native catalogue equality passes at82. Canonical authors,
archive9895/744/86native and all five docs checks pass. The full legacy Common
lane and new real dispatch/host runs remain NOT_RUN. Further Framework PR
consolidation and exact published-pair admission are pending; gitlink42 is unchanged.

The next event/JSON source increment preserves36 original C assertions in four
frozen Rust methods. Requested protocol is now borrowed raw bytes; validation,
NUL/escape bounds and hash position remain. Source d0325eaa and1.90 formatting
checks pass; actual compilation/tests remain NOT_RUN at this checkpoint. The
C fixture/callers remain. Do not equate this preparation with its qualification.

## Historical SPOP retirement scope, 2026-12-29

The user explicitly removed HAProxy SPOP/SPOA. The current migration covers nine
profiles with HAProxy HTX retained; full-profile acceptance remains 0/9. Remove
active SPOP code, tools, selectors and instructions in Parent and Framework.
Preserve shared HTX/Core/MRC1 behavior and all other profile requirements.
The following dated integration checkpoints describe earlier source versions;
their SPOP commands and ten-profile scope are historical and must not be used as
current entry points or as HTX evidence. Current removal validation is recorded
in the existing Rust migration Change Record.

## Historical authority snapshot, 2026-12-27

Integration snapshot 2026-12-27 UTC. Complete the user's full project-owned C/C++/Go to Rust
migration across all ten profiles and Framework. **Overall work is unfinished.**
External libModSecurity stays unchanged and is accessed only through modsecurity-rs.
Preserve references until full matching acceptance. User authorizes normal
interim commits/pushes and Draft PRs targeting rust, including integration of
the latest `rust` base into the existing PR branches. No PR merge into master,
force-push, or master integration is authorized. C findings belong only in the ignored 0600 local file;
local Sonar is waived, independent CI remains active. The incoming `rust` base
selects Go 1.27.5 and a HAProxy 3.2.28 legacy overlay and adds request hold,
phase release, and NGINX upstream changes. Port or verify each applicable
behavior on the Rust routes before claiming parity. Full-profile acceptance is
still 0/10. The dated checkpoints below belong to their recorded source pairs;
none qualifies the in-progress merged head by itself.

## Parallel worker-fixture identity, 2026-12-24

Parent864afcb6 Stable CI51537650413/job159278686466 failed at exclusive fixture
directory creation (`AlreadyExists`) before native worker launch. Rust1.90 and
both Framework043b67fe CI jobs passed. The original CI log remains retained.
The PID plus wall-clock nanosecond name did not guarantee uniqueness across
parallel tests. Controlled pre-fix1566 creates eight fixtures at the same clock
tick and reproduces seven exclusive-create collisions; all threads are joined,
and the original source, ELF and failure log remain available.

The test helper now includes a checked process-local atomic sequence in the
private directory name. A compare-exchange loop supports both compilers without
allowing counter wrap. Exclusive creation and0700 stay strict; there is no retry,
reuse or removal of a pre-existing path. The eight-thread same-tick regression
checks eight distinct private directories and removes only its owned fixtures.
All seven existing native worker assertions/deadlines remain unchanged.

Corrected1568 passes all eight worker tests on actual Stable1.100.1. Complete
Root1571/1573 runs on actual Stable1.100.1/Rust1.90.0 each pass806 tests with
zero ignored, all-target builds, seven actual SDK/ELF loaders, strict formatting,
rustdoc/Clippy and expected backend-selection refusals. SDK3.0.19 and all160
selected package identities remain unchanged. Existing installed formatters/
compilers are used; no toolchain or package is installed for this repair.

The first full local1569 run retains FAIL:545/547 Core tests passed, while two
unchanged foreign-owner controls could not chown to an unmapped UID in the
restricted execution context (`EINVAL`). Fresh actual-root/chown preflights
1570/1572 pass before the identical full runs; no owner assertion is skipped or
relaxed. The old failure remains distinct from those context-correct results.

Only the existing worker_pool.rs fixture differs in the209-file Rust/Cargo snapshot; all208
other files and product/dependency inputs match the precedingbc36454f snapshot.
The complete Rust source digest consequently changes for the test file. Earlier
NGINX H1/H2, Envoy and SDK artifacts/receipts keep their original source identity;
they are neither overwritten nor relabelled as a new exact-head runtime pair.
Framework043b67fe/runtimeef51d8a8, gitlink/MRTS pins and local C findings stay
unchanged. New-head CI and both maintained PR readbacks are recorded separately.
The original full migration, clean Rust combination contract and profile
acceptance remain unfinished; full acceptance0/10.

## NGINX compatibility checkpoint, 2026-12-24 (historical source pair)

The exact published Parent6272f71b/Framework81c5dce5 pair now passes current
official stock NGINX1.31.11 Mainline and1.30.9 Stable on both actual compilers.
Stock builds1515/1516 preserve519/504 original source files and exact official
asset digests. Four strict Clippy and four existing three-test module checks
pass; actual compiler records/ELF producers confirm Rust1.90.0/Stable1.100.1.
Actual native1527–1530 and independent1531 PASS108 HTTP/104 nativeTX/492 original
events. All16 initial/reload workers have kernel UID/GID65534 and original
native transaction IDs; actual SDK3.0.19/module mappings, fresh same-launcher
root-master/path preflight, P1–P4/default/Off/Safe/Strict, keepalive, async file
body, internal redirect,12 parallel requests, reload and normal cleanup pass.

The runner checks client bytes live, but receipts keep length/status/truncation
rather than raw bodies or body hashes. Independent review rechecks the stored
observations; it cannot re-read raw bytes. Strict client truncation is observed,
its separate transport-abort event is not. H2/H3, full C parity, old product-case
coverage, configuration/fault/fuzz/mutation/load/resource/profile acceptance
remain open. The new runs reuse the existing NGINX fixture, not the entire
archived YAML corpus.

Current documentation-only follow-up owns eight existing Parent and four
Framework EN/DE files. Rust/Cargo209 files/sourcebc36454f/160 selected packages
and Framework runtimeb9e1cd70 stay unchanged; the canonical version tuple and
protected gitlink/MRTS pins stay unchanged. Preserve both stock host/source/build
trees and all four qualified nginx-current ABI targets; never recompile them.
Later documentation heads and their CI stay separate from the exact6272/81
runtime pair. Both DraftPR580/307 keep per-profile checklists; full acceptance0/10.
The earlier SDK/worker checkpoint below retains its own source/artifact history.

## Native NGINX TLS HTTP/2 checkpoint, 2026-12-24

The new explicit Framework `nginx-rust-native-h2` lane reuses the four protected
stock Mainline1.31.11/Stable1.30.9 modules read-only, with their actual ELF
producers Rust1.90.0/Stable1.100.1 and native SDK3.0.19. Actual1548–1551 and
independent1552 PASS72 HTTP/68 native transactions/324 original events. Each
run has18/17/81, two initial and two replacement UID/GID65534 workers; eight of
the16 observed workers execute the native transactions. Eight verified TLS1.3/
ALPNh2 connections produce eight actual Strict/default-Off RST_STREAM code2
frames. Unaffected concurrent traffic, same-connection follow-up after the
Strict reset, Safe full-body continuation, P1/P2/P3 deny, HEAD, disabled bypass,
four outstanding streams, reload and unforced exit/resource/key cleanup pass.

Original wire receipts retain response SHA256/length/status and original stream
terminals. Trusted host URI/connection/worker records associate these with
unmodified Native IDs, Common hashes/sequences/phases and single normal cleanup.
Fresh same-launcher root-master/worker/path preflight, actual DSO/SDK maps,
host/compiler/artifact/input hashes and before/after source bindings pass.
The first Native1546 physically exercised18 requests but its final query-based
join failed because Native correctly redacts query strings. The failed receipt
and candidate sources remain retained. Unique synthetic path components fix
the fixture association; Native redaction and validators stay strict. No native
transport-abort event is inferred from the physical client reset.

Parent Rust remainsbc36454f with209 frozen source/lock files and160 selected
packages; Framework candidate runtime isef51d8a8, plus the explicitly hashed
shared WireClient. The helper adds only HEAD and explicit request Content-Type,
preserving default encoded requests. Final1553 PASS150 guards across nine CI
modules, including20 new H2 and25 prior SDK controls; legacy H2 helper1545
PASS27. The named CI guard step now explicitly sets ON_DEMAND_TESTS=1 so its
SDK loader runs. An initial combined legacy-guard import without Parent context
failed1543 and remains retained; the separate context-correct runs pass.
Generator1554 records9444 available definitions/741 sources, not9444 executed
WAF cases. Default80 selectors/100 cases, old YAML/rules/expectations, release
tuple, fallback host, Parent Framework gitlink and MRTS pin remain unchanged.

This bounded synthetic H2 fixture adds no H3/QUIC, client-abort/upstream-reset,
large/slow-body, general streaming/load/memory, complete legacy/C-differential/
configuration/fault/fuzz/mutation/version or full-profile acceptance. The source-
qualified6d570be1/b61835bc candidate remains distinct from later publication
heads and exact-head CI. Normal separate Framework/Parent publication, current
CI and both maintained PR readbacks are recorded separately. Full acceptance0/10.

## Published checkpoint and qualified sources, 2026-12-24 (historical source pair)

Published worker baseline Parenta7bef1f6/Framework61c86424 has successful exact-
head ParentCI51498605445 (Stable/MSRV) and Frameworktest-common51499949956/
lint51499950021. Actual published-pair1432–1436 independently passes50 HTTP/
50 nativeTX/192 original events,60 configured children/38 executing native
transactions and20 executions of ten unchanged original YAML definitions.
Parent Rustbc36454f remains the805-test source (1404/1409); all160 selected
package identities and209 Rust/Cargo files remain unchanged by this docs increment.

Framework81c5dce5 is separately committed/pushed in existing DraftPR307, base rust.
Its new explicit Rust/Wasm SDK test fixture/runner is source-qualified against
frozen Frameworkb9e1cd70,82-file snapshotf156aff8. Both compilers pass strict
fixture Clippy,25 new guards and the130-guard standalone CI selection. Actual
Traefik3.8.3/SDK1.2.0 plus independent1491/1492 checks pass40 HTTP/64 outbound
callbacks/16 expected peer-error controls, zero native transactions/events.
Private original1474–1476 remains separate. Unix/TCP kernel/FD identity, exact
binary/framing/first-prefix behavior,500ms absolute deadline and bounded
request-thread/normal host cleanup are checked. The selected host buffers the
whole response before its body-reading callback; unbuffered mode deliberately
reads no response body. Rust native/MSE1 middleware and response observer,
Go replacement, streamed P3/P4/late actions and physical native completion remain open.

New-Framework-source Envoy regression1490/1494/1497/1498 plus independent1499
passes50/50/192 and the same original ten definitions on both compilers.
MSRV1493 retains actual host per-message timeout504 instead of expected403;
the complete unchanged serial1497 passes with no proved root cause or relaxed
deadline/assertion. Existing1399,51498307101/1424 and other failures remain
retained. The new receipts bind their frozen pre-publication source; matching
published byte content does not turn them into a new exact-head runtime pair.
Framework81 new-head test-common51521434516/lint51521434403 are checked separately.

Native measurement1444–1455 independently qualifies4200 successful HTTP/nativeTX/
21000 original events across seven passing rows. Stable1/2/4/8 andMSRV2/4/8
each run3x200 requests; MSRV1 fails191 HTTP200/seven504/two500 and omits the
remaining400. No valid MSRV1 baseline, general CPU speedup or native memory
ceiling follows. The existing Change Record gives p50/p95/p99/CPU/RSS/PSS and limits.
Current total available Framework definitions9424/740 sources is not executed
WAF coverage;80 default selectors/100 cases remain unchanged.

Both maintained DraftPR580/307 keep ten explicit per-profile checklists, tested
partial milestones, CI links, retained failures and remaining work; full acceptance0/10.
The earlier qualified five-variant HTTP pair below remains separate. The old
recorded-pin integration still expects a removed Parent workflow; canonical
source-output local aggregate lint remains blocked by automatic approval review
and is not retried/bypassed. Remaining original host/protocol/config/version/
fault/fuzz/mutation/load/worker/native memory/reload/hard-hang/reference retirement
criteria stay required. Protected gitlink/pins/MRTS and local C findings stay unchanged.

## Last fully qualified five-variant HTTP checkpoint, 2026-12-23

Parent 2d4489f585c7bb8f515b62eacb10cba8aa3dd58b and Framework
f4faafaecd294fdf37e20f1904a06ce740d705ac are published in Draft PR #580/#307, target
rust, unmerged. Exact-head Parent test-rust 51454976493 (Stable/MSRV) and Framework
lint 51454898883/test-common 51454898951 all passed. Read live heads before using
this checkpoint: a later documentation-only commit does not change this frozen
runtime proof or imply a fresh product-code run.

All 20 fresh published-pair actual Envoy 1.40.2/libModSecurity 3.0.19 lanes1293–1312
and independent 1313 PASS:294 HTTP/286 native TX/1060 original events. Five
entry/transport variants each run on Stable 1.100.1 and actual Rust 1.90; the same
ten unchanged original YAML definitions run 100 times, not 100 unique definitions.
Actual artifacts/SDK/live mappings, source/input/expectation identities, original
events/audits, client bodies, host/origin closure and complete unforced cleanup
are verified. Published Rust 68b99fd520707530089b6017a5e09a73b5ec5790507c677cda81a0f04d824286
and Framework c8907df934ff44ff5627547c334ea309412cad9a765326179448ada99387f1b5
bind the proof. The auxiliary Rust 280517549d347062094456b1691f2e28909cac27321b1a19ac01a399ba72f6a0
hash differs only because its older Git base still lists the removed engine.rs;
1290 verifies byte-identical actual Rust source/manifests/lock. Its272-file
snapshot, three earlier host generations and all non-passes remain retained.
Final full-workspace1257/1258 each PASS787 (769 workspace/docs+18 mocks), zero
ignored, all targets, seven final SDK loaders, strict docs/Clippy/fmt/guards.

Explicit private HTTP uses the original native owner and mandatory gRPC response
observer, fixed reserved host context, Linux UID/GID checks, owned 0700/0600 UDS
lifecycle and guarded lease write. Native 500–504 use a denied 403 envelope with
validated observer restoration; pre-admission protocol failures remain operational
503. gRPC retains its own metadata representation. No native handle crosses threads.

Canonical local Framework lint remains automatic-approval BLOCKED because its
unchanged report reader requires source-owner OUTPUT_ROOT. Do not retry this
configuration without explicit approval or bypass it indirectly. Safe external
aggregate1283 passes 771 tests / 19 groups, then exits 2 at that existing report-owner
contract; it is not an aggregate PASS. Same published Framework's unmodified
GitHub lint/test-common CI is separately SUCCESS. Earlier1250 catalogue503,
1246/1247 aborted shared-output143 and other non-passes remain in the Change
Record; unchanged final isolated and published catalogue runs pass. No timeout,
assertion, workflow or path-ownership contract was weakened.

## Envoy library/official SDK assessment and next work

[ADR-006](decisions/ADR-006-rust-library-selection.md) records all 14 exact requested
candidates, current registry/archive/API/license/MSRV/dependency/maintenance
evidence and current-call-site decisions. Missing/unavailable license text,
unbuilt candidates and an empty exact-version OSV query remain limited evidence.
Keep selected envoy-types 0.8.0; the historical archived SDK differs from official
envoy-proxy-dynamic-modules-rust-sdk 0.1.0. MSRV 1.93/1.94 candidates do not fit1.90.

Official SDK tag v1.40.2 resolves to the actual Envoy binary's source commit
b2d89e0ae53916f28770771fbdd49c5c99c5c5a2. All 37 source/license/symlink entries are
Git-blob verified. Unchanged default-feature library checks 1318/1319 pass on actual
Stable 1.100.1 and Rust 1.90 with identical private 37-package lock, warnings denied
and separate targets. Fresh RustSec 1320 denies warnings/no ignores and passes;
graph/source/lock review 1321 passes. Product Cargo.lock/all 159 package identities
remain unchanged. These checks prove SDK compilation; the additional example's ABI/load evidence follows below.

The additional native SDK investigation is now independently verified: unchanged official response_mutation Rust builds/exports pass 1330/1331, current no-ignore/warnings-denied 33-package audit 1332 passes, actual Envoy1333/1334 each passes 8 HTTP / 3startuprefusals and independent 1335 confirms 16 HTTP / 6refusals with exact source/SDK/compiler/artifact/live mappings, original client/origin/access bytes and full unforced cleanup. Original Rust SHA 001d0645be8f0099af5ec2cf10777238fc3bc267f7900bf64c4c5a0a1f3d82f4 stays unchanged. Its downloaded manifest's726d7acb73934085cbbccc83ea47fdd78b583d7e SDK is explicitly replaced only in a separate task build adapter with selected b2d89e0ae53916f28770771fbdd49c5c99c5c5a2. Adapter lock 59a4e07aad3aff0365f7dbe86d919f60ced0602cb55a241de523bdbb56b6d52a is separate from the SDK's 37-package and product 159-package locks.

This is a trusted controlled loopback HTTP/1 SDK example, zero native WAF transactions and no libModSecurity mapping. Only actual response-header/body callbacks are observed; no original Core P1-P5, native WAF, hard-hang, multicore, TLS/H2/H3 or production claim. Original user wording requires an additional native-module investigation; do not silently make a complete native WAF implementation a new mandatory blocker. That would be optional further work under its own contract. Keep external gRPC production targets. The required next product work is shared native workers/broker/multicore/hard-hang and remaining existing-profile acceptance, full applicable legacy catalogue/C-differential/configuration/protocol/version/fault/fuzz/mutation/load/retirement. Full acceptance remains 0/10.

The user requires maintained per-connector GitHub checklists in both Draft PRs.
Update the private run's migration-progress.json and renderer after milestones,
then update and read back both bodies. Keep current delivery heads/CI separate
from the exact runtime-qualified product pair and source evidence. Preserve
all reference-retirement conditions; do not treat this documentation checkpoint
as completion of the full migration.

## Direct Envoy native process-worker checkpoint, 2026-12-24

[ADR-007](decisions/ADR-007-parallel-processing.md) documents the explicit direct
ext_proc process pilot: ENGINE_WORKERS=auto|N, unused private socket directory,
exact kernel PID/UID/GID, sticky complete streams, conservative admission and
eight-maximum-message relay reservations. The frontend creates no native
Runtime; each same-binary child uses its original modsecurity-rs owner.
Native handles/RwLock/process reservation remain unchanged. Core event paths
are partitioned as <event_path>.worker-<slot>-<pid>, with independent integrity
chains and no rewrite of the operator configuration/base file.

Seven real SDK3.0.19 service/process tests pass on both actual compilers,
including two native PIDs through one frontend HTTP/2 connection, P1/P2 denials,
P1-P4/cleanup, budget/foreign-peer/health-spoof refusals, normal drain, failed or
suspended child and invalid startup. Live-grace regression1372 first proved a
Rust shutdown gap; tracked relay cancellation/wait now lets healthy children
emit actual cleanup before exit. Missing explicit relay terminal acknowledgement
is a gRPC error; its queue keeps the byte reservation until release. Task
admission/close share a short gate with no await/native callback/payload decode.
Cancellation does not interrupt native FFI; owner/parent watchdogs and bounded
abnormal kill/reap remain distinct from normal P5.

[ADR-006](decisions/ADR-006-rust-library-selection.md) records all nine concurrency
candidates, exact source/archive/API/license/MSRV/maintenance/OSV scope.
Selected tokio-util0.7.20/rt supplies actual TaskTracker/CancellationToken call
sites. It adds one build-time futures-macro0.3.34 (MSRV1.71, MIT OR Apache-2.0);
the original159 identities remain selected, total160. Fresh complete lock
audit1377 passes with warnings denied/no ignores. No third-party unsafe-code
certification or CPU speed result is inferred.

Full current-source workspace validation is recorded in the existing Change
Record. Earlier1369/1370 each passed784 native/doctests but remained aggregate
FAIL at new module-comment formatting before mock tests; no check was relaxed.
Keep those nonpasses and the now-fixed1372 regression. Current frozen Rust/Cargo
snapshot has209 files, digest
c1553cefe2b2764caa0d4dde1ac793638f18ecc02a0c06453c41ac0abf94f4c3.
The older qualified HTTP pair2d4489f5/f4faafae and its artifacts stay separate.

This proves bounded native service/process behavior, not an actual Envoy host
worker benchmark, simultaneous native CPU scaling, complete memory accounting or
production approval. Composite/ext_authz pool mode refuses startup pending
companion/token affinity. Required next work: Framework worker/host provenance
and unchanged legacy cases, 1/2/4/CPU-count performance and p50/p95/p99/RSS,
native heap/audit/collections, reload/model/fault coverage, other external
profiles and every original acceptance/retirement criterion. Full acceptance
remains0/10. Keep both Rust-target Draft PR checklists current and read them back.

Final current-source validation:1381 Stable and1384 actual Rust1.90 each PASS804
tests (786 native/doctests,18 mock), all-target build/seven selected SDK loaders,
warning-denied rustdoc/Clippy/fmt and both invalid-backend reasons. MSRV1382
retains its unchanged lighttpd five-second shutdown failure; exact case1383 and
the complete unchanged1384 rerun pass after the Stable build ended. This does
not establish a root cause or erase the nonpass. No timeout/assertion is relaxed.

## Checkouts and delivery boundaries

Original checkout remains on rust with user changes preserved. Work is isolated
at `/var/tmp/codex/ModSecurity-conector/worktrees/rust-migration-20261222`, branch
`codex/rust-migration-20261222`, selected rewrite base
`27fc0e59ffa14042a0fc8eac0930459797af3252`. Parent delivery is
[Draft PR #580](https://github.com/Easton97-Jens/ModSecurity-conector/pull/580).
Earlier Parentfd6f17ed (native Rust HAProxy response observer) has successful
exact-head Stable/MSRV test-rust51293198179. Frameworkb07ae5d1 has successful
test-common51297400141/lint51297400239. Fresh actual-host Stable797/MSRV798
qualify that published response pair; the direct HTX checkpoint is detailed below.
Inspect actual Git/PR heads and the private delivery ledger before resuming.

Framework at modules/ModSecurity-test-Framework is a separate repository,
branch codex/rust-workspace-support-20261222, base
`1fdfcf412bb6bbedf88e423876d75ff4a1e1e5a3`,
[Draft PR #307](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/307),
published checkpoint5f9bc337; test-common51252105248 and full lint51252105256
both passed. Published Parenta78/FW5f9 actual stock-lighttpd1.4.85 Stable667 and
Rust1.90 MSRV668 each pass22 HTTP/22 transactions/112 original events, with
independent Common integrity and complete process cleanup. This is ordinary
loopback host interoperability, not the protected stock attestation profile.
Historical published Parent0e/FW8eb actual Stable574 and Rust1.90 MSRV575
Envoy1.40.2 TLS/H1 runs each pass15 HTTP cases/15 transactions/64 original
events with independent event integrity and complete owned-process/key cleanup.
Strict/native-Reject cases prove incomplete HTTP framing after client first
bytes; all fixture payload may already have arrived. They do not prove payload
withholding or a physical TCP reset. Full protocol/C-differential/load parity
remains required. Framework source ddb6e507, Root Rust source90ff51eb identify
that historical Envoy pair. Current stock Rust source24ad8222/Framework34820453
identify the separately qualified lighttpd pair. Parent gitlink/index and revision pins stay at the
original selected pin; do not stage the dirty submodule or update pins here.
Use the dedicated Update-submodules workflow after separate Framework promotion.
MRTS remains uninitialized/read-only. Both branches need target reconciliation
before integration; a public checkpoint does not grant merge authority.

## HAProxy shared Runtime SPOP/MRC1 checkpoint

The actual `haproxy_modsecurity_spoa` entry uses canonical haproxy-spoe-spop,
shared Runtime/NativeOps P1/P2 and private MRC1-v3 P3/P4 on the original native
context. See the [HAProxy guide](../modsecurity-connectors/haproxy/README.md).
Complete-sample admission, actual endpoints, original HTTP headers and HAProxy
transaction/event ID are preserved. Core's separately generated canonical
context ID and opaque handle remain unchanged. Static ID overrides fail.
Operator run identity is separate and cannot be selected by request input.

One native owner runs bounded local socket futures. Actual kernel peer UID/GID,
private 0700 parent/0600 socket, quotas/TTL and complete-frame deadlines apply.
Unclaimed contexts stay guarded through complete ACK writes. Typed rollback,
pending shutdown and consumed-handoff refusal retain cause outside registry
locks with one P5/free; an active claim retains ownership. Old timeout
revocation/shutdown APIs remain unchanged. An ACK proves no physical HTTP action.

Nine executable/libModSecurity3.0.19 TCP/UDS tests pass, including native P1
variables surviving into P3/P4, limits, original headers/IDs, quotas/recovery,
partial input, typed cancel and signal cleanup. Component checks cover actual
kernel credentials and four deterministic partial-ACK/error/deadline/cancel
paths on the production delivery future with the actual SDK. Off/Safe preserve
native Deny RESULT and accept a separate LogOnly OUTCOME. Native Reject has the
successful EOS/body-limit flag and forbids LogOnly. The unchanged profile's
Strict postcommit capability is zero: startup refuses Strict before readiness.
Protocol-fixture OUTCOMEs do not certify physical HAProxy output.

Only four already-selected direct dependency edges are added; no package pin,
source or checksum changes. Strict changed-package Stable Clippy passes.
Full Stable make test-rust692 passes726 engine tests, two compile-fail
doctests,18 mocks, seven final-service ELF/loader checks, all-target build,
formatting and warning-denied docs/Clippy plus both invalid-backend controls.
Actual Rust1.90 Framework make rust-test693 passes726 unique tests plus two
doctests without ignored/filtered cases; receipt rust-test-dl2y91jw, Rust source
59af69ac3bcff05b293daaff811d71a2603bfef472dbeb32ec0ea004b8c48df3,
lock9cd23e2a98a8a583aaef2226ca997b7ddb0e254160df8c451d7ca024a064774f.
Strict actual-MSRV Clippy695 and actual-MSRV all-target build697 pass.
Nextest had not produced every normal service executable: initial extra loader
check696 stopped on a missing artifact; after697, all seven final actual-MSRV
ELFs/loaders pass699. No validation control was weakened. Lock review690
confirms159 unchanged packages/pins/sources/checksums and only the four direct
edges. Paired documentation/links694 passes; final documentation, staging,
normal delivery and current-head CI are tracked separately.

Legacy request-only diagnostics stay separate. Pure direct-engine native
HTX, complete actual-host/C-peer qualification, full operational CLI/default/worker
compatibility, multicore/hard-hang isolation and full protocol/configuration/
differential/fault/fuzz/mutation/load/reload acceptance remain required.
No C/Go reference, Framework source/gitlink/pin or MRTS changes in this increment.

## Stock-lighttpd streamed transport checkpoint

The actual Rust entry now composes the existing shared Runtime with canonical
CLI settings, private spool/replay, bounded raw HTTP/1.1 I/O, observed response
writes and final live-snapshot receipts. See the [crate guide](../modsecurity-connectors/lighttpd/README.md)
for exact options, defaults and remaining constraints. Canonical CLI requires
distinct literal `127.0.0.1` endpoints; retained no-argument environment selection
remains supported. Both native body modes must be streaming.

A pinned private 0700 directory, exclusive lifetime lock, unlinked 0600 request
files, real preallocation and aggregate/free-space reservations precede native
ingestion. Accepted P2 replays the complete request, including ProcessPartial.
The former 1 MiB transport assembly limit is removed. Responses stream in 2 KiB
blocks; successful partial writes advance commitment. P4 uses actual EOS.
Ordinary late rules continue under Off/Safe; Strict performs an observed owned
shutdown. Native Reject remains terminal even in Safe. Successful final chunk
framing follows accepted P4. Late stop can occur after all fixture payload
bytes arrived; it does not prove withheld payload or TCP RST.

Core owns P1-P5/finalization/one cleanup and preserves timeout, client-cancel,
upstream-disconnect, protocol and native-limit causes. Owned shutdown does not
invent peer disconnects. SIGTERM stops admission/cancels pending exchanges.
Sixteen local futures/backlog 64 stay on one LocalSet/Rc native owner; synchronous
native/file calls are not hard-preemptible and this is not CPU-worker acceptance.
Optional atomic no-replace 0600 receipts use standard SHA-256, omit payloads and
opaque handles, and come only from the finalized live snapshot.

Corrected locked graph check 619 passes 23 component tests; actual executable/SDK check 627
passes 17 tests with libModSecurity 3.0.19, including a real client-first-byte
barrier before origin EOS, Off/Safe/Strict/native Reject, >1 MiB complete replay,
ProcessPartial, concurrent quota/recovery, interims/HEAD/204/304/close/chunked,
canonical CLI/receipts, half-close/reset, deadlines/signals and startup refusal.
Original event identity/global links/one cleanup are checked; independent
Common hash recomputation is not claimed. Physical action lives on the original
event type with nonempty actual_action. New harness expectations were corrected
against existing Runtime event/cleanup names, without weakening product controls.

Only seven reviewed SHA-256 dependency packages are added; all previous package
pins remain exact. Existing http 1.6.0 replaces obsolete Hyper transport edges;
httparse/rustix/serde_json reuse the selected graph. Archive/license/MSRV and
fresh advisory checks passed; strict actual-Rust 1.90 Clippy 629 passes.
Final Stable make test-rust 633 passes 707 engine tests, two compile-fail
doctests, 18 mock tests, six final service ELF/loader checks, all-target build,
formatting and warning-denied docs/Clippy plus both invalid-backend controls.
Actual Rust 1.90 Framework make rust-test 634 passes 707 unique tests plus two
doctests, receipt rust-test-d406wl1s; Rust source
24ad82224983309e5412bd1308a8b37f65c0b256e1e92b75a73606d6358ea32b,
lock eff4071b6847a54f924608b5196d1a0f4d705c74b750c7ccd0d16085c661ff6c.
Strict actual-MSRV Clippy 636 passes; fresh complete Root advisory check 635
reports zero known vulnerabilities/warnings. Stable's new argument-slicing
lint was corrected without a suppression. Spool deadline errors preserve
timeout instead of being recast as resource/connector failures.
This transport is published as Parenta78a66d4 with successful exact-head
test-rust51246282854. Framework5f9bc337 separately qualifies actual stock host
interoperability; its two exact-head workflows pass. Earlier 17a8ea62/
test-rust51230171543 qualify the buffered predecessor only.
Complete lighttpd-host/version/protocol/configuration/C-differential/fault/fuzz/
mutation/load, native plugin, reload and multicore acceptance remain required.
No C/Go reference, Framework source/gitlink/revision pin or MRTS is changed.
Full migration remains unfinished.

## Envoy ext_proc shared Runtime checkpoint

The actual native gRPC owner now uses Core Runtime/RuntimeTransaction instead
of a separate LoadedEngine/low-level transaction lifecycle. Exactly one
nonempty ENGVOYEXT_PROC_RUNTIME_CONFIG or retained ENGVOYEXT_PROC_RULES_FILE
selects startup. The legacy entry preserves streaming bodies, phase4_mode=off
and x-request-id. Configuration selects real Core header/event budgets, body
policy and phase4 mode. Canonical event identity is envoy/ext_proc and profile
envoy-ext-proc; optional operator MSCONNECTOR_ENVOY_NATIVE_RUN_ID enters the
trusted API with the retained 80-byte ASCII alphanumeric/._- boundary. A request
cannot select this run identity. Native handles stay on one owner thread;
bounded channels/local futures provide I/O concurrency, not CPU workers.

Target reconciliation found that the current rust branch already accepts
Buffered or Streaming request bodies, unlike the selected older bridge.
The Rust factory preserves both request modes and requires Streaming response
bodies. An actual SDK buffered P2 case enforces this existing capability.
Native pending append decisions now wait for declared EOS/trailers. Native
response Reject stays terminal even in Safe; completed late rules Continue
under Off/Safe and stop the RPC with ABORTED under Strict. These are RPC
outcomes, not observations of physical downstream HTTP writes/aborts/actions.

Known local read deadlines reach the original native transaction as engine
timeout. Invalid order/EOF records protocol failure; unfinished owner Drop
records connector failure without replacing an already known cause. Core
owns P5/finalization/cleanup. Existing gRPC composite one-use association keeps
the same original transaction; an actual SDK case verifies its identity and
one cleanup. Canonical Core ext_authz registry/lease ownership and the separate
HTTP service remain required work. Copied transaction/run IDs use the already
selected zeroize1.9.2. Classified startup/inbound errors omit raw rule text,
operator paths and peer status messages.

Thirteen actual executable/SDK gRPC tests pass (533, final workspace gates):
retained P1-P4/audit, buffered P2, configured budgets/admission recovery,
operator identity, request Reject at EOS, committed response Reject,
Off/Safe/Strict, observability, idle timeout, composite continuity, startup
refusal and graceful shutdown. JSON assertions verify identity, event links
and cleanup counts. The later published Framework8eb host lane additionally
verifies original event integrity and bounded actual Envoy TLS/H1 behavior.
Full C-event differential and comprehensive host/protocol parity remain required.

Final Stable make test-rust (537) passes 667 engine tests, two compile-fail
doctests,18 mock tests, six final service ELF/loader checks, all-target build,
fmt, warning-denied docs/Clippy and both invalid backend selections.535 first
failed the same two unchanged foreign-owner chown tests under the sandbox UID
map;537 passes those checks in their required host context. Actual Rust1.90
Framework make rust-test (536) passes667 unique tests plus two doctests,
receipt rust-test-kyicodkb, source
90ff51ebef4133b974b7663cded0a62785aa812ffbde72e739f568bc7b37ee98.
Changed-package all-target strict MSRV Clippy (538) passes. Fresh advisory
database cargo-audit --deny warnings (526) reports zero vulnerabilities/warnings.

The actual test JSON reader adds only dev packages serde1.0.230,
serde_json1.0.157 and zmij1.0.23; every existing locked package/version stays
unchanged. Official metadata, archive checksum, actual sources and all five
applicable license texts were reviewed; their declared Rust1.71 minimum fits
MSRV1.90. No system toolchain/package or external SDK is changed.

Published Envoy Parent0e5b33b0 test-rust51211861833 and Framework8eb98e66
test-common51223268189/full lint51223268246 passed. Published-pair actual
Stable/MSRV TLS/H1 evidence is recorded above. Parent/FW Draft PRs remain
580/307, base rust. Parent gitlink/revision pins and MRTS are unchanged.
Full Envoy host/physical action, configuration/protocol/fault/fuzz/mutation/load
parity, multicore/hard native interruption and all remaining profiles remain
required. Overall migration is unfinished.

## MSE1 shared Runtime checkpoint

This increment replaces MSE1's separate low-level transaction lifecycle with
Core Runtime/RuntimeTransaction. It adds the retained configuration/serve CLI,
bounded local session admission, a total connection quota, operator-owned run
identity and actual Runtime scalar receipt. Legacy no-argument environment
startup remains available. Configuration, body policies, native P1-P5,
commit/outcome, event classification and cleanup use the common implementation.
MSE1v1 and same-UID/private-directory/inode controls remain in force.

SIGTERM/SIGINT remains active after the quota closes admission. Dropping an
unfinished owner records connector_error and exactly one transaction_error
cleanup; an already observed EOF/timeout/protocol failure keeps its cause.
It does not invent a frontend/upstream disconnect. Complete/partial wire
payloads and the copied transaction ID are wiped. Cargo.lock adds only the
Traefik direct zeroize edge, with the already selected version1.9.2 and no new
resolved package/version. No C/Go reference implementation or build entrypoint
is removed. Root profile documentation now reflects the already implemented
Apache/NGINX/forwardAuth components and their remaining acceptance boundaries.

Observed validation:502 passes the Traefik package including ten actual binary/
SDK cases and the owner-drop Runtime case.507 complete Stable make test-rust
passes655 engine tests, two compile-fail doctests,18 mock tests, six final ELF/
loader checks, all-target build, fmt, warning-denied docs/Clippy and both invalid
backend selections.506 actual Rust1.90 Framework make rust-test passes655 unique
tests and two doctests (rust-test-_ko695q7), source
244b8e25b7d6d15cd6f0ece4ea12eb595277ede95120306c17ed8a84f249ecc1.
509 changed-package all-target MSRV Clippy passes.505 initially failed two
existing foreign-owner tests because the sandbox UID map rejected chown;
507 runs those unchanged checks successfully in their required host context.
No assertion, permission control or test selection was weakened.

508 runs the unchanged Framework MSE1 protocol script against the final Rust
binary: normal and terminal wire lifecycles, reset,64 nonreading peers released
on the production deadline and replaced-path cleanup refusal all pass.510/511
run final Stable/actualMSRV binaries with the unchanged Go client:18 native
Reject/ProcessPartial cases, seven rule/commit controls and signal-at-quota all
pass. Each toolchain observes26 native transactions/122 original events, actual
executable/SDK mappings and complete process/socket teardown. Source/artifact
bindings are checked unchanged through exit.

512/513 compare the25 common transactions/119 events against the unchanged
f6804b6f C service and SDK3.0.19, after verifying each original event chain.
Wire results, Runtime scalars and all semantic event fields agree; only generated
transaction IDs, timestamps and verified hash-chain values are normalized.
Signal-at-quota is an additional Rust lifecycle check, outside that comparison.
Wire OUTCOME is local coordination, not proof of actual Traefik HTTP writes or
physical late abort. Full host/CLI/configuration/fault/fuzz/mutation/load parity,
true multicore/process workers, hard native interruption, reload and Go middleware
replacement remain required. This is I/O concurrency on one native owner.

The previously published Parent54e6c891 CI51189476836 passed; Framework213fa8bf
test-common51184362789 and full lint51184362764 passed. This MSE1 increment
requires its own pushed-head CI. Parent/FW Draft PRs remain580/307, base rust;
no merge, Framework gitlink/pin update or MRTS change is authorized. Private
plans/evidence remain external or ignored. Full migration remains unfinished.

## Rust implementation snapshot before integration

- Stable 1.100.1 and task-local MSRV 1.90.0; heavy data/cache/toolchains stay
  external. Existing SDK is unmodified official GitHub libModSecurity v3.0.19;
  archive SHA256 4e8f62b55980e8fc922750878105be7720a8f3286faafa57a2bf8c3f5a68dc81.
  Runtime reports 3.0.19, 39 native symbols and final service linkage verified.
  API minimum remains 3.0.18; system3.0.14 stays unchanged/refused.
- Core forbids unsafe code: validated owned configuration, ordered Runtime
  request/response phases, EOS/commit, engine versus observed host actions,
  cancel/fail/timeout, P5/finalization/snapshots and live bounded companions.
  Leases retain reservation through cleanup outside the registry mutex.
- MRC1 private listener/connections and authorization/parser/TCP/loopback APIs
  are implemented components. Traefik MTP1 now supplies a real owner-driven
  private TrustedBinding with128 sessions,1s I/O,5s TTL, peer checks and query-only
  original-handle confirmation. Actual Go peer interoperability passed through
  Framework814fd954 on Stable/actualMSRV. This increment adds the actual bounded
  single-owner async controller/CLI and three-process service/lifecycle receipts.
  Full startup/config/C parity, host adoption, CPU workers and complete error/
  differential acceptance remain open. Six final service ELFs select the SDK.
  This is not all-host acceptance; Traefik Go middleware remains.
- NativeOps now forbids unsafe code. LoadedEngine has no unchecked Send/Sync;
  compile-fail doctests protect thread affinity. Rc/Weak share a native instance
  only on its owner thread while keeping rulesets separate. Engine drops before
  the last process reservation is released. The FFI RwLock remains intact.
- NGINX has actual ABI descriptor/export tables, directive merge/validation,
  private master preparation, worker/reload lifecycle, pool-owned self_cell
  request sessions, asynchronous body reading, header/body/log filters and
  common P1-P5/cleanup. Memory bytes are borrowed; existing file descriptors are
  duplicated/read in zeroized bounded chunks without consuming host offsets.
- NGINX default Phase4Off retains configured engine body inspection. Safe uses
  exact completed/committed rule eligibility and records actual continuation
  without reopening terminal phases. Strict truncates the client response;
  complete transport-action metadata remains open. Synchronous budget is
  post-return, not a hard interruption, with legacy timing parity still open.
- Official ngx0.5.1 plus nginx-sys Git commit
  1070e741708843c0b1c8fa740df7abf4e0c89e3f uses bindgen 0.73.2 for canonical1.31.8
  layout. Targets are isolated by ABI. Vendored CI host is1.30.4. self_cell 1.3.0
  supplies owner/dependent lifetimes; no manual bitfield offsets are used.
- Apache now has a real security3_module descriptor, APXS-generated bindings,
  server/vhost policies, private master preparation, Prefork/APR request ownership,
  body spool/replay and progressive P3/P4 filters. P1 starts in fixups, matching
  the retained route. Directory/Location now merge master-prepared fragments;
  Worker/Event and dynamic .htaccess remain explicitly refused.
  Complete Apache acceptance remains open.
- Separate unchanged official SDK: httpd 2.4.72, APR 1.7.6, APR-util 1.6.6,
  PCRE2 10.50, Expat 2.11.0; official digests verified before external build (248).
- Core preserves an explicit zero status in transport-only host outcomes; a
  prepared response status is not proof of a transmitted status line. Native
  HAProxy HTX/lighttpd and Rust-WASM replacement remain open.
- Core can reuse a validated, preopened event destination and its predecessor
  chain while starting a separately owned ruleset. NativeOps prepares local
  rules on its owner thread and merges reusable fragments without reopening
  files. Disabled runtimes do not start an engine or attach an event descriptor.
  Apache Directory/Location hooks now use this API for request-owned merges.
- Framework root/legacy discovery, nextest0.9.154 schema2 receipts, exact
  source/inventory/test identities, isolated streams, doctest annotation support
  and process supervision are implemented. The native NGINX CLI is separate
  from the default inventory and reuses actual host preflight. Common FNV event
  projection is shared with lighttpd; hash consistency is not authentication.

## Earlier validation checkpoints

These are historical source-bound checks, including old C/Rust differentials.
They do not establish current merged-head or complete profile acceptance.

| Check | Result and boundary |
| --- | --- |
| Stable complete make test-rust, strict Clippy | Exit0 (455):640 engine tests, two compile-fail doctests, six service loader checks, fmt/docs/all-target build/Clippy,18 mock tests and two negative backend selections. |
| MSRV1.90 Framework make rust-test | Exit0 (456):640 unique tests and two doctests, all nine doctest packages inventoried/executed. |
| MSRV1.90 strict all-target Clippy | Complete workspace passed (315). Invocation264 was blocked by the external target's read-only sandbox. |
| Current native Runtime tests | Fourteen passed (436), including prepared fragments, shared/weak ownership, trusted P1-P5/Safe, real I/O-thread reply acknowledgement and interleaved request-body/P3-P4 ownership. |
| Prepared scope ownership | Fourteen Core lifecycle cases (285) and twelve real-engine Runtime cases (289) passed. Private source removal, event-file rotation, parent-first merging, shared hash predecessors and final owner release are exercised. |
| MTP1 component |341 passes21 Traefik tests, including eight real private-socket/native Runtime cases. Final Stable342/actualMSRV343 and changed-package strict MSRVClippy346 passed. This is not forwardAuth host acceptance. |
| Actual Go/Rust MTP1 peer | Published Parent6014/Framework814 pair passed389/390 Stable/actualMSRV:4 authorizations,2 MRC1 sessions,16 Common events,4 normal cleanups, actual rules/Safe-body13, no leases/endpoints/peer/projection.49 Framework guards375 and fixture Clippy379/380 passed. Outer writer is httptest; complete Traefik-host acceptance remains open. |
| Current direct C/Rust Runtime differential | Five cases equal, same SDK3.0.19 and retained exact C revision (230). This does not qualify every profile/error. |
| Native NGINX1.28.3/1.30.4/1.31.8 | Published checkpoint passed all three (281/282/283); new Core passed 1.31.8 (297): 27 H1 cases,123 event hashes/links,26 cleanups, actual worker identities/reload and clean teardown. Bounded H1 only. |
| Native Apache2.4.72 Prefork H1 | Scoped candidate passed (309):47 HTTP cases,203 events/44 cleanups over two private destinations, eight configuration rejections; actual unprivileged workers/reload, mappings, IfModule and explicit .htaccess guard. Clean teardown. |
| Framework regressions | 41 current unique focused cases (265); 42 historical focused cases (222), six existing Common/lighttpd event cases (221), standalone CI receipt/native guards (231), all exit0. |
| Current cargo-audit | Exit0, fresh database, deny warnings (215);60 new package/MSRV/license metadata inspected. |
| Older HTTP differential | 290 parser/metadata cases equal (139), before current host package. |
| Older mutation | Broad response/registry:39 misses/28 unviable (047). Focused deadlines:10 caught/1 unviable (132). No full mutation PASS. |

Failed intermediate receipts/logs are retained: old binding ABI mismatch, Safe
observation attempt, Rust test compilation error, and rustdoc annotation receipt
failure220. Fixes have separate later observed runs. Do not rewrite those
failures into successful history. Current documentation/generator/CI checks are
reconciled at delivery; prior public head results are not current qualification.

## Reproduction and next work

Living plans are .codex/plans/rust-migration.md and the Framework's
.codex/plans/rust-workspace-support.md. Keep user-requested local progress,
retained plan, C mapping and findings current. Original inventories retain133
Parent and146 Framework C/C++/Go paths; classification and full parity are open.
The new Framework Go compatibility fixture adds one retained-reference file to
that dated baseline and must retire at final acceptance; it is no target exception.
The paired versioned roadmap and NGINX crate guide contain current boundaries.

Private run root:
`/var/tmp/codex/ModSecurity-conector/runs/rust-migration-20261222`.
It holds validation.jsonl, run-check.py, delivery.json, SDK, task tools and logs.
Framework run root is the corresponding external ModSecurity-test-Framework run.
Use explicit checkout/revision, Framework Python and external output/temp paths;
global exported checkout paths can still point at an older repository location.
Execute shell commands directly. Source bindings are checked before/after
children: finish source edits before running a bound host/Framework invocation.

Scoped Apache checkpoint is published with exact-head CI green; published host
receipts322/323 passed. MTP1 code6014 and Framework interoperability814 are
published; prepared output b6ff8929 has green exact-head CI51155825620 and
published-pair peer proof404. The incremental body API is implemented in this
increment; the following update adds the actual async controller/CLI. Next
complete startup/config parity, process workers and full service/host adoption. Continue
Apache's remaining MPM/filter-mode/lifecycle/configuration parity and the full original task:
all native/external profiles, E3/E4 management/service adoption, bounded multicore,
remaining Framework C/Go, full host/protocol/differential/fault/fuzz/mutation/load/
resource qualification, dependency catalogue and CI/documentation. Never stop
at a compiled module or this bounded NGINX checkpoint or declare the overall
goal complete while those requirements remain open.

Version availability audit:20 host/SDK entries,217 Rust names (137 selected,
31 selected names with newer releases),6 Python names,15 Go names and33 CI
entries. Task-local versions/version-review.* holds the bilingual audit. No
blind pin/system upgrades. MRTS metadata unavailable; Sonar waived. The audit
is complete with explicit exceptions; upgrade qualification remains separate.

The shared native-helper extraction initially dropped the NGINX tempfile import:
262 failed before starting the host, retained as a failed invocation.263 reran
all27 canonical NGINX cases successfully, including actual module/SDK mappings.
259 included duplicated imported unittest classes;265 runs41 unique cases.
The current native Apache source preserves the historical IfModule identifier;
full Stable gate269 and28-case/six-rejection host268 passed after that correction.
No code-quality or host guard was disabled.


E4 prepared-output increment: Reply::prepare returns wiped bounded EncodedReply
data and a separate native WriteReceipt. Only data crosses to I/O; the owner
retains the guard until complete socket write acknowledgement. Drop revokes
unclaimed unpublished handles, while an already claimed observer retains the
original transaction. Existing write_with delegates to the same path. No new
dependencies, unchecked Send/Sync, wire or profile changes.395 real native test
passes abandoned/failed/acknowledged TCP I/O and claimed-observer ownership.
396 complete Stable PASS617engine+2docs+18mocks,397 actualMSRV PASS617+2docs,
398 changed-package strict MSRVClippy PASS,399 actual Go peer PASS4/2/16/4.
At this output checkpoint, body reads/TCP service were still synchronous.
The following increment adds body sessions; actual bounded async controller/CLI/
worker adoption remains required. See the paired Core crate guide. Full goal unfinished.

E4 incremental-input increment: Service::begin returns an owner-affine
Authorization borrowing the immutable original request head. append accepts
1..=16KiB within the exact declared entity; finish consumes the session, runs
P2 and completes that same private binding before native handoff. Runtime's
existing body-none begin/EOS policy remains unchanged. Invalid/failed append
immediately cleans native state and retains the first failure. Premature finish
fails400; abort preserves408/400; drop cleans without attesting an HTTP reply.
Existing buffered/streaming APIs use this one pipeline. No metadata/body copy,
dependency, protocol or unchecked thread trait is added.

411 passes25 Core and3 native authorization cases; six new Core cases and one
actual SDK case cover cooperative bodies, original private selectors/raw URI,
native append/EOS errors, input bounds, timeout/abandonment and four cleanup
receipts. Initial407/408 lacked fixture provenance for cleanup;409 fixture
named a transitive crate;410 assumed global event sequence/body-none EOS rules.
Fixtures now follow current contracts; failures remain recorded.412 complete
Stable gate PASS624engine+2docs+18mocks;413 actualMSRV PASS624+2docs, receipt
rust-test-7u7fdzgc;414 strict changed-package MSRVClippy PASS;415 actual Go peer
PASS4HTTP/2MRC1/16events/4normal cleanup with all identity/artifact/SDK guards.
At this input checkpoint TCP I/O was synchronous. The following update adds
bounded async network scheduling/controller/CLI/shutdown; multicore stays open.
Full original migration remains unfinished.


**E4 asynchronous HTTP/MRC1 product service**

Executor-neutral AsyncStream/AsyncFrameStream preserve absolute deadlines and
kernel peer identity without Send bounds or new dependencies. HTTP converts the
original checked socket while retaining acceptance time/endpoints/admission;
its wiped head/body session/write receipt remain on the native owner across
awaits, with explicit chunk yields. MRC1v3 uses consuming serve_next_async futures
that own the connection/lease through partial input/output. Drop cannot leave a
reusable partly read stream. Sync/async paths share native processing/encoding.
Core also ports the ten exact setup profiles and separate stock translation;
these declarations do not qualify ten host implementations.

Traefik adds real Tokio sockets, bounded scoped local future pools and the actual
traefik_forwardauth_service executable. Config/check/serve/listen/max-request/
max-connection/timeout commands, optional private MTP1, private MRC1, expiry and
quota/signal drain are wired to the original Runtime. Classic observer Strict
postcommit capability remains zero, as in the retained route. Six final service
ELFs now require the explicit native SDK. MRC1 binds eagerly before readiness;
retained lazy startup parity remains open. One native CPU owner is not multicore,
and native callbacks retain non-preemptive budgets. Middleware/WASM and existing
C/Go build/reference entrypoints are not retired.

420 Core539 passed before canonical-profile tests;421 Core strict Clippy and422
two actual Tokio socket/deadline cases passed.423 actual SDK+TCP/UDS passes slow
HTTP/partial-MRC1 beside another original native P1-P5/Safe-P4 lifecycle.425
changed-package strict Clippy/426 Traefik tests/427 actual binary build passed.
432 Stable and437 actualMSRV product CLI/unchanged Go peer passed4HTTP/2MRC1/
13frame-results/16Commonevents/4normalP5 with live executable/SDK maps, source/
projection/lock/artifact identities and full process/endpoint teardown. Each also
passes separate one-slot/one-quota408/queued-peer refusal and real MTP1/MRC1 claim
followed by quota-overriding SIGTERM: one original native local connector error/
cleanup with4 Common hashes, no invented client/upstream cancellation. Outer Go
writer remains httptest; these are service/component receipts, not Traefik-host
or physical late-action qualification.433 ten Framework rejection guards pass;
forced-events JSON is explicitly synthetic validator input.435 old mode passes.

430 exposed quota grace expiring before its own read-timeout408 could be written.
Quota draining now covers two existing HTTP budgets plus configured companion
TTL, while each absolute read/write deadline stays fixed; signal grace remains
shorter and overrides quota drain.431 failed a fixture's MRC1v1 header, corrected
to the checked-in strictv3.419 had two known sandbox chown fixture failures;
420 host-context pass follows. Failed receipts remain retained.

436 complete Stable gate passes640engine+2compile-fail docs+18mocks,all-target/
six loaders/fmt/docs/strictClippy/negative backends.434 actualMSRV complete
Framework gate passes640unique+2docs (no failures/ignored/filtered cases), receipt
rust-test-sjzpnwoy.439 strict changed-package all-target MSRVClippy passes.438
current-wire native socket test passes after deriving its valid partial header
from protocol constants; corresponding actualMSRV440 also passes.
Parent/Framework docs, generated availability and exact-head delivery/CI follow.
Full multicore/process/reload, startup/config/C differential, every host/protocol/
fault/fuzz/mutation/load/resource and no-owned-C/Go acceptance remain unfinished.


**Native intervention explanation parity**

The actual native bridge now preserves the retained fixed public explanation,
"ModSecurity rule requested an intervention", for disruptive rule/limit
decisions. Native logs remain separate inputs for rule identity/classification;
their contents are not substituted for this explanation. Allow stays unchanged.
Existing actual-SDK Runtime cases now assert the explanation for P1-P4 and its
absence for Allow.454 passes,455 complete Stable passes640 engine-backend tests,
2 compile-fail doctests and18 mocks with all build/fmt/Clippy/docs/six-loader and
negative-backend checks.456 actualMSRV passes640 unique tests+2 doctests, receipt
rust-test-rocp_i1r;459 changed-package strict MSRVClippy passes.

457 Stable and463 actualMSRV product CLI/unchanged Go/lifecycle receipts pass;
464 the existing library-fixture mode passes with the strengthened outcome
validator.462 all51 focused Framework guards pass. They now reject a missing,
empty or substituted native explanation in P1/P2/P4; no new test definition or
default case was added.461 regenerated only the archive source identity;9285
on-demand definitions and the100-case default remain unchanged.

460 compares four actual HTTP/native lifecycle cases against unmodified C
reference f6804b6f. Both original Common event chains verify. All event fields
match after validating/normalizing volatile transaction/correlation IDs, times
and verified chain values. The native explanation is compared without omission.
This bounded comparison uses external C stop and Rust quota drain; it does not
qualify CLI/startup/quota/host/load parity. No C/reference implementation changed.

Framework446 ran the lint recipe through the read-only response-body report
check, which rejected the task's external OUTPUT_ROOT.458 corrected that input
to the existing Framework report root and passed all8 remaining unchanged recipe
commands, including documentation. Build/cache/runtime roots stayed external.
No source or validation control was changed to obtain this result. This is
recorded as prefix plus corrected remainder, not a single successful full local
invocation. Current-head complete CI remains a separate requirement.

Published async controller ab51d985 has successful exact-head CI51180502614.
The following reason correction and paired Framework delivery have their own
source bindings and pending exact-head delivery/CI. The full migration remains
unfinished, including multicore/process workers, reload, every host/protocol,
full differential/fault/fuzz/mutation/load acceptance and C/Go retirement.


**Actual native body-limit controls**

Two additional actual-SDK Runtime cases cover request and response Reject
limits configured only in the native rules. They verify Deny, native body-limit
marking, absent rule ID, the fixed public explanation, byte accounting and
finished cleanup.474 reuses the unchanged C reference probe;476/477 each pass16
native Runtime tests on Stable/actualMSRV.478 compares the two controls exactly
on both toolchains: request19/response0 bytes and request15/response12 bytes,
HTTP403 and normal finished cleanup.479/480 strict all-target NativeEngine Clippy
passes. Test inputs/rules/profile match the C controls; no product/C/Go code or
dependency changes are introduced by this test increment.

473 initially expected413 for every request-limit rejection. The retained
contract accepts native403/413; the selected3.0.19 C control returns403. The test
was corrected using that independent observation, with byte counts and strict
limit/explanation/cleanup assertions retained. These two focused cases extend
the previously recorded complete workspace gates; current-head CI is tracked
separately. Full limits/protocol/fault/fuzz/mutation/load and all-profile
acceptance remain open.

## Native Rust HAProxy response-companion checkpoint

The optional Linux `native-htx` feature now registers actual HAProxy callbacks
against generated, selected-build ABI declarations. The current Parent tuple
is official HAProxy3.2.26, archive760ef35fafc1e05844e73ad07e138e9e96fddbf5de02f606249c027f754827da.
The build verifies every source member and materialized copy, refuses unsupported
Make/ABI/target overrides and unsafe Make paths, copies no project C filter and
links the Rust library statically. SDK notices remain with the selected source.
The host is a Core MRC1 client; the same original Rust SPOP/NativeOps transaction
owns libModSecurity3.0.19. No second native engine or Tokio runtime runs in HAProxy.

Published response-observer Rust source32afbdb2e344b0b5072667f9d7f03501a03fa67a82b725108cccbbfba95410b5
and lockae93ccf3b8087dc95030079a2817b3e478981aa35c5f709faf90fda628e90eb0
have11 native-feature unit cases and warning-denied feature Clippy on Stable and
actual Rust1.90. Stable native752 and actual-MSRV753 each pass45 HTTP/45 original
contexts/220 independently verified original Common events, six config controls
(one valid/five rejections),41 bound inputs, and complete process/thread/socket
cleanup without forced teardown. Receipts haproxy-native-pckuffrm and
haproxy-native-acshys89 bind current Framework source
6cc1c1a0668fa32d33f75e31717ebd034b8d9913584b686bc2bf32ea246dee4f.
They are dirty-source qualification; final commit-pair delivery/runtime/CI is
tracked separately. No TCP RST or H2/H3 claim follows from HTTP/1 truncation.

The native observer preserves P1 variables into P3/P4, distinguishes original
SPOP/HTTP IDs, handles empty data callbacks and current HTX.first after separate
or coalesced100 replies, and cancels once on post-P3 reset. Peer ownership leaves
the context before reentrant host actions; detach nulls before free. Off/Safe late
rules continue; native Reject stops the owned stream. Real IPC timeout, active
service SIGTERM, client reset and premature upstream close retain original typed
causes and no fabricated EOS/outcome. Client reset keeps upstream open until the
original native owner confirms it. Completed and interrupted body counters are
checked against fixture bytes. Private UID/GID and frame budgets remain Core-owned.

Only already-selected bindgen/libc direct edges are added: all159 package objects,
versions, checksums and sources stay exact. No C/Go reference, Parent gitlink/pin
or MRTS change. Framework's native lane/guards/docs/archive are a separate PR307
increment. Full default Stable754/actualMSRV755 workspace gates, native-feature
warning-denied documentation756, actualMSRV all-target build764/Clippy765 and
all seven final service loaders766 pass. Parent docs760/Change Record761,
Framework docs763 and generated archive758 pass. Delivery/current-head CI remain
pending. Framework adapter run762 passes168 of169 tests: the unchanged clean
Parent6461a5b7/recorded Framework1fdfcf41 pair fails before execution because its
old inventory binds paths removed by the Rust rewrite. This is retained as a
recorded-pin compatibility gap; no test, gitlink or revision pin is weakened.
Pure direct-engine HTX, full operational CLI/default/config/worker equivalence,
H2/H3/TLS/version/C-differential/fault/fuzz/mutation/load/reload/multicore/hard-hang
acceptance and all remaining original migration goals remain REQUIRED.

## Native direct HTX checkpoint

The earlier published response-observer pair Parentfd6f17ed/Frameworkb07ae5d1
passes Stable797/actualMSRV798 and its exact-head CI. This checkpoint additionally
implements direct `haproxy-htx` P1-P4 on the original Core transaction. Generated
selected-build ABI declarations supply actual endpoints/stream IDs and all
request/response callbacks. Core retains policy, audit and P5/free ownership.
A thread-local weak native seed and self_cell keep overlapping configuration/
session lifetimes safe without unchecked Send/Sync or a production Tokio runtime.

Actual HAProxy3.2.26/libModSecurity3.0.19 direct Stable844 and actualRust1.90 MSRV845
each pass47 HTTP/47 original native transactions/235 independently recomputed
Common events,11 configuration controls and2 controlled native-rule startup
refusals. Receipts haproxy-direct-native-j4wfg919 / haproxy-direct-native-s_fzkrwi
bind Parent Rust source
c0a7617a0251d11c7b010915fc7945d58eda145b61d212138c6c48da7fa4bba5,
lock6e9b649cf111fd40b46d5b95b0b5f8904b6dd208b33b0a2bc31cfcd902e54f5f,
and Framework executable source
2f98d4e7b2c4c5497d0dbca41f0d84828f9d7b597519803abe050a42afbd419c.
Each checks37 bound inputs, actual host/SDK mappings and complete unforced cleanup.
Cases include P1/P2/P3 deny, redirect, same-owner P1 TX variables through P3/P4,
HEAD/204/304/100, Off/Safe, native request/response Reject, Safe late rule Drop,
parallel requests, typed client/upstream failure, recovery and active response
drain. A six-byte actual client prefix precedes controlled upstream EOS. The
request fixture records zero application dispatches in these bounded runs;
streaming direct P2 still makes no general request-withholding promise.

Companion regressions850/851 with these same new combined-feature host builds
each pass45 HTTP/45 original transactions/220 original events. Receipts
haproxy-native-0ws9lv6z / haproxy-native-njl2gztm bind the same source pair.
Combined feature SDK/ABI832/833 each pass20 tests; warnings-denied835/836 pass.
Stable workspace842 passes748 tests (728 native,2 compile-fail docs,18 mock);
actualMSRV843 passes730 native/doc tests with zero ignored. ActualMSRV all-target
build847 and all seven final service loaders848 pass. Client-only optional
feature852/853 passes13 ABI cases/strict Clippy. Root lock retains all159 package
versions/sources/checksums; only the already-selected self_cell1.3.0 direct edge
was added. Framework archive839 retains9333 definitions in736 sources without
changing80 default selectors/100 unique default cases.

Earlier failed observations remain retained: missing trusted component provenance,
isolated SDK tests racing for one process engine, fixture request-counter/error-
phase assumptions and a duplicate stop signal during drain. Three SDK component
cases now share an existing futures-aware cfg(test) guard; production ownership
is unchanged. Drain sends one actual active-response SIGUSR1 and then awaits
clean exit, preserving zero-exit/process-group/P5 checks.

The direct owner currently admits only actual nbthread1 and Off/Safe; Strict
capability remains zero. This is a bounded implementation checkpoint. Full
direct profile/CLI/default/config/worker/protocol/version/C-differential/fault/
fuzz/mutation/load/reload/multicore/hard-hang acceptance stays REQUIRED. The
recorded1fdf inventory compatibility gap remains; Parent gitlink/revision pins
and MRTS stay unchanged. Local source qualification, published-pair qualification
and current-head CI are separate delivery evidence.

The direct checkpoint is delivered in Draft PR580/307, base rust. Exact published
Parenta2a034a7/Framework41eeb271 passes direct938/939 (47/47/235) and companion
940/941 (45/45/220), with clean current-head Parent/FW CI. Native patched-lighttpd
work is detailed below. All other original migration goals, including Go/Framework
retirement and worker architecture, remain required; overall migration is
IN_PROGRESS.

Expanded on-demand adapter suite855:173 of174 tests pass; the one retained error is the clean recorded Parentfd6f17ed/Framework1fdf inventory compatibility gap before execution. Tests and pins are not weakened. Earlier849 extra fixture failures came from inconsistent declared/temp roots; consistent Framework-owned roots854/855 resolve them. ActualMSRV client-only strict Clippy857 also passes.

## Native patched-lighttpd checkpoint

The opt-in native-patched feature now implements the actual ABI-2 loader and
typed configuration/request/response/body/abort/reset callbacks against the
selected unchanged external lighttpd1.4.85 SDK. It builds no project C plugin or
C shim. Shared native-engine HostRuntime/HostSession retain one original Core
transaction and thread-owned Rc/self_cell lifetime; HAProxy direct delegates to
the same owner. No unchecked Send/Sync or production Tokio runtime is introduced.

The Parent build-review producer verifies release/patched source, exact SDK
configuration/host/hooks/library, source/lock/compiler and immutable Rust module.
A closed bootstrap-output list is separately hashed, not claimed independently
reproduced. Streaming P2 explicitly gates upstream dispatch. Core owns all
policy/limits/events/P5; final commitment excludes previous/1xx writes. Complete
HEAD/204/304 metadata establishes an empty entity; ordinary premature upstream
EOF retains typed failure without fabricated EOS. Native limits remain distinct
from ordinary Safe continuation and actual Strict abort.

Initial actual-host Framework989 Stable/990 actualRust1.90 each passes22 HTTP/
22 original TX/108 independently verified original events and12 startup controls
using libModSecurity3.0.19. All six host scenarios drain SIGINT/exit0 with no
forced cleanup. Stable985/MSRV986 component/doc tests and strictClippy994/995
pass; Framework996 passes26 focused evidence guards. Archive997 retains9343
definitions/737 sources with unchanged80 default selectors/100 unique cases.
These are bounded source observations, not final published-pair qualification.

Published on Parent84dc17af/Frameworkaa5121a2 through existing Rust-only Draft
PR580/307. Exact published-pair1042–1047 all PASS (228HTTP/1126original events),
independent artifact/chain verifier1049 PASS. Current-head CI51364651099/
51364635211/51364635080 all SUCCESS. Continue the original full migration.
Full lighttpd protocol/version/configuration/
reload/worker/multicore/encoding/C-differential/fault/fuzz/mutation/load/hard-hang
acceptance remains REQUIRED. Parent gitlink/revision pins, MRTS and references
stay unchanged. C findings remain only in the ignored private local file.

Whole-workspace Stable1011/actualMSRV1012 each PASS752 tests, zero ignored,
all-target/final-loader/docs/strict-Clippy/fmt/mock/backend-refusal controls.
The earlier sandbox UID0-only mapping caused ownership fixture failures999;
unchanged controls pass outside that namespace1010. Stable998 exposed a Traefik
test path-before-listen race; the fixture now observes the existing executable
ready marker without consuming admission, all ten service cases1009 pass.
Shared HAProxy combined SDK/ABI1005/1006 each passes20; final native lighttpd/
native-engine1007/1008 passes. Parent bilingual/path/link1013 passes. Expanded
Framework1002:183/184; recorded1fdf references missing all-connectors-no-crs.yml
before execution. Both existing Draft PRs currently report unmergeable; no merge
or history rewrite is authorized/performed. Delivery/current-head runtime
qualification remain pending; later local results follow below.

Final source: Rust16ef9cbbb9be6fd7633a64204afc18a8b77ff7fe0a04c39874943d2557c1e956,
Framework112a7af8a6176d69d063861fb11e936ea2b9baaa49e46b4e6f03ecbda1025e66.
Lighttpd1023/1024 each22/22/108 and12 startup controls PASS with exact response
bytes, including empty HEAD/204/304; all six hosts exit0 without forced cleanup.
Shared-owner actual HAProxy direct1025/1026 each47/47/235; companion1027/1028
each45/45/220; client-only1029/1030 each13PASS. Framework focused1021 passes28;
archive1022/1031 is9345 definitions/737 sources, default80/100 unchanged; docs1032
PASS. Lint1001 prefix commands pass but its report-owner check FAILS on wrongly
selected OUTPUT_ROOT=evidence. Corrected1033 repeats the failed and every remaining
unchanged recipe command, all PASS; aggregate1001 remains FAIL and clean
aggregate/current-head CI stays separate. No validation gate changed. PID-file
publication race1018 is corrected only in the fixture, preserving the8s bound
and actual executable/group/socket checks. All failed observations remain retained.

## Canonical composite ext_authz checkpoint, 2026-12-23

The production Rust composite now selects canonical envoy-ext-authz and Core
CompanionRegistry. One native owner keeps original P1/P2 transactions and
single-use P3/P4 observers, transport admission through native cleanup, Core
pending/total/TTL controls and original lifetime. Canonical and public transaction
IDs remain separate. Expired pending/claimed state releases native ownership;
known local timeout/protocol causes remain typed. Native handles stay on their
owner, with all SDK calls through modsecurity-rs. Internal handoff confirmation
asserts no physical gRPC delivery or HTTP action.

Stable1078/actualRust1.90 MSRV1079 each PASS43 component tests,19 executable/SDK.
Strict Clippy1074/1075 PASS before the final two test-only additions. Framework
1076 passes21 focused guards; archive1087 has9350 definitions/737 sources,
byte-identical80 default selectors/100 cases. Existing EN/DE component docs/CRs
record this source-qualified checkpoint.

Actual Envoy1.40.2/libModSecurity3.0.19 composite1080/1081 each PASS17 HTTP/
16 original native TX/69 original events in6 configurations. Host34-byte
pre-authorization rejection keeps original413 without a fabricated native TX;
the33-byte boundary passes. Actual origin checks confirm complete request bytes,
P1/P2 gating and removal of reserved HTTP correlation; response headers contain
no internal lease. Actual first-byte/Off/Safe/Strict/native Reject/redirect/HEAD
retain separate native, host and client evidence. Direct1082/1083 each15/15/64
PASS. Independent verifier1089 rechecks all four source/artifact/input/event/
host/origin closures,64HTTP/62TX/266events, empty origin errors and complete
unforced cleanup. Rust a4a97e088e92cd1b42ab374dbea375a247fd2e6c946e486e1b7608d8c715f784;
Framework executable78871acee0f31ea092568f40ac491bb74a7cd8e2ad6b04a0015c9c6f8386be7e.

Complete workspace1085/1086 each PASS758 tests (740 native/docs,18 mock), zero
ignored, all-target build/seven final native loaders, warning-denied docs/Clippy/
fmt and backend-refusal controls; totals confirmed1093. Parent bilingual/link1091
PASS. Expanded adapter1090 passes190/191, sole retained recorded1fdf contract/path
error before execution. Full Framework lint1088 retains two timing failures
under concurrent builds; both unchanged controls1092 PASS after builds ended.
Serial aggregate1094 retains one1.0394s/1.0s wall-clock failure in canonical pin
sync, despite the same control passing earlier in that invocation. Unchanged
complete target1105 PASS29; all18 remaining unchanged recipe commands1106 PASS, including complete
documentation/contracts/catalog/diff checks. Aggregate1094 remains FAIL. No tool/test/timeout was relaxed; private
profiling1104 intercepted the target exit status and is retained as diagnostic
failure, not functional evidence. Next publish
the reviewed explicit files through existing Draft PR580/307 base rust, verify
new heads/CI/pair, and continue the complete original migration. Separate HTTP
ext_authz and old standalone PoC unification, experimental official native
dynamic-module investigation and full protocol/version/C-differential/fault/
fuzz/mutation/load/worker/multicore/hard-hang acceptance remain REQUIRED. All
earlier failed development runs are retained. No C/Go reference, protected
gitlink/pin or read-only MRTS change is included; C findings stay local only.

Additional original-native-state probes1098–1101 set TX:rust_original_context in
P1 and require it in the existing P3/P4 native rule chains. Composite17/16/69 and
direct15/15/64 remain PASS on both actual toolchains with all original assertions.
Independent1102 verifies actual rule predicates, separately bound private driver,
source/artifact/input/event/host/origin closure and complete unforced cleanup.
No executable-source digest changes; this adds actual native state evidence,
while maintained fixture/CI integration remains a full-profile follow-up.

## Current command execution (2026-12-27)

The current user explicitly removed RTK from project and active agent configuration.
Execute authorized native commands directly and preserve independently required
authentication/isolation. Historical wrapped-command receipts remain historical.
Full Rust migration resumed; the Common Rust fixture work remains the next
implementation step after direct-execution validation. No full profile is newly
accepted.
