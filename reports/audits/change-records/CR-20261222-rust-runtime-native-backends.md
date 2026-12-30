# Change Record: CR-20261222-rust-runtime-native-backends

**Language:** English | [Deutsch](CR-20261222-rust-runtime-native-backends.de.md)

Interim implementation record for Draft PR #580 targeting rust. The complete
Rust migration remains unfinished.

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261222-rust-runtime-native-backends |
| Date (UTC) | 2026-12-22 |
| Base revision | `27fc0e59ffa14042a0fc8eac0930459797af3252` |

## Motivation and problem statement

Complete shared Runtime/companion ownership and byte-preserving authorization,
select the requested current official engine SDK, and replace the NGINX sentinel
scaffold with an actual native module, then implement the Apache Prefork native candidate. Preserve legacy references and distinguish
implemented components from complete all-profile acceptance.

## Acceptance criteria

Ordered phases/EOS and monotonic commitment, distinct engine/observed host outcomes,
bounded live companion admission, exactly-once cleanup and explicit backend/SDK
selection. Native NGINX must load a real descriptor, use host configuration/pools/
workers, process asynchronous request bodies and real response filters, and retain
source/artifact-bound H1/lifecycle evidence. Full migration remains a separate goal.

## Implementation decision and rationale

Reuse generic Core Runtime/NativeOps for native modules and service components.
Live RAII leases keep capacity through native cleanup; MRC1 and authorization
retain bounded I/O/admission and byte-preserved metadata. Owned native configuration
uses the same parser validation and startup path.

Official ngx 0.5.1 plus nginx-sys commit
`1070e741708843c0b1c8fa740df7abf4e0c89e3f` supplies actual NGINX ABI declarations.
Bindgen 0.73.2 handles the canonical 1.31.8 bitfield layout. Separate ABI targets
prevent cache reuse across host configurations. Rc/Weak and self_cell keep native
engines/transactions on their owner thread/process; unchecked LoadedEngine
Send/Sync implementations are removed and protected by compile-fail doctests.
NativeOps itself now forbids unsafe code; host-pointer operations remain in the
NGINX FFI boundary.

The master opens private rules/event outputs before workers fork/drop privileges.
Request pool cleanup owns one context across internal redirects; asynchronous
body callbacks balance host lifetime. Filters drive P3/P4 and observe EOS/commit.
Phase4Off keeps configured engine body inspection. Safe continuation uses the
exact Core guard and records accepted host output without reopening terminal
engine phases. Strict client truncation is retained separately from unobserved
transport actions. The synchronous budget remains post-return and includes Core
bookkeeping; exact legacy timing/large-body parity remains open.

## Changed files

Core configuration/runtime/response/registry and authorization/transport pieces;
NativeOps and real-engine tests; NGINX descriptor/directives/request/filters/pool/
worker lifecycle and paired crate guide; actual Apache descriptor/APXS/APR bindings, server/vhost policies, Prefork/pool
ownership, body spool/replay and progressive filters; SDK/link metadata, pinned dependencies and
build prerequisites; paired architecture/ADRs/handoff/roadmap and this single
Change Record pair. Historical root verification text is qualified and redacted,
with missing German companions supplied. Framework CLI/receipts are a separate
repository delivery; Parent gitlink/revision pins and MRTS remain unchanged.

## Commands executed

Exact RTK commands, environments and numbered logs remain in the private task
ledger. Current Stable make test-rust with CLIPPY=require passed (225): all-target
build, five final service loader checks, 592 engine tests, two compile-fail
doctests, warning-denied docs/fmt/Clippy, 18 mock tests and both negative backend
selection checks. MSRV 1.90 Framework make rust-test passed 592 tests and both
doctests across all nine listed packages (223); complete MSRV all-target strict
Clippy passed (228).

Eleven current native tests passed with emitted comparison receipts (229).
Five real C/Rust Runtime cases matched with SDK 3.0.19 and retained exact C
revision (230), including decision/status/rule/body counts and final cleanup.
The earlier HTTP parser/metadata comparison matched 290 cases (139); it predates
this host package and does not qualify every profile/error path.

The new lockfile passed cargo-audit with denied warnings and a fresh database
(215); 60 new resolved packages and their license/MSRV metadata were inspected.
Framework focused tests passed 42 cases (222), plus six existing Common/lighttpd
evidence regressions (221). Its CI receipt/native guards also passed without
Parent selection (231).

## Security impact

Preserve the FFI RwLock, native version refusal, private IPC, bounded state and
all existing CI controls. Remove unchecked thread traits without transferring
native handles between threads. C findings stay in the ignored 0600 local file;
no new C finding report is included. Concrete inherited report details are removed
from the current document; ordinary Git history is not rewritten. Raw runtime
logs/payloads, local plans and findings are excluded from delivery.

## Runtime evidence

Use unmodified official GitHub libModSecurity v3.0.19, commit
`3e7c72a5da28805b9b39b1f08da86eebe4b48aa1`, archive SHA-256
`4e8f62b55980e8fc922750878105be7720a8f3286faafa57a2bf8c3f5a68dc81`.
The wrapper reports 3.0.19; all 39 declared native symbols are present. API
minimum remains 3.0.18; older system 3.0.14 stays unchanged/refused.

Current native NGINX 1.28.3 / 1.30.4 / 1.31.8 runs passed 27 H1 cases each
(226/224/227), including Allow/P1-P4, default-Off inspection, Safe/Strict, HEAD,
file-backed async request, keepalive, off-override, redirect, internal redirect,
parallel requests and reload. Each has 123 verified events, 26 successful
logging/cleanups, two actual unprivileged initial/reloaded workers, unchanged
source/artifact/input bindings and clean master/group/projection teardown. Common
event hashes/links are same-host consistency evidence, not authentication.

Apache update: unchanged official httpd2.4.72, APR1.7.6, APR-util1.6.6,
PCRE2 10.50 and Expat2.11.0 were built externally from digest-checked archives
(248). Bindgen0.73.2 reads selected APXS/APR headers; self_cell/Rc/Weak retain
native ownership. P1 starts in fixups, matching the retained route. Private APR
files replay inspected bodies unchanged to the handler. P4 preserves progressive
prefixes and evaluates at EOS. Intentional abort retains its rule cause; an
explicitly unknown visible status remains zero in the host event. The existing
Rust API regression was strengthened without changing C code.

The complete Stable gate with CLIPPY=require passed594 engine tests,two doctests,
18 mock tests, build/fmt/docs/loader and negative backends (257). Apache H1
passed28 HTTP cases and six configuration rejections (258), with131 checked
events/27logging/cleanups, actual65534 workers before/after reload and clean
teardown. File-backed replay preserved32,014 bytes. Progressive chunked Safe
completed normally; Strict/Off withheld the terminal framing. Further follow-up
guards receive fresh invocation evidence before delivery.

The requested availability audit covers20 host/SDK entries,217 Rust names,
six Python names,15 Go names and33 CI entries;31 selected Rust names have newer
releases. Availability is not complete upgrade qualification. MSRV1.90 stays;
immutable/historical/CI pins are not blindly replaced. MRTS metadata was
unavailable; Sonar was waived. Structured primary metadata and a bilingual
review remain in the private task run.

Prepared scope ownership adds reusable NativeOps rule fragments and Core startup
with an already opened event destination. The source retains its parsed rules;
request rulesets share the same owner-thread engine and preserve parent-first
merge order. Event clones retain the descriptor and predecessor chain until the
last owner drops. Destinations must match; disabled runtimes neither initialize
the engine nor attach a descriptor. Ordinary startup still loads rules before
opening its event file. Fourteen Core lifecycle cases passed (285), twelve actual
engine Runtime cases passed (289), and focused all-target strict Clippy passed
(288). The native test removes the private rule source and rotates the event file
before repeated runtime creation; decisions, rule order, cleanup and hash links
remain valid. That preceding API increment alone did not implement Apache
Directory/Location hooks; the scoped follow-up below adds them.

Current component validation: Stable complete make test-rust with CLIPPY=require
passed (291), including598 engine tests,two doctests and18 mock tests. Actual
MSRV1.90 Framework make rust-test passed598 unique tests and two doctests (294);
changed Core/Native all-target strict Clippy passed (298). Apache296 passed28
HTTP/six configuration rejections,131 events/27 cleanups; NGINX1.31.8 passed27
HTTP cases,123 events/26 cleanups (297). Both observed host identity, mappings,
reload and complete teardown. Earlier290 failed two existing chown tests in the
restricted UID namespace;291 used the authorized host context. Invocation295
omitted the required native profile and stopped before host start;296 selected
the required profile. Native intermediate286/287 expected provenance-only
cleanup without supplying trusted provenance;289 corrected the test invocation.

Directory/Location follow-up: actual create/merge callbacks and context-aware
directives parse sources in the master. Request-time policies retain explicit
Off/On, ordered unique fragments and selected scalar settings. New per-request
Runtime rulesets merge prepared server/directory/location sources while reusing
preopened matching event handles. The weak registry retains no dead scope or
dynamic ruleset cache. Missing host config/merge fails closed. Generated Apache
context checks reject .htaccess even through AllowOverrideList. Prefork is
required before any request can read owner-thread state.

Actual Apache309 passed47 HTTP cases and eight configuration rejections, with203
verified events/44 normal cleanups over two private destinations, actual initial/
reloaded unprivileged workers and module/engine mappings. Directory P1/P2/P4,
parent-before-child order, nested Off/On, Off-vhost/On-directory, sibling isolation,
scoped parallelism, reload and explicit .htaccess rejection are exercised. Core
validation/private-file guards remain unchanged; no request reopens rule/event
paths. Scoped strict all-target Clippy passed (308); Framework41 guards passed
(306). Initial305 passed all46 HTTP cases but its new verifier incorrectly
expected URI metadata on canonical cleanup rows;307 corrected that assumption
and passed, preserving all phase/decision scope, hash and cleanup checks.

Final scoped verification: full Stable make test-rust/CLIPPY=require passed (310),
598 engine tests,two doctests,18 mocks and all loader/backend/fmt/docs/build gates.
Actual MSRV1.90 make rust-test passed598 unique tests and two doctests (311);
complete workspace all-target strict MSRV Clippy passed (315). Framework41 final
guards passed (316), documentation (312) and unchanged inventory/archive checks
(313/314). Parent EN/DE/link and Change Record checks passed (317/318).

MTP1 component follow-up implements Traefik's actual private TrustedBinding on
the native registry owner thread. A shared safe private Unix listener and
payload-free MSG_PEEK readiness helper support128 bounded sessions,1s transfer
deadlines,5s TTL, local UID/GID, single claim/completion/query and original-inode
cleanup. The codec preserves exact MTP1 v1 framing, rejects unsupported positive
reuse, bounds all IDs/frames and wipes secret storage. Standard token comparison
directly names already-locked subtle2.6.1; no resolved dependency version changes.

341 passed21 Traefik tests, including eight real-socket/native tests: partial
peers/query deadlines, capacity/recovery, expiry, EOF, one-time lifecycle,
P1/P2 denials, selector removal before native P1, original-handle confirmation
followed by native P3/P4 and unpublished-reply revocation.338/339 passed the
preceding20 on Stable/actualMSRV1.90;340 strict Core/Traefik Clippy passed.333
compiled an invalid io::Result comparison, fixed334;335 missed the query encoder's
Result, fixed336. Failed logs remain. This is a library integration; retained
Go/C interoperability, complete forwardAuth controller/CLI and workers remain
open. C/Go references and Framework gitlink/pins are unchanged.

Final MTP1 validation:342 full Stable gate passed616 engine tests,two compile-fail
doctests,18 mocks, five loaders, build/fmt/docs/strict Clippy and backend rejection.
343 actualMSRV1.90 Framework gate passed616 unique engine tests plus two doctests
with no failures/ignored/filtered cases.346 changed-package all-target strict
MSRV Clippy passed.344 EN/DE/link and345 Change Record checks passed.

Actual cross-implementation follow-up is separately published in Framework814fd954.
Published-pair Stable389 and actualMSRV390 against Parent6014 passed the unchanged
Go observer's private reservation/confirmation and MRC1 writer:4 authorizations,
2 MRC1 sessions,16 verified Common events,4 normal P5 cleanups, actual P1/P2 rules
and Safe-P4 log_only/body13. No pending/private leases, endpoints, peer or runtime
projection survived. Source/projection/artifact identities and the explicit SDK
loader were checked through teardown;26 resolved package identities match the
Parent lock. Framework49 guards375, fixture Clippy379/380, formatting384,
documentation388, archive383 and Python/workflow contracts387 passed. Initial385
lacked local yaml; reviewed helper386 installed canonical purePython6.0.3 solely
in the existing Framework venv, without source pin/system changes.

The Go outer writer is httptest's recorder, with real authorization TCP/private
UDS/native Runtime. Actual Traefik host/physical-client late actions, direct C
interop, full E4 controller/CLI and bounded workers remain required. The temporary
Go test bridge is retained reference and must retire at full Rust acceptance;
the dated146 Framework baseline gains one such file. Parent gitlink/pins/MRTS
stay unchanged. This Parent follow-up updates only paired guide/handoff/current
Change Record; it preserves the Rust identities validated in389/390.

## Known limitations

Apache has bounded scoped Prefork H1 integration. Full directory/regex/vhost combinations, directory-only rule configurations, .htaccess support and Worker/Event remain open; the latter two are rejected. Full Apache parity is open. Complete HTX/lighttpd/WASM and all external
service profile acceptance, E4 controller/CLI/adoption/workers, broad E3
adoption and full Framework C/Go migration remain open. Native NGINX still needs
all supported configurations/versions, subrequests, compression, H2/H3, trailers,
large bodies/limits, fault/cancel/timeout/timing parity, full Strict transport
metadata, differential, sanitizer/fuzz/load and long-duration memory acceptance.

## Remaining risks

The project-wide bounded multicore architecture is unfinished. Historical broad
response/registry mutation retained 39 misses and 28 unviable cases (047);
focused deadline mutations caught 10 viable cases with one unviable (132), which
is not a whole-project mutation PASS. A bounded H1 result does not imply
production readiness. Retained C/Go implementations are not retired here.

## Checks not run and rationale

Full all-profile host/protocol/differential/fault/fuzz/load/sanitizer/release
qualification remains required. Local Sonar was waived by the current user;
independent CI gates remain enabled. Current documentation/generated evidence
and exact-head CI are checked separately during delivery; previous checkpoint
CI results do not qualify this commit.

## Final diff and review status

Normal commits/pushes on codex/rust-migration-20261222 continue Draft PR #580 with
base rust; Framework Draft PR #307 is independent. Earlier rewrite-base removals
and target-branch divergence require reconciliation before integration. Parent
Framework gitlink and revision pins remain unchanged. No merge or production
release is authorized. The local execution contract retains every unfinished
full-migration criterion; remaining Apache scope/MPM dimensions and other native profiles continue next.

Final checkpoint review: Parent bilingual/path/link and Change Record checks
passed (237/238). Framework documentation, inventory and archive checks passed
(239/236/240); only one existing active-inventory source digest changed and
default selection/membership stayed unchanged. Additional archive entries are
on-demand guards. The user's follow-up requests a complete fresh version audit;
newer available hosts are evaluated separately from this tested checkpoint.

Current Apache closeout: complete Stable gate269 and actual MSRV1.90 Framework
gate270 passed, each594 unique engine tests and two doctests; Stable additionally
18 mock tests. Apache268 passed28 HTTP/six rejection cases with131events/27
cleanups, actual mappings and the legacy IfModule name. NGINX263 passed27 cases
after the restored helper import.41 unique Framework regressions265 passed.
MSRV Clippy266 passed;264 was blocked only by the read-only external buildroot.


**E4 prepared authorization output**

Core Reply::prepare now returns bounded wiped EncodedReply data plus a separate
WriteReceipt retaining the original native reply/lease on its registry owner.
Only data moves to I/O. Acknowledging a complete actual authorization socket
write consumes the receipt; drop on partial/failure/abandonment revokes only an
unclaimed unpublished lease. An observer that already claimed it retains sole
ownership through release/TTL. Existing write_with uses the same encoder and
prepare/write/acknowledge path, preserving status/redirect/marker/size/wire rules.
No native trait, dependency, profile or protocol changes. Core guide is paired.

395 actual SDK test passes four scenarios: abandoned, local TCP write failure,
real I/O-thread success with owner acknowledgement followed by original native
P3/P4 rule9004, and receipt drop after an observer already claimed the transaction.
Only encoded bytes/socket cross threads.394 test compile failed on a conditional
move; explicit Option::take models the one owner without any production bypass.
396 full Stable gate passes617 engine tests,two compile-fail doctests,18 mocks,
all-target build/five loaders/fmt/docs/strictClippy/negative backends.397 actual
MSRV Framework gate passes617 unique+two doctests without failures/ignored/filtered
cases;398 strict changed-package all-target MSRVClippy passes.399 actual Go peer
regression passes4HTTP/2MRC1/16Common hashes/4normal cleanup with all identity/
SDK/lease/socket/peer/projection checks. No full controller/CLI, asynchronous body
or multicore worker acceptance is claimed by this API. Original goal stays open.

**E4 incremental authorization input**

Service::begin now returns an owner-affine Authorization borrowing the original
immutable request head. It performs native start/private claim/header stripping
without body reads. Bounded append accepts1..=16KiB within the exact entity,
returning owner control between chunks. finish consumes the session, completes
P2 and the same original binding, then hands off the original native transaction.
Body-none uses Runtime's existing begin/EOS policy. Invalid/native append
immediately cleans and retains its first error; incomplete finish fails400,
abort keeps408/400 and drop cleans without attesting a nonexistent HTTP reply.
Buffered/streaming entrypoints delegate to this path. No new dependency,
metadata/body copy, protocol/profile or unchecked Send/Sync is introduced.

411 passes25 Core and3 native authorization cases. Six new Core tests cover
interleaved entities, bounded/exact input, incomplete/failed/abandoned bodies,
native append/EOS errors, body-none policy and completion against each original
private head, including raw URI bytes. The new real SDK case interleaves an
actual P2 deny with an allowed transaction continuing its own P3/P4 and checks
four native cleanup receipts. Its provenance is owner-controlled test context,
not an HTTP authentication substitute. Event hash links belong to the shared
destination; sequence counters belong to each transaction.

407/408 failed a cleanup fixture lacking trusted provenance;409 failed a test's
transitive-crate reference, corrected through its existing conversion API without
adding dependencies.410 exposed test assumptions about global sequence numbers
and body-none EOS; fixtures now follow the checked-in contracts. Failed records
are retained.412 complete Stable gate passes624engine+2compile-fail docs+18mocks,
all-target/five loaders/fmt/docs/strictClippy/negative backends.413 actualMSRV
Framework gate passes624unique+2docs with no failed/ignored/filtered cases;
414 strict changed-package MSRVClippy passes.415 real retained Go regression
passes4HTTP/2MRC1/16events/4normal cleanup with source/projection/artifact/SDK and
lease/endpoint/process cleanup checks. Native SDK remains unmodified3.0.19.

Prepared-output b6ff8929 has green exact-head CI51155825620 and published-pair
Go proof404. Current body increment still needs its separate normal delivery/CI.
The TCP adapter remains synchronous; these APIs do not yet implement the required
async HTTP/MRC1 controller/CLI, bounded network scheduling or multicore workers.
Full original migration/host/parity/fault/fuzz/mutation/load acceptance stays open.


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
and cleanup counts; independent hash recomputation/full C-event differential
and actual Envoy host acceptance are separate, still required evidence.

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

Previous Parent41c896eb test-rust51199336402 passed; Framework213fa8bf
test-common51184362789 and full lint51184362764 passed. This Envoy increment
requires its own pushed-head CI. Parent/FW Draft PRs remain580/307, base rust.
No C/Go reference, Framework source/gitlink/revision pin or MRTS is changed.
Full Envoy host/physical action, configuration/protocol/fault/fuzz/mutation/load
parity, multicore/hard native interruption and all remaining profiles remain
required. Overall migration is unfinished.

## Stock-lighttpd shared Runtime checkpoint (17a8ea62)

Historical checkpoint; the streamed-transport section below supersedes its transport description.

The actual Rust sidecar now uses Core Runtime/RuntimeTransaction, canonical
lighttpd/lighttpd-stock and integration stock-lighttpd-sidecar. Select exactly
one nonempty LIGHTTPD_STOCK_RUNTIME_CONFIG or retained LIGHTTPD_STOCK_RULES_FILE.
The legacy entry uses native streaming body APIs, phase4_mode=off and
x-request-id; both configured body modes must be streaming. The HTTP transport
still assembles each body up to 1 MiB and does P4 before sending a response.
This is a bounded Runtime-adoption checkpoint, not canonical streaming/spool
or physical-write parity. Those features and the C CLI remain required.

Configured Core header/event budgets and transaction ID selection are active.
The configured Core 128-byte ID policy replaces the prototype's 64-byte selector.
Optional operator MSCONNECTOR_LIGHTTPD_STOCK_RUN_ID uses the trusted API,
80 ASCII alphanumeric/._- bytes, never request-selected provenance. Native
handles remain non-Send on one current-thread LocalSet/Rc owner, with 16 local
I/O futures and 10 s exchange/20 s connection deadlines. This is not CPU workers
or hard native-call interruption. P5/finalization/cleanup belong to Core.
Known protocol/body-limit/timeout causes survive Drop; SIGTERM stops admission
and cancels pending local connections as connector failure without inventing
physical disconnects. Native denials survive logging failure.

Twelve actual executable/SDK tests pass (583): P1-P4/redirects, legacy startup,
configured identity/header budget and recovery, native Reject versus host
assembly limits, chunked/trailers/bodyless responses, malformed upstream data,
timeout, SIGTERM and startup refusal. Original event links are checked globally
across transactions, with one cleanup each; no independent hash recomputation
is claimed. New test-harness readiness/global-chain mistakes are retained in
580/581 logs and repaired. Run 582 incorrectly demanded the optional 304 length;
RFC 9110 permits omission and retained Hyper 1.13.1 omits it. HEAD length and
204/304 no-body semantics are checked; byte-preserving304 parity remains open.
The only lock changes are Lighttpd's direct already-selected zeroize 1.9.2 and
test-only serde_json 1.0.157 edges; all existing packages/pins remain identical.

Final Stable make test-rust (588) passes 679 engine tests, two compile-fail
doctests,18 mock tests, six final service ELF/loader checks, all-target build,
fmt and warning-denied docs/Clippy plus both invalid backend controls. Actual
Rust1.90 Framework make rust-test (589) passes679 unique tests plus two
doctests, receipt rust-test-rvfgou08, Rust source
0f33a5933c7440fb0cf9d98cb9921cedf30964a59166636abe8b4dedf54b32dd.
Strict changed-package MSRV Clippy (587), paired docs/links (590) and current
Change Record validation (591) pass.585 first rejected an allocation in the
new test comparison; it was corrected without suppressing a lint. Normal
Parent-only delivery/current-head CI remains pending. The current
Runtime finalizes before Hyper writes the assembled response, so normal cleanup
is not a physical reply acknowledgment. Actual lighttpd-host, streaming/spool,
write/late-action, full differential/fault/fuzz/mutation/load, reload and
multicore acceptance remain required. Full migration remains unfinished.

## Stock-lighttpd streamed transport checkpoint

The actual Rust entry now composes the existing shared Runtime with canonical
CLI settings, private spool/replay, bounded raw HTTP/1.1 I/O, observed response
writes and final live-snapshot receipts. See the [crate guide](../../../modsecurity-connectors/lighttpd/README.md)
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

### HAProxy shared Runtime SPOP/MRC1 checkpoint

The actual `haproxy_modsecurity_spoa` entry uses canonical haproxy-spoe-spop,
shared Runtime/NativeOps P1/P2 and private MRC1-v3 P3/P4 on the original native
context. See the [HAProxy guide](../../../modsecurity-connectors/haproxy/README.md).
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

Legacy request-only diagnostics stay separate. Real Rust
HTX, actual-host/C-peer qualification, full operational CLI/default/worker
compatibility, multicore/hard-hang isolation and full protocol/configuration/
differential/fault/fuzz/mutation/load/reload acceptance remain required.
No C/Go reference, Framework source/gitlink/pin or MRTS changes in this increment.

## Native HAProxy HTX response-companion callbacks

The optional Linux native-htx feature now registers actual filter lifecycle,
header/data/end/reset/reply callbacks through the selected HAProxy ABI. The
build helper verifies official3.2.26/archive760ef35f, every source member and the
materialized copy, and generates bindings from actual build flags. It copies no
project C filter, patches no source and statically links the Rust client. Native
Make paths/ABI overrides fail safely. Existing bindgen/libc direct edges reuse
all159 exact previous packages/pins/sources/checksums; lock review passes.

The filter uses the existing Core MRC1 client and original Rust SPOP native
transaction, with no second engine/codec/Tokio runtime inside HAProxy. Owned
configuration survives through Arc; no unchecked Send/Sync is introduced. Peer
ownership leaves the context before reentrant host reply/redirect/stop calls,
and detach nulls before free. Empty payload callbacks forward zero without
inventing data/EOS. Header parsing follows active HTX.first after informational
messages, while body offsets remain relative to head. Pre-P3 resets preserve
the pending owner; later resets cancel once without replay. Literal redirect
copies/handles are wiped. Actual host operations precede their MRC1 outcome.

Stable752 and actualRust1.90-native753 each pass45 HTTP/45 original contexts/
220 independently verified original Common events, six config controls and41
bound inputs. Actual host/agent child PIDs, selected SDK3.0.19 loaded maps/version,
original host IDs/headers/P1 variables, P1/P2/P3 deny/redirect, progressive P4,
Off/Safe/native Reject, HEAD/204/304, separated/coalesced100, four parallel
requests per ordinary mode, signal/IPC timeout/client/upstream failure and
recovery are checked. Typed causes, body counters, absent fabricated EOS/outcomes,
one cleanup and full process/origin/relay/socket teardown pass. HTTP/1 truncation
proves neither TCP RST nor multiplexed stream reset. The first client-reset
fixture also closed upstream; its observed upstream cause was retained and the
fixture now keeps upstream open until original native client-cancel confirmation.

Initial private native runs exposed empty-data and retained-informational-header
handling errors in the new Rust code; their guards and actual host regressions
now pass. No C/reference finding or fix is included. Native-feature units11 and
warning-denied feature Clippy pass on Stable/actualMSRV. Full default Stable754
and actualMSRV755 workspace gates pass; optional-host/source-bound checks remain
separate from those default gates. Source32afbdb2e344b0b5072667f9d7f03501a03fa67a82b725108cccbbfba95410b5,
lockae93ccf3b8087dc95030079a2817b3e478981aa35c5f709faf90fda628e90eb0.
Final local gates: native-feature warning-denied documentation756, actualMSRV
all-target build764/Clippy765 and all seven final service loaders766 pass.
Parent bilingual/docs/links760 and Change Record761, Framework documentation763
and generated archive758 pass. Adapter run762 passes168 of169 tests; the unchanged
clean Parent6461a5b7/recorded Framework1fdfcf41 combination fails before execution
because its old inventory binds paths removed by the Rust rewrite. The failure
is retained as a recorded-pin compatibility gap, with no test or pin change.
Delivery/current-head CI and published-pair host receipts are still pending.

The bounded role is haproxy-spoe-spop's response observer. Pure direct-engine
HTX, full CLI/default/config/worker compatibility, TLS/H2/H3/version/C-differential/
fault/fuzz/mutation/load/reload/multicore/hard-hang acceptance and all other original
migration work remain required. Strict capability stays zero/startup refused.
No C/Go reference, Parent Framework gitlink/revision pin or MRTS changes.

### Native direct HAProxy HTX checkpoint, 2026-12-23

The direct filter now runs P1-P4 on the original Core Runtime transaction through
modsecurity-rs. It uses selected-build generated ABI declarations for actual HTX
records, frontend endpoints, stream IDs and lifecycle callbacks. A safe self_cell/
Rc owner and expiring thread-local weak engine seed retain separate rulesets
across overlapping configuration/session lifetimes. Core retains decisions,
limits, original audit events and exactly-once P5/free ownership. No unchecked
Send/Sync or production Tokio runtime is introduced.

The native builder's explicit `--direct-engine` selects combined native features
and the protected SDK library/runpath; build reviews bind the SDK digest.
Off/Safe direct options and native rules load before readiness. Strict remains
refused against the unchanged zero-capability profile; actual nbthread1 is
required until the still-required worker architecture is implemented. Request
inspection streams bytes and makes no general pre-P2 withholding promise.

| Validation | Observed result |
| --- | --- |
| Direct real-host Stable844 / actual Rust1.90 MSRV845 | Each47 HTTP,47 original native transactions,235 independently recomputed Common events;11 config controls,2 controlled rule-startup refusals,37 bound inputs; complete unforced cleanup |
| Companion regression850 /851 on the new combined-feature host builds | Each45 HTTP,45 original transactions,220 original events; complete unforced cleanup |
| Combined native SDK/ABI832 /833 and strict Clippy835 /836 | Each20 tests pass,0 ignored; warnings denied |
| Complete Stable workspace842 | 748 pass:728 native,2 compile-fail docs,18 mock; build/docs/strict lint/final loaders and invalid-feature controls pass |
| Actual MSRV workspace843, all-target build847, final loaders848 | 730 native/doc tests pass,0 ignored; all seven final service artifacts select SDK3.0.19 |
| Client-only optional feature852 /853, actualMSRV856 |13 ABI tests and Stable strict Clippy pass; actualMSRV13 ABI tests pass |
| Framework archive839 |9333 retained definitions,736 sources;80 default selectors/100 unique default cases unchanged |

Direct fixtures exercise P1/P2/P3 deny, redirect, original P1 TX variables through
P3/P4, HEAD/204/304/100, Off/Safe, native request/response Reject, Safe late rule
Drop, parallel requests, real client reset/upstream close, recovery and active
response drain. Native limit/error causes remain distinct from ordinary rules.
Actual client prefix bytes precede controlled origin EOS. Original global Common
hashes, exact phases, original counters/typed causes, host actions and one P5
cleanup are independently checked against client/access-log observations.
The three bounded P2 fixtures record zero application dispatches; this is not a
general request-withholding guarantee.

Direct receipts: `haproxy-direct-native-j4wfg919` /
`haproxy-direct-native-s_fzkrwi`. Companion receipts:
`haproxy-native-0ws9lv6z` / `haproxy-native-njl2gztm`.
They bind Parent Rust source
`c0a7617a0251d11c7b010915fc7945d58eda145b61d212138c6c48da7fa4bba5`,
lock `6e9b649cf111fd40b46d5b95b0b5f8904b6dd208b33b0a2bc31cfcd902e54f5f`,
and Framework executable source
`2f98d4e7b2c4c5497d0dbca41f0d84828f9d7b597519803abe050a42afbd419c`.
Build reviews Stable837/MSRV838 have digests
`a926b8edcd49c6f78b443329de148c225453e15b3720894030e729f9c2ecd94a` /
`10293e2af1981c64373aec82e5a3655bf37fe8bf5ac679db13b89f204c0770b9`.
Actual selected hosts are HAProxy3.2.26 and unchanged libModSecurity3.0.19.

Failed intermediate component/fixture observations remain retained. Isolated
native tests now share an existing futures-aware cfg(test) guard for the one
process SDK instance; production scheduling is unchanged. The drain fixture
sends one actual active-response stop signal and awaits clean exit, retaining
zero-exit/group/P5 controls. Reader guides and ADR-005 are paired EN/DE.
All159 existing package versions/sources/checksums are preserved; the lock adds
only a direct edge to already-selected self_cell1.3.0.

This is bounded source qualification, separate from published-head pair/CI
verification. Complete direct profile/CLI/default/config/worker/protocol/version/
C-differential/fault/fuzz/mutation/load/reload/multicore/hard-hang acceptance,
recorded-pin compatibility and every other original migration goal remain
required. Framework is delivered independently; Parent gitlink/revision pins,
MRTS and reference source stay outside this checkpoint's changes.

Expanded on-demand adapter suite855:173 of174 tests pass; the one retained error is the clean recorded Parentfd6f17ed/Framework1fdf inventory compatibility gap before execution. Tests and pins are not weakened. Earlier849 extra fixture failures came from inconsistent declared/temp roots; consistent Framework-owned roots854/855 resolve them. ActualMSRV client-only strict Clippy857 also passes.

## Native patched-lighttpd checkpoint, 2026-12-23

Implement the actual opt-in ABI-2 Rust plugin against the selected unchanged
external lighttpd1.4.85 SDK. Generated SDK bindings supply the native descriptor,
configuration and typed request/body/response/abort/reset callbacks. No project
C plugin or C shim is built. Factor thread-owned Core runtime/session ownership
into shared native-engine HostRuntime/HostSession; the existing HAProxy direct
owner delegates to it. Configuration/session lifetimes remain Rc/self_cell and
non-Send/Sync. Existing dependency versions remain selected.

Streaming P2 requires the explicit pre-upstream gate. Core retains rules,
P1-P5, native limits, phase4 decisions, original events and cleanup. Borrowed
memory/file body slices are processed synchronously; file scratch is bounded.
Host calls occur outside Rust borrow guards. Final-response commitment excludes
previous and informational output. Complete HEAD/204/304 metadata establishes an
empty entity; an ordinary premature upstream EOF remains typed cancellation
without EOS. Actual Strict abort and Safe continuation follow the canonical
profile, with native Reject terminal under Safe.

The Parent builder verifies archive/approved patch/patched release bytes, exact
SDK configuration/host/hooks/library, Rust source/lock/compiler and copied module.
Its closed bootstrap-input list is separately hashed, explicitly not claimed
independently reproduced. Reusable Cargo caches are exclusively leased; reviewed
module copies stay immutable. This build review does not itself qualify HTTP.

Initial actual-host Framework989 Stable and990 actualRust1.90 each pass22 HTTP/
22 original native transactions/108 independently recomputed original events and
12 startup controls, libModSecurity3.0.19, with all six hosts draining SIGINT/exit0
and no forced process/thread cleanup. Receipts lighttpd-patched-native-t4969nni /
lighttpd-patched-native-itoj9dfu bind Rust source
f358fcf5fb52433e772071c4a0a2592fb85f06a4a52c761ca6946cb4afd453e4.
They cover early P1/P2/P3/P4 outcomes, same-owner TX state, redirect, HEAD/204/304/
100, actual-prefix late Safe/Strict, native limits, upstream truncation and
recovery. Stable985/MSRV986 component/doc tests pass; final strictClippy994/995
passes after a test-only initializer correction. Framework996 passes26 focused
negative guards. Final-source, published-pair and CI verification remain separate.

Retain all failed development observations: initial archive/patch/bootstrap
binding assumptions, receipt Path serialization, informational commitment, HEAD
completion and strict-lint rejection were corrected without weakening checks.
This checkpoint qualifies bounded single-process identity-encoded H1 only.
Full lighttpd version/protocol/configuration/reload/worker/multicore/encoding/
C-differential/fault/fuzz/mutation/load/hard-hang acceptance and all other original
migration goals stay REQUIRED. Framework delivery is independent; Parent pins,
MRTS and reference source stay unchanged. C findings remain local only.

Broader Stable998 exposed a test readiness race: a Unix socket path can exist
before listen completes. The Traefik MSE1 fixture now waits for the executable's
existing post-listen ready marker, without consuming its single connection.
All ten actual service tests1009 pass. Sandbox MSRV999 could not chown its own
fixtures to UID65534 (only UID0 is mapped); both unchanged ownership controls1010
pass outside that namespace. Full reruns1011/1012 remain separate. Expanded
Framework1002 passes183/184; the retained recorded1fdf contract references missing
all-connectors-no-crs.yml before execution. Parent bilingual/path/link1013 passes.

Whole-workspace Stable1011 and actualRust1.90 MSRV1012 each PASS752 tests
(734 native/doc,18 mock), zero ignored, all-target build, seven final native
SDK loaders, warning-denied docs/Clippy/fmt and invalid backend controls. Both
actual ownership tests execute successfully. Shared-owner HAProxy combined
SDK/ABI1005/1006 each passes20; final lighttpd/native-engine1007/1008 passes.
GitHub currently reports both existing Rust-targeted Draft PRs unmergeable;
publication, exact published-pair qualification and base-conflict resolution
remain separate. No merge is performed.

Final-source build reviews1015/1016 bind Rust16ef9cbbb9be6fd7633a64204afc18a8b77ff7fe0a04c39874943d2557c1e956.
Stable1017 passes22/22/108 with explicit original response-byte checks. MSRV1018
fails during host readiness because a just-created PID file is still empty;
its forced-cleanup failure is retained. The Framework fixture now waits for
PID publication within the unchanged eight-second deadline, then retains exact
executable/group/socket checks. Guards1021 pass28; archive1022 has9345 definitions/
737 sources. Server/Rust behavior is unchanged by that fixture correction.

Final corrected-source1023 Stable/1024 actualRust1.90 each PASS22 HTTP/22 original
TX/108 original events,12 startup controls and complete unforced cleanup. Receipts
lighttpd-patched-native-a5ugcxx0 / lighttpd-patched-native-azy0u69h bind Rust16ef9cbbb9be
and Framework executable112a7af8a617. Original response counters explicitly include
zero HEAD/204/304 and exact ordinary/late/truncated entity bytes. New HAProxy
combined-feature host builds1019/1020 bind the same Rust source; their actual-host
regression and current-head publication/CI remain separate.

Shared-owner actual HAProxy direct1025/1026 each PASS47/47/235; companion1027/1028
each PASS45/45/220, with complete unforced cleanup on the same Rust16ef/Framework112a
pair. Client-only1029/1030 each passes13 ABI cases. Full Framework lint1001 reaches
its report-owner check after successful preceding commands, then FAILS because
OUTPUT_ROOT selects evidence rather than the Framework report owner. Corrected
1033 repeats that command and every remaining unchanged lint-recipe command:
all PASS. The original aggregate remains FAIL; a clean aggregate/current-head CI
is separate. Final archive1031 and Framework documentation1032 PASS. No gate,
exception check, Source mapping or pin is weakened.

## Canonical composite ext_authz, 2026-12-23

The preceding native checkpoint is published on Parent84dc17af/Frameworkaa5121a2. Exact published-pair1042–1047 all PASS: six Stable/actualMSRV receipts total228 HTTP transactions and1126 original events. Independent verifier1049 rechecks all bound artifacts and original chains. Current-head Parent test-rust51364651099 and Framework test-common51364635211/full lint51364635080 all SUCCESS. No merge or protected pin change follows.

The Rust composite now selects canonical envoy-ext-authz and Core CompanionRegistry. One native owner keeps original P1/P2 transactions, transfers them once to original-context P3/P4 observers, and retains transport admission until native cleanup. Internal canonical identity stays distinct from the configured public transaction ID. Core pending/total/TTL controls and original lifetime bound pending/claimed state; idle active leases expire without another message. Typed local failures retain their cause. Internal transfer confirmation asserts no socket delivery or HTTP host action. All native calls still pass through modsecurity-rs; no unchecked Send/Sync, native handle over IPC or dependency-version change is added.

Stable1078/actualRust1.90 MSRV1079 each PASS43 component tests, including19 executable/native SDK cases. New controls cover single claim, capacity ownership, invalid metadata, pending/claimed expiry and recovery, observer EOF and local idle timeout. Strict Clippy1074/1075 passes before the final two test-only additions; final complete checks remain separate. Earlier canonical/public-ID mismatch, fixture compile and invalid-unit/field assumptions remain retained as failed development runs, without relaxed checks. Framework1076 passes21 evidence/configuration guards. Actual selected Envoy1.40.2/libModSecurity3.0.19 composite1080/1081 each PASS17 HTTP/16 original transactions/69 original events. The additional host413 has no invented native transaction. Direct ext_proc1082/1083 each PASS15/15/64. Independent verifier1089 rechecks all four source/artifact/input/event/host/origin closures, total64 HTTP/62 original TX/266 original events, with empty origin errors and complete unforced cleanup. Rust source a4a97e088e92cd1b42ab374dbea375a247fd2e6c946e486e1b7608d8c715f784 and Framework executable78871acee0f31ea092568f40ac491bb74a7cd8e2ad6b04a0015c9c6f8386be7e bind both actual toolchains. Archive1087 passes9350 definitions/737 sources; active inventory remains byte-identical80 selectors/100 cases. Complete workspace1085/1086 each PASS758 tests (740 native/docs,18 mock), zero ignored, all-target build/seven final native loaders, warning-denied docs/Clippy/fmt and backend-refusal controls; audit1093 confirms totals. Parent bilingual/link1091 PASS. Framework1090 passes190/191; its only retained error is the recorded1fdf missing all-connectors-no-crs.yml contract before execution. Full lint1088 retains two timing failures during concurrent builds (one120s child deadline and one1s linearity check). Both unchanged controls1092 PASS after the builds ended; serial aggregate1094 retains a1.0394s versus1.0s wall-clock failure at canonical pin sync, although the same control passed earlier in that invocation. The unchanged complete target1105 passes29 tests; all18 remaining unchanged recipe commands1106 PASS, including complete documentation, contracts, catalogs and diff checks. Aggregate1094 remains FAIL, independently of those results and future current-head CI. No timeout, check, source map or pin is relaxed. Full HTTP variant/standalone unification, native dynamic-module investigation, complete protocol/version/C-differential/fault/fuzz/mutation/load/worker/multicore/hard-hang acceptance and all remaining original migration goals remain REQUIRED.

Additional state-continuity fixture1098–1101 sets native TX:rust_original_context during P1 and chains the existing native P3/P4 interventions to that retained value. Both actual toolchains keep all original composite17/16/69 and direct15/15/64 outcomes, with original assertion sets unchanged. Independent verifier1102 rechecks source/artifact/input/chain/host/origin closure, the separately bound fixture driver and actual generated rule predicates, with empty origin errors and complete unforced cleanup. This is native SDK state evidence across the handoff, additional to public event-ID continuity; no product Rust/Framework executable source changed. Incorporating this additional fixture into maintained default on-demand/CI selection remains part of full-profile acceptance.

### Canonical standalone Envoy application, 2026-12-23

The standalone envoy-ext-authz executable delegates to the same native application
as engvoyext_proc, removing the separate Rust-only prototype engine. Its request
and response services use the canonical profile, native owner and Core registry.
The binary name/port50051 and omitted-only demo-rule compatibility remain; the
prototype wildcard default becomes canonical loopback. Empty/ambiguous operator
inputs and direct-mode selection fail before readiness. Existing engvoy defaults
and limits remain. Native SDK rpath metadata is forwarded through the application
library to the thin final consumer, with no dummy/direct SDK dependency. Cargo
changes one local edge; all159 package version/source/checksum identities remain.

Changed-package Stable1159/actualMSRV1160 each PASS51 tests,0ignored, including
eight new real CLI/startup checks and19 existing executable/native SDK tests.
Strict changed-package Clippy1162/1163 both PASS; fmt1154 PASS. The initial locked
builds1156/1157 refused the not-yet-updated local dependency edge. Offline full
metadata1158 updated only that edge, then refused an uncached serde source during
all-target introspection; an independent TOML audit confirms unchanged identities,
and locked native builds1159/1160 pass. These invocation failures are retained.
Complete workspace1164 Stable/1165 actualRust1.90 each PASS766 tests
(748 workspace tests including doctests,18 mocks), zero ignored, all-target
build/seven final ELF/selected-SDK loaders, warning-denied docs/Clippy/fmt and
both expected invalid-backend refusals. Real Envoy1.40.2/libModSecurity3.0.19
standalone1169/1170 each PASS17 HTTP/16 original TX/69 original events in six
configurations. The same ten original YAML cases1171/1174 each PASS10/10/32
with unchanged IDs, rules, inputs, expectations and original audit assertions.
Existing-entry direct1173/1177 each PASS15/15/64 and composite1178/1175 each
PASS17/16/69, completing all three startup modes on both actual compilers.

Independent1179 rechecks all eight source/artifact/input/native/host/origin/
client/cleanup closures:118 HTTP executions/114 original native transactions/
468 original events. Original case bindings, audit and client-body hashes stay
unchanged; no forced shutdown or origin error occurs. This qualifies auxiliary
Rust source33706d9a5da47aec997e3cc848cc67c24598b1a5a2b26fc2c905da72a9a182eb
and Framework executablebf646560d31c84d05ae9dba391f1f7132b22580ccc65e2241c9ad3366fee3851.
It is separate from exact published-pair execution and current-head CI.
The Framework adds explicit service-entry selection with preserved defaults;
Parent pins/MRTS/C/C++/Go references remain unchanged. Separate HTTP authorization,
experimental dynamic modules and every remaining full migration criterion remain
required; shared startup is not full profile or worker/multicore qualification.

### Private HTTP authorization, 2026-12-23

Explicit HTTP authorization shares the canonical native owner/registry and
mandatory gRPC response observer with both public Rust programs. It uses an
owned canonical0700 directory/0600 Unix socket, actual Linux kernel UID/GID
self-probe and per-connection checks, bounded parsing/admission/deadlines and
graceful draining. Fixed operator formatters supply endpoints/protocol/TLS and
original Content-Length presence; reserved context/association headers do not
reach native request rules, client or origin. HTTP exact string-version metadata
and existing gRPC numeric-version validation remain separate operator choices.
An owned zeroizing handoff stays live through the complete HTTP write; partial
write/cancellation releases an unclaimed original context, while an already
claimed observer retains it. No SDK handle crosses threads and no local write
is represented as physical delivery. SDK calls still use modsecurity-rs only.

Native500–504 denials use a403 authorization envelope with private terminal
metadata. The mandatory observer restores the allowed native status only with
exact version/no lease and actual403/ext_authz_denied host attributes, preserving
the original body/header bytes. Protocol/mapping errors before native admission
use503 operational replies; parser causes400/408/413 remain separately tested.
The complete33-byte host buffer and existing RPC deadlines remain unchanged.

Initial component1218/1219 PASS59 per compiler. Actual standalone CLI1233/1234
PASS9 each, covering invalid configuration, absent/unsafe/existing socket paths,
no gRPC Check in HTTP mode, malformed/oversized/incomplete/timed-out requests
with zero native transactions and graceful partial-connection shutdown/removal.
Extended components1240/1241 PASS72 each, strict Clippy1243/1244 both PASS.
Framework1242 PASS49; archive1252 retains9378 definitions/738 sources and unchanged
80 default selectors/100 cases. These archive definitions are not runtime passes.

Initial independent1231 rechecks four HTTP/original-YAML closures54 HTTP/52
native TX/202 original events. Rustc5480ed339faf6d0902241146c4c94cd86b809083524b150a3ee46c4a00e4716
and Frameworkafd54a06653819d79e0a2988f510f764192fd1f4d4b0098120ad64c30fd94fd9
identify the retained initial source snapshot. Earlier1224/1225 correctly remain
FAIL: all ten original assertions passed, but the catalogue's post-exit helper
omitted the HTTP evidence mode. The corrected call and an actual origin-evidence
mutation regression pass1226 without weakening original YAML or assertions.

Extended actual Envoy1.40.2/libModSecurity3.0.19 runs1248/1249 standalone and
1253/1254 existing entry each PASS24 HTTP/23 original TX/84 original events on
Stable1.100.1 and actualRust1.90. Seven configurations include nativeP1 statuses
500–504, P2-503, P1 redirect307, exact original denial bytes and host causes,
no origin admission for blocked requests and complete unforced cleanup.
Rust150dd6f7bb603bb86226a0af701cc137bbfdfe4b9fa6e6ccfcb37edbd5c744f8 and
Frameworkc8907df934ff44ff5627547c334ea309412cad9a765326179448ada99387f1b5
identify that v2 source; these targets remain retained. Original-catalogue1251
MSRV PASS10/10/32. Stable1250 remains FAIL: original native rule1200/403 and normal
cleanup occurred, while the client/host observed503/ext_authz_error during large
concurrent builds. The exact I/O/timeout cause is not conclusively measured.
An unchanged isolated repeat remains required; no deadline/expectation is relaxed.

Full-workspace1246/1247 are ABORTED143 because an incorrect launcher OUTPUT_ROOT
made both compilers share cargo directories. They are not qualification. Only
verified task process trees were stopped;252 runtime receipts referenced none
of the discarded reproducible shared cache. Logs and qualified artifacts remain.
Corrected1257/1258 use distinct output/cargo/mock/temp roots. Before restart,
HTTP success also stopped making an unused plain protobuf lease copy; the
actual native partial-write test now checks that omission. Final sources require
fresh host targets/regressions and full checks, separate publication and CI.
Full profile/protocol/version/streaming/header/fault/fuzz/mutation/load/worker/
multicore/hard-hang acceptance, dynamic modules and the full migration remain open.
C/C++/Go references, Parent Framework gitlink/pins and MRTS remain unchanged.

Final source qualification1282 PASS: all20 Envoy runs,294 HTTP executions,
286 original native transactions and1060 independently verified original events.
Five entry/transport variants each run on Stable1.100.1 and actualRust1.90:
direct gRPC, composite gRPC through both public programs, and private HTTP
through both programs. Each variant also executes the same ten unchanged YAML
definitions:100 catalogue executions,10 unique definitions. HTTP native runs
remain24/23/84 each; original gRPC direct15/15/64 and composite17/16/69 stay
unchanged. Exact source/input/artifact/live-mapping/SDK/native-hash/host/origin/
client/audit closures and complete unforced cleanup pass. The isolated final
Stable catalogue1264 also passes original expectations and unchanged200ms
deadlines. Earlier1250 remains a failure with its unmeasured I/O cause.

Final Rust280517549d347062094456b1691f2e28909cac27321b1a19ac01a399ba72f6a0
and Frameworkc8907df934ff44ff5627547c334ea309412cad9a765326179448ada99387f1b5
identify this auxiliary qualification. The complete272-file source snapshot
and all three generations of host artifacts are retained. Correct full
workspace1257/1258 each PASS787 (769 workspace/doctests,18 mocks), zero ignored,
seven final selected-SDK loaders, all targets and strict docs/Clippy/fmt plus
both invalid-backend reasons. Parent docs1260, Framework docs1259 and generated
archive1261 PASS. Scoped review finds21 Parent/9 Framework files, byte-identical
Cargo.lock and all159 package identities, no C/C++/Go changes and unchanged pins.

Local canonical Framework make lint is BLOCKED by automatic approval: its
existing read-only report checker requires OUTPUT_ROOT equal the source owner,
which the approval review prohibits. This command did not execute; no indirect
retry or validation change follows. Safe external-output aggregate1283 runs the
unchanged executable checks separately; no complete PASS is claimed in advance.
Separate delivery, new exact-head CI and published-pair execution are additional
steps. Overall full-profile acceptance stays0/10; all remaining migration
requirements and reference-retirement conditions remain open.


## Published HTTP product pair and Envoy SDK review, 2026-12-23

Normal scoped commits/pushes1286–1289 published all HTTP work on Parent
2d4489f585c7bb8f515b62eacb10cba8aa3dd58b and Framework
f4faafaecd294fdf37e20f1904a06ce740d705ac in Draft PR #580/#307, target rust.
Exact-head Parent test-rust 51454976493 (both compilers), Framework
lint 51454898883 and test-common 51454898951 all completed SUCCESS.

Fresh exact-pair lanes1293–1312 all PASS; independent 1313 confirms 294 HTTP/
286 original native transactions/1060 original events across five entry/transport
variants on Stable 1.100.1 and actual Rust 1.90. The same ten original YAML
definitions execute 100 times, not 100 unique definitions. Inputs, IDs, rules,
expectations, native/host/origin/client bodies/audits, source/SDK/live mappings,
artifact hashes and all unforced cleanup are verified. No complete catalogue,
H2/H3, load, native-worker/multicore or hard-hang acceptance is inferred.
1290 confirms published Rust source is byte-identical to the qualified auxiliary;
its different aggregate hash reflects an older Git base still listing removed
engine.rs. Qualified source snapshots/artifacts and earlier failures remain.

Safe external Framework aggregate1283 passes 771 tests / 19 groups, then exits 2
because its unchanged report reader rejects external OUTPUT_ROOT. It is not
an aggregate PASS. Automatic approval still blocks the canonical source-owner
path; that denied action did not execute and was not retried indirectly.
The same published Framework's unmodified remote lint CI is separately SUCCESS.
No report path contract, assertion, timeout, workflow or security control changed.

The paired ADR005/006 now distinguish all 14 requested Envoy candidates by exact
version, declared MSRV/license, API role, direct/build declarations, maintenance
and actual call-site disposition. All archives are checksum verified. Missing
license text/unavailable metadata and unbuilt comparison candidates remain
explicit, not approved by inference. The14exact-version OSV query returned no
indexed IDs; it is not their transitive-graph/security certification. Selected
envoy-types 0.8.0 stays; no product dependency or lock identity changes.

The official envoy-proxy-dynamic-modules-rust-sdk 0.1.0 at matching Envoy 1.40.2
commit b2d89e0ae53916f28770771fbdd49c5c99c5c5a2 has37 Git-blob verified source/
license/symlink entries and the actual host's ABI. Unchanged default-feature
library checks 1318/1319 pass with actual Rust 1.100.1/1.90.0, warnings denied,
separate targets and private lock
9ddd21ed8d06d7554321dac5e237d9384d460d210afa3979bf56670e86d85a06.
The 37-package graph's fresh RustSec 1320 denies warnings/no ignores and passes;
graph/source/lock review 1321 passes. This is compilation and recorded metadata,
not dlopen/registration/callback/native-WAF/full-license/production acceptance.
The native experiment remains restricted to trusted controlled traffic;
external gRPC production targets remain required. Host/thread/buffer/re-entry/
owner/queue/deadline/hard-hang requirements remain open.

This documentation checkpoint changes only eight existing paired ADR/handoff/
Change Record files. Product Rust/manifests/Cargo.lock/all 159 package identities,
C/C++/Go, protected Framework gitlink/pins and MRTS stay unchanged. Both maintained
PR descriptions preserve all 10profile details, completed bounded proofs and
remaining criteria; current-head CI and runtime-qualified product pair are
recorded separately. Overall full-profile acceptance stays 0/10. This note
does not authorize merge/master or reference retirement.

Documentation validation1322 PASS: unchanged repository-native make check-bilingual-docs check-doc-links, including repository-path references; git diff --check PASS. This docs-only change reuses the separately bound product proofs above and does not claim another execution of the787test workspace or20host lanes.


## Additional official Envoy native SDK investigation, 2026-12-23

The additional native SDK investigation is now independently verified: unchanged official response_mutation Rust builds/exports pass 1330/1331, current no-ignore/warnings-denied 33-package audit 1332 passes, actual Envoy1333/1334 each passes 8 HTTP / 3startuprefusals and independent 1335 confirms 16 HTTP / 6refusals with exact source/SDK/compiler/artifact/live mappings, original client/origin/access bytes and full unforced cleanup. Original Rust SHA 001d0645be8f0099af5ec2cf10777238fc3bc267f7900bf64c4c5a0a1f3d82f4 stays unchanged. Its downloaded manifest's726d7acb73934085cbbccc83ea47fdd78b583d7e SDK is explicitly replaced only in a separate task build adapter with selected b2d89e0ae53916f28770771fbdd49c5c99c5c5a2. Adapter lock 59a4e07aad3aff0365f7dbe86d919f60ced0602cb55a241de523bdbb56b6d52a is separate from the SDK's 37-package and product 159-package locks.

This is a trusted controlled loopback HTTP/1 SDK example, zero native WAF transactions and no libModSecurity mapping. Only actual response-header/body callbacks are observed; no original Core P1-P5, native WAF, hard-hang, multicore, TLS/H2/H3 or production claim. Original user wording requires an additional native-module investigation; do not silently make a complete native WAF implementation a new mandatory blocker. That would be optional further work under its own contract. Keep external gRPC production targets. The required next product work is shared native workers/broker/multicore/hard-hang and remaining existing-profile acceptance, full applicable legacy catalogue/C-differential/configuration/protocol/version/fault/fuzz/mutation/load/retirement. Full acceptance remains 0/10.

| Compiler | Module SHA256 | HTTP | Startup refusals | Native WAF TX |
| --- | --- | --- | --- | --- |
| 1.100.1 | fb7e1d67b6a00e68936678bbc603eec650eb699e2c0b2e373ff27dbd51e92714 | 8 | 3 | 0 |
| 1.90.0 | 0b923aa6f88854347b7e081a003e664c74850566825eb478f154e8ccac75fcd1 | 8 | 3 | 0 |

The original user request was reconciled verbatim: investigate an additional native module, evaluate 14 candidates, prefer the matching official SDK, preserve external gRPC and experimental trust limits. This investigation satisfies that bounded requirement; full native WAF implementation is not silently added to mandatory scope. Eight paired existing documentation files record this result; product Rust/manifests/Cargo.lock/159 identities, Framework/pins/MRTS and reference code remain unchanged. Current product/documentation checkpoint 2e506b41 CI 51464073281 is SUCCESS on both compilers; the new documentation commit has its own later CI. Canonical local Framework lint remains automatic-approval BLOCKED, safe external1283 remains FAIL at report-owner path after 771 tests / 19 groups; same Framework head remote CI SUCCESS stays separate.

## Direct Envoy native process-worker checkpoint, 2026-12-24

[ADR-007](../../../docs/decisions/ADR-007-parallel-processing.md) documents the explicit direct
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

[ADR-006](../../../docs/decisions/ADR-006-rust-library-selection.md) records all nine concurrency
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

### Observed worker startup-log corruption, 2026-12-24

Framework candidatec21599f2 passes69 Envoy guards and all seven CI-selected
component modules. Against Parent24254ef2, actualStable1395/MSRV1396 each pass
15 HTTP/15 nativeTX/64 original events; MSRV1401 passes the same ten unchanged
original YAML cases. Stable1399 remains FAIL after seven cases, before the
eighth host starts: stderr formatting from two child processes interleaves
inside the required loaded-version token. Both selected3.0.19 values remain
visible in the original log; no version or artifact check is relaxed.

The Parent repair changes only `modsecurity-connectors/engvoyext_proc/src/application.rs`: materialize
a newline-terminated record, then give its complete buffer to the writer.
Level/target/message and fatal write-error behavior remain. A writer-boundary
regression rejects fragmented formatting. This is not a cross-process lock or
an atomicity guarantee for arbitrary oversized records; observed startup
records are short. Native ownership, SDK/RwLock, protocol, limits and original
event-chain semantics stay unchanged.

Repair sourcebc36454fd99b672bbff4235f0ceb1f1f2964c124f21675372f260c3151a8ca45
is retained as209-file snapshote93cc789bd5e2137d20fb0e4dbc007d77aac39fb2ab876d136eadc1df3531307,
with unchanged Cargo.lock/160 selected package identities. Earlier source/ELF/
receipts stay immutable. Full Stable1404/actualMSRV1409 each PASS805 (787 native/
doctests+18 mocks), zero ignored, all-target build/seven selected SDK loaders,
warning-denied rustdoc/Clippy/fmt and both invalid-backend reasons. Actual candidate
host/catalogue1411–1414 and independent1415 PASS50 HTTP/50 nativeTX/192 original
events with60 configured children/38 actually executing native transactions.
Four multi-case native scenarios per compiler use both workers; each original
single-case catalogue scenario can use one. Ten unchanged definitions execute20
times across both compilers. Source/ELF/SDK/kernel/original-event/client/host/
origin/audit and complete unforced cleanup all pass. Normal separate delivery,
new-head CI and published-pair execution remain required; no CPU/resource/full
profile qualification follows. Earlier804-test results retain their own source.

The existing paired handoff records current progress; no new report is added.
Both maintained Rust-target Draft PR bodies were updated/read back exactly.
Framework1398's broad236/239 remains non-PASS: two missing external RUNNER_TEMP
settings pass unchanged targeted1402; one recorded-pin lookup still requires
a missing old Parent workflow. That separate integration contract stays open.
Full original profile/CPU/resources/hard-hang/reference retirement remains0/10.

### Measured worker limits and Traefik SDK path, 2026-12-24

The published worker baseline Parenta7bef1f6/Framework61c86424 passes exact-head
ParentCI51498605445 on Stable/MSRV and Framework test-common51499949956/
lint51499950021. Actual published-pair1432–1435 and independent1436 pass50 HTTP/
50 nativeTX/192 original events,60 configured children/38 executing native
transactions, including20 executions of ten unchanged original YAML definitions.
Earlier test-common51498307101/1424 failures remain documented; the standalone
test context fix preserves the original rejection and no-execution assertions.

Private source/artifact-bound measurements1444–1455 use512 ordinary no-match
rules,32KiB requests,8 clients/8 Envoy threads, aggregate active-stream limit8,
debug builds and a new TLS connection per request. Each successful row has
three200-request repetitions. Independent checks retain original event chains,
actual owner PID/TID/birth/CPU ticks, physical client bytes/framing/timings,
host/origin closure and complete normal cleanup. These measurements give the
following medians; CPU is native owner average cores, RSS/PSS is the peak of sampled sums
across worker/frontend/Envoy processes in decimal MB.

| Compiler | Workers | Result | Requests/s | p50/p95/p99 ms | Native CPU | RSS/PSS MB |
| --- | ---: | --- | ---: | --- | ---: | --- |
| Stable1.100.1 | 1 | 600/600 PASS | 64.97 | 120.0/173.6/202.2 | 0.74 | 132.1/103.5 |
| Stable1.100.1 | 2 | 600/600 PASS | 70.41 | 108.5/170.7/187.7 | 0.90 | 159.3/108.7 |
| Stable1.100.1 | 4 | 600/600 PASS | 61.41 | 126.1/188.8/202.9 | 0.94 | 213.1/118.3 |
| Stable1.100.1 | 8 | 600/600 PASS | 59.80 | 123.2/213.0/278.1 | 1.04 | 321.4/137.8 |
| Rust1.90.0 | 1 | FAIL, later400 not run | – | – | – | – |
| Rust1.90.0 | 2 | 600/600 PASS | 70.38 | 109.3/173.4/193.0 | 0.87 | 159.2/109.3 |
| Rust1.90.0 | 4 | 600/600 PASS | 64.28 | 117.7/181.8/207.5 | 0.86 | 212.6/118.4 |
| Rust1.90.0 | 8 | 600/600 PASS | 75.48 | 97.5/179.7/198.5 | 1.05 | 320.7/137.5 |

The seven passing rows total4200 HTTP/nativeTX and21000 original events. The
failed MSRV one-worker row's first200 requests produce191 HTTP200, seven host
per-message timeout504 and two gRPC admission500; remaining repetitions do not
run. This supplies no valid MSRV one-worker baseline or speedup factor. Stable
eight-worker throughput spans39.40–71.49 requests/s; no general multicore
scaling or statistical significance is claimed. RSS includes shared mappings;
PSS is separate and neither bounds native heap/audit/collection use. All earlier
pilot failures and private verifier1453's missing final field on FAIL remain
retained;1454 classifies that failure separately without changing PASS checks.

Current Traefik3.8.3, its actual executable and SDK/WASI candidate sources were
reviewed from official releases/registries. ADR005/006 record selected versions,
licenses, declared/undeclared MSRVs, exact archive checksums, actual ABI and
buffering limits. Preview2 wasi is not substituted for Preview1. Parent product
Rust remainsbc36454f; Cargo.lock/160 selected package identities stay unchanged.
The new Framework-owned Rust fixture adds only the reviewed registry guest SDK
to its separate15-package registry graph; engine access stays modsecurity-rs.

Framework strictClippy1481/1482, focused25 guards1485 and standalone eight-module
130-guard selection1486 pass. Actual Traefik1487/1488 plus independent compiled
Wasm ABI1491/host1492 pass40 HTTP/64 outbound callback attempts/16 intended
peer-error502 controls across Unix/TCP and buffered/unbuffered response modes.
Private original1474–1476 has its separate source/artifacts and same bounded
counts. Both investigations have zero native WAF transactions/events. The new
Framework parser regression rejects physically short Content-Length messages,
while retaining legitimate chunked completion. All request fixture threads,
kernel peer/TCP FD identity, before/after source/input hashes, first-prefix
barriers, fixed500ms guest deadlines and unforced host cleanup are checked.

Unbuffered mode deliberately reads no response body. The source contract and
actual buffered observation require complete-response buffering before that
body-reading callback. Native MSE1 semantics, a real Rust replacement for the
Go middleware/response observer, P3/P4/late actions and physical native lifecycle
completion still need implementation and matching real-host/old-case evidence.
The Framework Change Record records its separate native-worker regression and
retained nonpasses. This Parent increment changes existing EN/DE ADRs, handoff
and this CR pair only. No C finding, gitlink/revision pin, MRTS, reference
retirement or full-profile acceptance is published by this increment;0/10 remain.

### Current stock NGINX native matrix, 2026-12-24

Fresh official download/release metadata identifies Mainline 1.31.11 and Stable
1.30.9, both published on December 9. Separate stock-host builds1515/1516 match
official asset size/SHA256 and retain all519/504 original source files unchanged.
Only generated Makefiles supplement those files; builds use external directories,
eight detected CPUs, compat/SSL/H2/thread flags and no installation or host patch.
The paired module/version-upgrade documentation records exact archive identities.
All existing version tuples, vendored fallback and protected pins remain intact.

Four fresh compiler/ABI targets pass strict Clippy1517/1518/1520/1522 and the
three existing module unit definitions per combination1519/1521/1523/1524:
12 executions, zero ignored. Actual compiler records1525/1526 and each loaded
module's ELF producer agree with Rust 1.90.0/Stable 1.100.1. Parent Rustbc36454f,
all209 Rust/Cargo files, Cargo.lock/160 selected packages and Framework runtime
b9e1cd70 remain unchanged. The earlier full805-test workspaces retain their
own source/artifacts; this increment changes documentation only.

Actual current-host lanes1527–1530 on exact published6272f71b/81c5dce5 each PASS
27 HTTP/26 native transactions/123 original events. Independent1531 PASS totals
108 HTTP/104 native transactions/492 events and16 observed initial/reloaded
non-root workers, all represented in trusted original transaction IDs. Checks
retain actual module/SDK3.0.19 mappings, ABI/header/configuration/rule hashes,
fresh same-launcher root-master/UID-GID65534 read/write/denial preflight, P1/P2/
P3/P4/default/Off/Safe/Strict, keepalive, split file-backed body, internal redirect,
12 parallel requests, worker replacement and complete normal cleanup. All four
native modules and both stock hosts/source/build trees remain immutable evidence.

Client body bytes are compared live by the frozen runner. These original
receipts retain length/status/truncation rather than raw bodies or body hashes;
independent review rechecks the stored observations and cannot re-read raw
client bytes. Strict client truncation is observed, while its separate transport
abort/reset event remains unobserved. SSL/H2 build flags do not prove H2/H3.
Full C parity, configuration/protocol/version/fault/fuzz/mutation/soak/resource
and profile acceptance remain required; no reference is retired. All earlier
failed/blocked runs remain retained. New documentation-head CI/publication is
tracked separately from this exact historical runtime pair; full acceptance0/10.

### Native NGINX TLS HTTP/2 checkpoint, 2026-12-24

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

### Parallel worker-fixture identity, 2026-12-24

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

### Direct command execution requested on 2026-12-27

The user removed the command-output proxy from the project and active agent
configuration. Native builder commands and maintained examples now invoke Git,
Cargo and other tools directly. Existing argument vectors, working directories,
isolated environments, source bindings, cache leases and nonzero error handling
remain in force. The project hook and mandatory-proxy policy checks are removed;
independent authentication and security controls remain owned by their policies.

Both native builders passed six real subprocess controls for literal arguments,
working directory, selected environment, exit code 7 and Git-derived Rust-source
bindings after the same controls failed for the missing proxy. The 22 inheritance
updater tests and Parent structure validation also pass. This is build-helper and
control-plane verification; no new native host qualification is claimed. Existing
host receipts retain their original source, commands and scope. The four Common
Rust work-in-progress files remain unchanged for the next migration milestone.

### Synchronize both Rust branches on 2026-12-27

The requested integration uses fresh Parent `rust` at `4348834dbeb4deaf400981abe203be2010ee5fdd`
and Framework `rust` at `42f34b33aeec5751ebc6829edf23996f11f3d23f`.
Published task history is retained through ordinary merges. The Parent inherits
the Framework gitlink and matching workflow/lock references from this Parent
base; its dependent PR introduces no additional Framework revision. MRTS remains
`488e75388d917615feecab91650c3278b9c78b1e`.

The merged interpreter pin is Python3.15.3, the reference Go pin is1.27.5, and
the native Rust CI SDK stays libModSecurity3.0.19. The version-lock reader accepts
exactly the historical four-key shape or the five-key shape with a strictly
validated Go version, preserving that field through projection. Maintenance
targets now match the current Rust workflow surface: four retained component
data contracts, the project lock and lint. Trusted-base reconstruction, exact
Git identities, isolated tokenless validation and file/mode restrictions remain
enforced. Retired C compiler/document generation does not acquire replacement
write authority. Six pre-existing missing license headers are corrected without
changing program statements.

Actual Python3.15.3 checks pass245 focused Framework guards,85 maintenance/parser
controls and24 extracted publisher admission cases; these are separate scopes.
Parent structure, inherited-policy identities and SPDX checks also pass.
The merged active Framework selection is77 executions/100 cases under the
unchanged80/100 cap. Earlier80/100 receipts describe their earlier selection.
Common Rust WIP is preserved byte-for-byte in an external task snapshot.

Incoming reference changes to request hold and release behavior require their
own Rust parity evidence. Exact committed-head CI, the clean Rust combination
contract and actual host/namespace acceptance remain separate checks. Earlier
806-test/compiler and native host receipts retain their original source
identities; this merge does not requalify them. Full profile acceptance remains0/10.

### Restore the existing generated-report archive indexes

The Rust migration had removed the paired historical generated-report indexes
that already exist on its current rust base. Both files under reports/testing
are restored byte-for-byte from4348834d and point to immutable archive0c8252d.
No generated runtime report is introduced. The unchanged real governance checker
passes its existing archived-output contract on disk; a missing companion index
or a present generated tree still prevents that contract. Full CI remains
separately blocked by the old C-source inventory admission until the Framework
receives the actual Rust product contract. This is report-layout verification,
not a runtime or full-profile qualification.

### Moving Stable Clippy compatibility on 2026-12-27

The original a88b5e03 hosted Stable jobs failed only in the final strict Clippy
step after native builds, workspace tests and warning-denied documentation.
Hosted Stable advanced to Rust1.101.0; its new lint requires ResponseHandle to
provide FromStr alongside its existing TryFrom<&str>. An additive FromStr
implementation delegates to the unchanged validation path. Existing transport
callers, error values and secret-redacting Debug behavior are preserved.

A focused pre-fix compilation reproduces missing FromStr (E0277). The corrected
parity test and all547 Core tests pass on the installed actual Stable1.100.1,
as do workspace format and strict all-target Clippy; the focused actual Rust1.90
MSRV test also passes. Original hosted logs remain retained privately. The next
normal push supplies the actual Clippy1.101 result; older compiler evidence is
not relabelled as that result. Cargo.lock, SDK3.0.19 and dependency identities
remain unchanged. This API compatibility repair does not close full profiles.

### Traefik test pinning with moving Stable Clippy

The next published Parent head, `71db408eb95061eb7b41a5acdb96853cd78fe67d`,
passes both hosted Rust 1.90 test jobs. Its pull-request run `52123492210`
(Stable job `161173540793`) and push run `52123486960` (Stable job
`161173524724`) fail in strict Clippy 1.101.0 after the workspace tests:
`unnecessary_box_pin` identifies two local futures in Traefik's pool tests.
The original job logs are retained privately. The separate report-governance
and security-workflow jobs remain blocked at the legacy inventory admission.

Only the two reported test locals now use stack `std::pin::pin!`; the third
boxed future, whose explicit drop releases its borrow before another pool
operation, remains boxed. Assertions, cancellation and ownership behavior are
unchanged. Existing Traefik library tests pass 21/21 on installed Stable
1.100.1; the two pool tests pass on actual Rust 1.90.0. Workspace formatting
and strict all-target Clippy pass on installed Stable 1.100.1. A fresh hosted
Stable 1.101.0 run is still required; these local checks do not claim that
result or any new host/profile acceptance. Cargo.lock and SDK 3.0.19 are
unchanged.

### Workflow-owned Sonar and useful Rust CI on 2026-12-27

The user permits `sonar-project.properties` and retires repository-owned
Sonar-Secrets prerequisites and standalone Sonar helpers. Parent now has a
Rust-only Sonar workflow using the reviewed official Action `v8.5.1` at
`70bad232163b09d998ea0707ee80c0ec80798c16`, scanner `8.5.0.16571`, fixed Parent
project/organization/Cloud host, signature verification, same-repository token
boundary and terminal Quality Gate wait of 600 seconds. Its seven-key properties
contract admits every tracked Rust file (196 in this source checkpoint). It
runs no Cargo/native build and imports no invented Clippy or coverage report.
Strict Clippy remains in the existing workspace gate. Ordinary credential
hygiene and independent security checks remain enforced.

The new `test-rust-framework-contract.yml` checks the inherited Framework
commit's standard Rust source/API/catalog admission and the two original Common
IDs without executing cases. It has read-only permissions, a 15-minute bound,
no development override, no MRTS fetch and no pin writes. The inherited
42f34b33 dependency lacks the required API and deliberately remains blocked
until separate submodule integration. OSV, Gitleaks and Actions/Rust CodeQL PR
filters now include `rust` alongside `master`. The official Sonar lock record,
paired guide table and exact publisher allowlist cover both new workflows;
unrelated action pins are unchanged.

Focused Parent controls pass 5/5 after the missing-workflow baseline, and the
actual inline properties parser passes 13 boundary controls. Five additional
source-contract tests fail on the immutable published 341b150f baseline and pass
on the working sources; those comparisons were recorded after the source draft,
without a retrospective test-first claim. Actionlint 1.7.12 with ShellCheck 0.11.0
and canonical offline Zizmor 1.33.1 pass all 14 Parent workflows. Repository-local
policy cleanup passes 28 controls and both checkout structure checks; no local
scanner, global setting, credential or MRTS write is used. Documentation
corrections remove unsupported coverage and Go-tool entrypoints and describe
the actual Rust/Actions CodeQL source. EN/DE guides and this existing record
are updated together.

The candidate product contract adds exactly the two workflows and properties:
Parent membership 284→287; the separately owned Framework drops its obsolete
Sonar diagnostics binding 99→98. The Rust selection remains six core definitions plus one overflow specialist. Official digest/archive verification and new-head hosted CI remain
separate integration checks. Verification of the Framework helper retirement
and shared-contract remapping is still in progress at this Parent checkpoint.
No native preparation build, live Cloud scan,
subscription/main-branch configuration or terminal Quality Gate was verified
locally for this change. Qualified Common runtime still belongs only to
Parent 341b150f/Framework 73d17cfd, development mode, six cases/36 stages and zero
native WAF events/transactions. Full profile acceptance remains 0/10. The
Framework gitlink/revision pins, MRTS and private local C findings are unchanged;
this checkpoint grants no merge authority.

### Official scanner input follow-up, 2026-12-27

The published Parent `88b529a6421072f95a25cc07099bc63e5553ae27` Sonar run `52155232268`
binds the scanner SCM revision to that commit and reports the terminal
`QUALITY GATE STATUS: PASSED` and `EXECUTION SUCCESS`. This qualifies that hosted
analysis only; it does not resolve the recorded Framework `42f34b33` API/inventory gap
or establish connector runtime acceptance.

Independent review found that the new Parent workflow regression used an
unrecognized signature-option spelling. The published workflow used the official
action's safe signed default. This follow-up explicitly sets the real
`skipSignatureVerification: "false"` input and corrects the regression to reject
signature skipping, a scanner-download override and unknown inputs. The actual
negative cases first failed, then passed after the correction. No scanner URL,
secret scope, Quality Gate or Rust source scope is relaxed.

### Explicit Rust infrastructure selection, local candidate 2026-12-27

The Parent thin Make dispatcher now passes both literal
`CONNECTOR_TEST_PRODUCT_CONTRACT=rust-product-v1` and
`CONNECTOR_TEST_EXPECTED_PRODUCT_CONTRACT=rust-product-v1`. The two existing
security-workflow calls and the Python-update validation call also name both
`--product-contract rust-product-v1` and
`--expected-product-contract rust-product-v1`. Existing pinned checkout,
provisioning, interpreter and security checks remain in their normal path.

The Framework side admits the unchanged Common and workflow cases plus the three
existing installer supply controls and four existing runtime-path controls. The
target is 13 core cases plus the separate overflow, with 11 nonempty
infrastructure results. Actual execution, immutable combination identity and
normal report-governance through all four runtime-policy bodies are separate
pending evidence; argument recording alone does not qualify them. The generic
Framework adapter retains its explicit Legacy default, while the fixed Rust
Common probe retains its closed captured development identity.

No two absent Go updater references become Rust PASS/skip cases. The Parent
recorded Framework gitlink and revision pins remain unchanged; ordinary hosted
CI still requires the separately authorized submodule delivery before it can
consume the new recorded-pair API. Full profile acceptance remains 0/10.


### Observed Rust infrastructure checkpoint, 2026-12-27

Actual development combination Parent `54ddb8eafbcf7f30d3efbe58a69d77ff117246e5` /
Framework `4241f0a663eeba74ec99d8d4d646ee66891c127f` passes all eleven original
infrastructure cases: three installer supply controls, four scanner workflow
fixtures and four runtime-path policy cases. Results are nonempty with no skips,
expected failures or unrecorded selections. The normal Parent
`make report-governance` then passes all four policy bodies and the existing
archived-output layout checker, in that order. This is fifteen passing final
case attempts across eleven unique infrastructure cases, with zero native WAF
transactions/events.

The first isolated attempt is retained: nine cases passed and two shell cases
failed because the caller omitted its existing `HOME`. Repeating all groups
with that unchanged host value passes; no source, policy assertion or deadline
is relaxed. Including this earlier attempt, the retained history contains
twenty-six case attempts. The exact existing eight-module CI guard selection
also passes 155 tests. Argument recorders and these guards remain separate
from actual infrastructure results and from the historical Common 6/36 source.

Authentication preserves the recorded Framework `42f34b33` and MRTS `488e7538`
pins. This is an explicit development combination, not the standard recorded
pair. The known source bindings cover 120 Framework and 287 Parent inputs;
known tool identities are unchanged before/after. Complete external tool and
configuration access observation remains open. Hosted checks on later delivery
heads remain separate; full profile acceptance is still 0/10.

### Traefik request-side MSE1 client, 2026-12-28

The Traefik library now provides a transport-neutral synchronous MSE1 request
client. It validates and sends bounded BEGIN metadata, request chunks of at
most 32768 bytes and explicit request EOS. Exact RESULT framing, command,
phase, flags, status, bounded text and stable transaction identity are checked
before returning typed Allow, LogOnly, Deny or Redirect. A transport, protocol
or remote error permanently prevents further commands or transaction handoff.
The transport owner remains responsible for peer authentication and deadlines.

A successful request handoff preserves the same connection and native
transaction for response processing. An intervention handoff remains pending
the host's real outcome; the client fabricates no OUTCOME, FINISH or DESTROY.
When BEGIN identifies the tested native no-body configuration through phase 3,
explicit wire EOS is still required before an allowed handoff; request chunks
are locally rejected in that recognized state. Other BEGIN phases do not
locally identify the native body mode; the service still rejects invalid chunks.
Sensitive metadata is not exposed through Debug, error messages stay fixed,
and owned encoded metadata and redirect text are zeroized on drop.

Stable 1.100.1 and Rust 1.90.0 each pass 23 portable and 16 native service
tests, with zero ignored. These comprise 20 new portable checks plus three
existing framing checks, and six new native checks plus ten existing service
checks. The new native paths cover ordinary Allow with the original P3/P4 and
finalization sequence, P1/P2 Deny, a terminal runtime limit and no-body
Allow/Deny. The original missing-API RED and independently reproduced no-body
Protocol failures are retained; rule/redirect bound tests now isolate their
limits with otherwise valid results. Both compilers pass warnings-denied
all-target Clippy. Cargo manifests/lock and native server/wire protocol are
unchanged.

These are client/service-layer checks using the retained SDK 3.0.19. The
service loader resolves the selected SDK prefix; its system-PCRE dependency
remains outside same-prefix production qualification. Actual Traefik/Wasm
host integration, a response-side Rust client and complete profile acceptance
remain open. Full migration acceptance remains 0/10.

Matching LLVM tooling measures only the two new production files: 213/224
lines (95.0893%), 24/25 functions and 268/284 regions. This is neither branch
coverage nor repository or host coverage. Format and diff checks also pass.

### Bounded MSE1 adversarial checks, 2026-12-28

Private copies of the published request client retain the original 23/23
portable tests and pass a finite deterministic corpus of 11857 cases and 19793
operations, seed `4d53453120261228`, with zero panics or contract violations.
The checks include 11004 terminal-error poison probes and 7565 local input/state
rejections without another write. Six selected single-control mutants are each
independently compiled and killed by an unchanged original test: expected
command, transaction identity, text bounds, poisoning, premature handoff and
recognized no-body state. These are six selected mutants, not a project-wide
mutation score or coverage-guided fuzz qualification.

Earlier shared-target mutant attempts lack proven executable/source association
and remain excluded. An initial corpus run stopped on its own inconsistent
transaction-ID fixture; only that private fixture was corrected. Original
failures, source/compiler/executable identities and the successful bounded runs
are retained. No production source, dependency or native host was changed, and
no new production defect was observed. Full fuzz/host/profile acceptance remains
open.

### Isolated Envoy composite gRPC owner, 2026-12-28

Explicit composite gRPC now supports exactly one process worker. The frontend
forwards authorization and its response-only ext_proc observer to the same
authenticated native child, preserving the original Runtime, transaction and
CompanionRegistry. Both public programs use the shared bootstrap. Existing
native admission remains held while pending, claimed and until actual cleanup
or expiry; a completed authorization RPC does not free that transaction.
Resolved worker counts above one and HTTP authorization with a pool are rejected
before listener/native startup. `auto` follows normal CPU/stream resolution;
there is no silent singleton fallback.

A shared gate admits both public RPC services before protobuf decoding.
Composite reserves `8 * (max_message + 5 + 32 KiB + 1 MiB)` wire bytes per RPC,
including conservative codec and existing HTTP/2 send-buffer allowances. Inner
bodies drop before their permits; emitted data frames retain the same permit
beyond body EOS. The actual generated private unary and streaming clients also
retain this reservation at their HTTP service/body boundary, before Channel
queue ownership. Tracked work, cancellation and finite connection age/grace
bound transport ownership separately from the native transaction. Direct-pool
reservations and its eight existing tests remain unchanged. The counters do
not measure decoded protobuf object heaps, native memory or total RSS.

The initial singleton startup test fails on the former direct-only guard and
then passes with the implementation. Retained intermediate failures isolate
body/permit drop ordering and the parent idle timer masking the child's native
timeout cause. Their controls pass after focused corrections. Ten actual
composite tests now exercise pending/claimed capacity, single-use ownership,
expiry, P1/P2 denials, observer EOF/idle/cancellation, early invalid-mode refusal,
child failure/stall, unary cancellation and active-observer shutdown. A stronger
native control sets a TX variable only from the authorization request in P1;
P3 checks its presence and P4 requires both that variable and an actual response
body. This supplies native continuity evidence beyond matching public IDs.

Stable 1.100.1 and actual Rust 1.90.0 each pass 100 tests across both Envoy
packages, with zero ignored. These include 30 library, 10 composite, one
HTTP-startup, 19 native-gRPC, eight unchanged Direct and 32 existing standalone/
contract/HTTP checks. These runs overlap and are not a count of distinct project
cases. Both compilers pass final warnings-denied Clippy/Rustdoc and formatting.
Earlier 67/17/99-test source boundaries remain historical.

Matching LLVM 23.1.5 tools run 100 instrumented tests and measure 1267/1399 executable
production lines (90.5647%) across the five changed Rust production files;
each file exceeds 80%. Inline test sections, integration tests, dependencies,
C and host code are excluded. This is scoped line coverage, not branch,
repository or host acceptance. Independent source/security review checks the
private IPC/ownership/gate/dependency boundaries and finds no additional
validated security issue in this singleton scope. All 160 locked package
identities remain unchanged; only the direct edge to existing `http-body` is
added. README and ADR-007 are maintained in English/German.

The generated-client ownership regression first demonstrates premature release
after caller cancellation, then passes while a controlled transport holds the
encoded body and finally only a sliced output frame. Installed Tonic/Tower/Hyper
primary sources establish the asynchronous queue/cancellation ownership; this
control does not reproduce live Hyper scheduling. Final test-only diagnostic
corrections use fixed messages and leave production code unchanged. Both
compilers rerun the affected control and strict checks successfully; the final
instrumented 100-test run uses that source. Intermediate Clippy failures remain
retained, with no weakened lint or assertion. The original v5 boundary's inherited
historical flags were inaccurate; its corrected receipt computes the real source
delta and preserves the original, rather than claiming v2 production equivalence.

These are SDK 3.0.19 process/gRPC proofs. The selected SDK still resolves a
system-PCRE dependency outside same-prefix production qualification. They do
not prove physical Envoy delivery/abort, multicore performance, total native
memory bounds, HTTP/multi-worker routing, reload/replacement or complete
profile acceptance. The dependent Framework source contract and its separate
delivery retain their own source identity; Parent gitlink/pins and MRTS are
unchanged. Full migration acceptance remains 0/10.


### Traefik response and completion client, 2026-12-28

The MSE1 Rust client now continues a validated RequestHandoff through response
headers, bounded chunks, response EOS, explicit commitment, caller-reported
outcome and consuming finalization. Private handoff metadata carries only the
already validated request history and pending intervention. The same transport
and native transaction ID are retained; no native context is reconstructed.
The existing request API and native service/wire protocol are preserved.

Commit flags are monotonic, body requires headers, and no origin write is
inferred. HostOutcome distinguishes applied denial/redirect, late Safe
continuation and a caller-observed Strict HTTP/1 abort. The service remains the
authority for Safe/Strict policy. MSE1 v1 cannot acknowledge an HTTP/2 reset or
distinguish committed native body Reject from other terminal Runtime failures.
These remain explicit API limits. FINISH must acknowledge the original ID,
DESTROY an empty ID; a failed FINISH sends no DESTROY. Drop sends neither
synthetic outcome nor successful finalization.

Request-body None retains explicit EOS, including a separate optional EOS
acknowledgement for a verified pending phase-2 BEGIN intervention. Response-body
None has no wire hint; its caller sends EOS without chunks. An actual SDK test
first reproduced the disabled-engine request EOS returning Protocol instead of
Allow. The correction accepts only successful connection-phase EOS after a
matching connection-phase BEGIN. Other phase, action and flag checks stay intact.
The failed native and portable observations are retained beside their passing
follow-ups.

Final v2 passes on actual Stable 1.100.1 and Rust 1.90.0: each runs 36 portable
tests (the previous 23, one disabled-engine regression and 12 response tests)
and 29 SDK service tests (16 unchanged and 13 new), with zero ignored. Native
cases cover ordinary completion, P1-P4 interventions, a P1-only native marker
consumed by P3/P4 rules, original identity and cleanup, reported Safe/Strict-H1
outcomes, the unsupported H2 acknowledgement, None/disabled modes and terminal
committed native Reject. Both compilers pass all-target package Clippy and
Rustdoc with warnings denied; all nine source/test files pass formatting.
An independent read-only functional review found no concrete defect in v1;
a separate v2 delta review confirms equivalent Boolean changes and unchanged API.

Earlier observations remain separate failures: nine of the first 13 SDK cases
reached a wrong fixture cleanup-name expectation after their successful client
operations; only that expectation changed to the canonical event value. Strict
Clippy then required two equivalent Boolean simplifications and removal of a
single-literal concat macro in the new test. Neither warnings nor assertions,
native rule bytes or protocol checks were relaxed. The passing final commands
are new executions bound to v2, rather than relabelled v1 results.

Matching LLVM 23.1.5 measures the same 65 instrumented tests over exactly four
production files: 526/541 executable lines (97.2274%), 50/51 functions and
644/681 regions. Per-file line counts are request 121/132, request payload
144/145, response 165/165 and response payload 96/99. All 48 raw coverage profiles
and four exact instrumented ELF files are retained. The measurement excludes tests,
dependencies, C, the native SDK and other connectors; it establishes no branch,
whole-project or host coverage. No cases were added to meet a coverage quota.

Existing Traefik README EN/DE describes the API and caller duties. These are
client/service-layer checks with SDK 3.0.19; its system-PCRE dependency remains
outside same-prefix production qualification. Actual Rust/Wasm-to-engine
Traefik integration, physical host actions, Go retirement and full profile
acceptance remain open. No server, wire, manifest/lock, C/Go reference, protected
dependency pin or MRTS change is included. Full migration acceptance remains 0/10.

### Buffered WASI MSE1 handoff component, 2026-12-28

The new standalone Traefik guest uses the existing MSE1 library with native
features disabled and exact selected http-wasm-guest 1.2.0. Its twelve files
provide required listener/socket configuration, real SDK request metadata,
bounded retained header/body copies, one owned request-context session and
the allowed response FINISH/DESTROY path. No COMMIT, HostOutcome or normal
completion is fabricated for unsupported interventions or failures. This first
buffered adapter returns operational 502 for those unsupported/error paths;
it does not replace the retained Go middleware or qualify full action parity.

The existing directory-marker Cargo manifest blocks inherited metadata when
the Traefik crate is imported from a separate workspace. Adding only explicit
`package.workspace = "../.."` fixes that lookup. Complete root `cargo metadata
--no-deps` output before/after is identical for all ten members, and the root
lock remains byte-identical. The guest lock selects sixteen existing registry
identities; no package download, toolchain installation or shared-cache change
is performed. Existing native service/wire, C/Go references and ABI are unchanged.

The first budget RED executes three tests with two passes and one failure
when a simulated two-second origin gap exceeds the old 500 ms connect-time deadline.
The new exchange budget passes all three controls on both actual compilers.
The handoff RED executes eleven tests with six passes/five failures, followed
by eleven final passes per compiler. That original source/log is retained,
but its transient original test ELF was rebuilt before separate retention;
its original artifact identity is explicitly not claimed. The budget RED keeps
its original source, log and ELF. A failed launcher before compiler execution
and strict type-complexity Clippy failure remain separate; the latter is fixed
with an equivalent named header type, without relaxing warnings.

Actual private Rust 1.100.1 and 1.90.0, with already installed WASI targets, pass
fresh guest builds, eleven adapter tests each, strict native/WASI Clippy and
warnings-denied native/WASI Rustdoc. Existing global rustfmt 1.11.0 and private
MSRV rustfmt 1.8.0 are explicitly selected for formatting; the private Stable
toolchain does not contain rustfmt. Both final WASM files and test ELFs are
retained with compiler/Cargo/Rustdoc/Clippy identities. The frozen v2 digest is
`d53ada1730f7c6a6a9ba4f50034f5a3fdd10bec275a1ad597bf16ae0f55e4122`.
Independent read-only review finds no concrete functional defect.

The existing Rust CI matrix adds the standalone host tests and WASI
build/Clippy/docs after all unchanged native checks. Its Stable-selection
step exports the chosen toolchain before printing versions. Actionlint with
ShellCheck and diff checks pass locally; hosted checks require the next push.
At this component checkpoint, the results prove neither same-VM/FD/native-TX
retention in actual Traefik nor a physical host write. Guest limits cover
retained copies only, not temporary SDK allocations or host buffering. A
separate qualified host lane and actual original-case execution remain pending
at that stage. No new scanner, master/merge, protected dependency pin or MRTS
change is performed. Full migration acceptance remains 0/10.

### Actual buffered WASI/MSE1 Allow host checkpoint, 2026-12-28

The separate Framework lane `traefik-wasm-mse1-handoff` now passes actual
Traefik 3.8.3 / http-wasm-guest 1.2.0 / native SDK 3.0.19 runs on fresh
artifacts from both physical private compilers 1.100.1 and 1.90.0. Runtime
producer bindings are Parent `d11f3a927b4aeafd77dfa03d8460eb6e862cb5d5` and
Framework `0c3e6f07737d079a06fac1be83fbd7464eae85aa`; later documentation
heads do not acquire this runtime identity.

Each compiler completes three HTTP executions, three original native
transactions, fifteen original events and three normal cleanups: totals
6/6/30/6. One unchanged original definition,
`v3_request_headers_names_pass_no_match.yaml` (rule 3362, GET /,
X-Smoke-Header: present, status 200/pass), executes four times, normally and
with measured origin gaps of 750.285129 ms / 750.217218 ms. Its original
request/rule/expectation bytes and assertions are preserved. Two separate
state-marker runs set TX to 47 only in P1; P3/P4 rules require both presence
and that value. All six actual responses retain the exact expected 24 bytes,
status 200 and untruncated framing.

The marker conditions and ordered original P1-P4 events support continuity
of the original native transaction/state across callbacks. The one-FD,
one-connection and one-BEGIN cardinality is explicitly a source-plus-run
inference from the frozen guest/session and quota-one engine. No direct
syscall, peer-PID or VM-identity observation is claimed. These runs provide no
COMMIT/HostOutcome acknowledgement or physical deny/redirect/abort/late-action
qualification.

| Actual compiler | Native engine service SHA256 | Guest WASM SHA256 |
| --- | --- | --- |
| 1.100.1 | `39f09feb5a01b2aa8d2d5cb689e56285ca9b4624345ddd3bc2d08caff5a3f9d0` | `fd64acb055cdfd0d8a50a7cd319acaa1e14f033e88cbc4e4f4472f089c3cd2f9` |
| 1.90.0 | `aab19d8eccb345aed68a3b31ee31383195a1f64f1b0b86a38e159fbe61f1e09a` | `4c3439ff030e239613e36ec5715b166903ed340bc078c5aec456131d48a024ab` |

These are the fresh host-run producers; the earlier standalone component
artifacts retain their own identities. The actual engine maps the selected
SDK library; Traefik itself maps no native WAF library. Parent Rust source
`a002d354f840ded899346accf4197ccf0514100ca6aa766491ebff854ac61714`
and Framework native-Python source
`7f0fd258ee4e71c744006af7c6e8ece7eadf1e68bbe1fd58f6195638c7290cd5`
remain unchanged before/after the runs.

Independent read-only verification of both original evidence sets passes,
rechecking all thirty Common hashes, exact response bytes/original assertions,
native ELF .comment and WASM producers, and 145/146 selected input-file hashes
before/after. Its aggregate receipt SHA256 is
`5d3d4d1d25916176d90fd2ad4fe9f412e45ce9c98acb9b41c2b56f73e4572bc5`.
All twelve host/engine process groups exit zero without forced termination
and are gone; fixture threads/sockets are gone and all thirty task-owned
plugin directories are measured 0700. This reader follow-up starts no new
build, product test or host run.

The retained Framework pre-host correction changes only its own validator/
guard literal from transaction_phase to the actual producer's phase_complete,
with real RED 33, fourteen passing guards and a separate v3 delta review.
Parent Core was correct and unchanged throughout; this is not a new product
runtime fix or a relaxed shared validator.

The runtime source binding records `connector_worktree_dirty=true` for the
expected selected-Framework development checkout.
The recorded Framework revision and MRTS pin remain unchanged; this is no clean
standard-pair or verified-PR claim. The SDK's system-PCRE dependency remains
outside same-prefix production qualification. This first host checkpoint
covers buffered Allow only. The 64 KiB body and 48 KiB/128 retained-header
limits are not total guest/host heap limits; response buffering precedes the
callback and proves no streaming/first-byte semantics. Go middleware retirement,
full action parity and complete profile acceptance remain open. Full migration
acceptance remains 0/10.

### Buffered WASI native actions component, 2026-12-28

The original MSE1 transport now retains P1/P2 Deny/Redirect decisions until
the actual SDK response mutation completes. Buffered P3/P4 decisions use the
same owner. Only then does the guest send the separate host outcome and
validate FINISH/DESTROY; no original-response COMMIT is invented. Native
finalization failure after a completed SDK mutation preserves that response
instead of appending a second error body. Allow preserves the original bytes.

Both physical compilers 1.100.1 and 1.90.0 pass the 26 portable guest tests,
WASI build, native/WASI warning-denied Clippy and Rustdoc. Twenty Framework
functional guards pass. Portable module line coverage is 95.57%; SDK callbacks
and actual host delivery are outside that measurement. The isolated Framework
action lane preserves five original action definitions and adds three separate
redirect markers, alongside the three existing Allow controls. Actual host
qualification follows this source checkpoint and is not claimed here. Both SDK
buffers remain mandatory; streaming, first-byte behavior, Go replacement and
complete profile acceptance remain open. No shared Core, dependency or C change.

### Actual buffered WASI/MSE1 action host qualification, 2026-12-28

The complete `--actions` lane passes separately with physical Rust 1.100.1 and
1.90.0, actual Traefik 3.8.3, http-wasm-guest 1.2.0 and unchanged native SDK
3.0.19. Both runs bind Parent `90690b9b2b40c1e8f1623506081e7c8ecf4af65a`
and Framework `d8fcacc189195f6019a91b274e0b33f9c64038b1`. Subsequent Reader
commits do not acquire this runtime identity or constitute another host run.
The source bindings record `connector_worktree_dirty=true` for the expected
selected-Framework development combination and a clean Framework worktree;
they do not qualify a clean standard pair or a verified PR.

Each compiler passes eleven HTTP executions, eleven original native transactions,
51 original Common events and eleven normal cleanups. Aggregate: 22 HTTP,
22 native transactions, 102 events and 22 normal cleanups. Eleven scenarios
execute twice: six unique original YAML definitions account for fourteen
executions, and separate TX/Redirect markers for eight. Eight actions per
compiler cover Deny and Redirect in P1-P4. Original IDs, rules, URIs, headers,
audit requirements, expectations and case deadlines remain exact.

Actual clients observe all four Deny phases as 403. The original P1 Redirect
is 302 to `https://no-crs.invalid/redirect`; separate P2/P3/P4 Redirects are 307
to the exact `https://example.test/mse1/p2?q=%2f#fragment`,
`https://example.test/mse1/p3?q=%2f#fragment` and
`https://example.test/mse1/p4?q=%2f#fragment` Locations. Every action has the
exact 17-byte `request rejected\n` body; all Allow responses retain the
expected 24 bytes. P1/P2 actions produce zero origin dispatches, P3/P4 one;
original request and audit assertions pass.

The original native `engine_decision` remains distinct from the additional
phase-correct `phase1_intervention` through `phase4_intervention` report, for
Deny and Redirect alike. The guest sends OUTCOME only after the actual SDK
response mutation completes, then validates FINISH/DESTROY on the original
owner. That API completion and the separately observed client bytes/status/
Location are different evidence. No original-response COMMIT is introduced.
In P2 action events, `body_bytes_inspected=0` accompanies nonzero
`body_bytes_seen`; the original content-matching rule IDs and actual actions
pass, without treating that counter as an exact inspected-byte measurement.

| Actual compiler | Native engine service SHA256 | Guest WASM SHA256 |
| --- | --- | --- |
| 1.100.1 | `0d14e3bb6a6179d8be1e64718fa85a5fe1b5e959ba8c0ea7d9d09901bc185676` | `eb3c352192a584450d7d4f6021b75a56a0aeac156e268e4358646aa4ab7f3a3e` |
| 1.90.0 | `aff4201b44a6a4d50f82c111447d135f1aebfc1abe9caf0c6181385eb25f961a` | `0db812974cfc0f3f970e63e25dbdf33bd842332e9002f71e44b84bec5bdf092e` |

All four actual Cargo compiler-artifact records have `fresh=false`: new native
and WASM compilations in independent fresh targets, using the existing locked
package cache. These are the host-run producers, separate from component and
earlier failed-run artifacts. All 44 engine/host process groups exit zero
without forced termination; fixture threads and owned sockets are gone.
The selected library is unchanged SDK 3.0.19 SHA256
`57ac2eae5b21603213cd853d141287410847b4e114e6fda3004bbba8671da298`.
The source digests remain Parent Rust
`8f7a86ff89853afa153a3ec6b0cbda1dcd2d2f5f7de03f77608a2d76ffbf8a13`
and Framework native Python
`bb7fd461ec89928f52dd58bd74ea53febcee509127702e523c97cf1c09ce60c9`.

The private final evidence manifest SHA256 is
`ae12bee8175153147f288aab0e026bcce93d9aa54aa86b284894cd91ca59b5c9`;
independent read-only result verification passes with receipt SHA256
`383295ffacc660ec679516c5257c2895c1aceacef66b18831df01c289c64dca0`
and cutoff 2026-12-28T19:25:57.741632Z. It rechecks original client bytes,
all 102 Common integrity hashes, producer bindings, normal cleanup and absence
of recorded processes/sockets. The two earlier aggregate FAIL bundles remain
unchanged: the first exposed a Framework host-report event-classification
error after a real 403; the second exposed the synthetic Redirect materializer's
SDK parser rejection after eight passing cases. Their separate corrections
and original failed results remain recorded in the Framework Change Record;
the new executions qualify the corrected candidate.

Connection/BEGIN cardinality and original cross-callback ownership remain
source-plus-run inferences, not direct FD/syscall, peer-PID or VM-identity
measurements. BufferRequest and BufferResponse remain mandatory; 64 KiB per
retained body and 48 KiB/128 copied headers are not total heap bounds. System
PCRE dependency closure, streaming/first-byte semantics, late actions, complete
Go replacement and full profile acceptance remain open. Full migration
acceptance remains 0/10. This Reader follow-up changes documentation only and
starts no new host, build or canonical execution.

### HAProxy 3.2.28: two unchanged original P1 cases with both compilers (2026-12-29)

The completed bounded milestone belongs to runtime producer Parent
`cbc0a6c23f6420417ed8f365f8f37ba7cba81e3c` and Framework
`8d2c8b241aab4b48babb9c9ed51b935878fd9a55`. Its source fingerprints are Parent
Rust `8f7a86ff89853afa153a3ec6b0cbda1dcd2d2f5f7de03f77608a2d76ffbf8a13`
and Framework native
`d195019801e5a6f629648cc1a31386bbb173ab814d5722e661d810c6b9543b57`.
The recorded development combination has `connector_worktree_dirty=true`
for the selected Framework gitlink and `framework_worktree_dirty=false`.
Later Reader commits are not another host qualification or a clean standard-pair
claim. This documentation follow-up starts no new build, host or test run.

The existing original YAMLs remain
`tests/cases/no-crs-baseline/deny_header_marker_403.yaml` and
`tests/cases/no-crs-baseline/deny_with_alternative_status.yaml`. Their rules,
requests, expectations and file bytes are unchanged, as is
`tests/rules/no-crs-baseline.conf`; only its two existing audit macros are
rendered. The original GET `/no-crs/deny` with `X-Modsec-Smoke: block` produces
HTTP 403, rule 1100001 and audit message `no-crs phase-1 deny`. The original GET
`/no-crs/alternative-status` with `X-Modsec-Smoke: alternative-status` produces
HTTP 429, rule 1100002 and `no-crs phase-1 alternative status`. The caller only
supplies the required default `Host: example.test` when absent; no correlation
header is added. Original-request identity is a source-serialization-plus-run
claim, joined by actual method/URI/stream-ID access records to
`haproxy-htx-1` and `haproxy-htx-2`, original native transactions and audit rules.
There is no packet or syscall trace claim.

Both physical Rust 1.100.1 and 1.90.0 have new stock HAProxy 3.2.28 host and
Rust static-library builds against the exact selected ABI/header flags, with no
old native target reuse. Actual ELF producer metadata, each same-context
preflight and both native SDK identity probes pass with unchanged
libModSecurity 3.0.19 through modsecurity-rs. Both stock source copies match the
original archive bytes and internal symlinks; no stock source patch or copied
C plugin is introduced.

| Physical Rust | HTTP requests | Original native transactions | Common events | Normal P5 cleanups | Origin dispatches | Summary SHA256 |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| 1.100.1 | 2 | 2 | 6 | 2 | 0 | `d98cdde4b7ebcd8307e1ff70fec2371c8a0888ab9aaac4b40091edbb33fdd82c` |
| 1.90.0 | 2 | 2 | 6 | 2 | 0 | `7a0a3742487abbf0e7d289a2656db434a4adb89c9be8d58c526ac106c5cf3739` |
| Total | 4 | 4 | 12 | 4 | 0 | Two definitions, four executions |

The complete client bodies are untruncated and have identical SHA256 on both
compilers: HTTP 403 is 93 bytes,
`0d3e98ca727fc1201b436170af5a63f23348aaf146a3ac6234f6c4da283e8b34`;
HTTP 429 is 117 bytes,
`ae138caf8767f7be2fe6f47f1663b0e2e28d903264707aa9b6f73bb7b223902c`.
All original assertions and audit observations pass. Independent recomputation
verifies the 12 original Common event hashes with the actual per-run chain and
native transaction partition. Each original transaction has one normal P5
cleanup and no origin dispatch.

Both host process groups exit zero without forced termination. Recorded
host/controller/build PIDs and process-group members, origin threads, all four
TCP listeners and the current private UDS root are absent. One earlier setup
invocation remains a separate retained Exit 2 with zero hosts and zero HTTP:
it lacked `CONNECTOR_TEST_OUTPUT_ROOT`, and only that environment selection was
added before the successful lanes. No guard or product change was made for it.
The ten runtime sources, three original YAML inputs and 17 historical paused
records retain their reviewed bytes and modes.

The final producer receipt SHA256 is
`f15723c83d9d1aa3538573697bac118cba2890630aa17c9079ca609f445a5086`.
Its runtime evidence manifest SHA256 is
`132cb99c6af1953477b475e1cef27157a2f888521c05dfeffc9fb74032d6599c`
with 67 files and 152027 bytes. Independent read-only review passes without
findings, receipt SHA256
`daf365827c9a6d0824e3142f64f8e63aade35b417c87ece30e9dab8320e3f9e5`,
at cutoff 2026-12-29T05:26:57.416879Z. It reads the actual source, artifact,
ABI, compiler/ELF, SDK, original HTTP/audit/event and cleanup bindings rather
than accepting a summary label. The reader starts no new host, build, test,
scanner or trace and leaves zero owned processes.

This result qualifies the two original P1 definitions only, on HTTP/1 with
`nbthread 1`. Original buffered P2 remains refused before native preparation;
Strict, multithreading, reload, SPOP, other host versions and full-profile
acceptance remain unqualified. Native heap bounds, production readiness and
coverage are not established. The older 47-case Legacy observation on 3.2.26
and other earlier version-bound observations do not automatically qualify
3.2.28. Full migration acceptance remains 0/10; all other open criteria remain.

### HTTP/3 precommit response correction candidate, 2026-12-28

The first actual stock NGINX 1.31.11 / physical Rust 1.100.1 HTTP/3 run
passed build, loader, preflight and TLS/h3 handshake, but remained FAIL. Its
eleven client observations and ten original native transactions are retained
with the original 28-file evidence and unchanged failed target. A valid HEAD
response exposed the optional client's Content-Length assumption; a P3 denial
returned 403 and all 17 replacement bytes followed by an unwanted stream reset.
These observations do not constitute a complete H3 acceptance.

The Rust module now uses a positive HTTP status after clearing headers for an
uncommitted HTTP/3 intervention. Status and Location are then applied through
the unchanged decision helper. It no longer invokes the filter-finalizer that
marks this successful replacement response as errored. H1/H2 and committed
Strict/later body-error handling retain their existing paths. Only the existing
response source and paired component guide change; no C/SDK/library patch.

The Framework-owned client records the actual request method and accepts zero
HEAD body bytes while retaining the original parser's header validation and
all other methods' Content-Length rules. Real QPACK/FIN tests first reproduced
the failure and retain negative GET, nonempty HEAD-DATA and malformed-length
controls. A separate P3 Redirect case checks 307, Location and clean FIN; its
164-byte expected entity is fixed from both selected stock source contracts
with server tokens off, not derived from observed output. The original nineteen
planned requests retain their inputs and expectations.

Both physical compilers pass builds, three library tests and strict Clippy.
Twenty-six H3 guards pass, as does a focused 72-test H3/H2/H1/catalogue run;
these scopes overlap. Warning/format and native EN/DE documentation checks pass.
All four corrected stock/compiler host tuples are NOT_RUN at this checkpoint.
The unchanged optional client lock remains Framework-owned. Full migration
and complete protocol/profile acceptance remain open.

### Four native NGINX H3 cohorts (2026-12-29)

The bounded `nginx-rust-native-h3` result belongs to runtime producer Parent
`be9a4b144c297ddb9baaf6a9e0305df4d6934b61` / Framework
`693762adbee28d6df357afccbd3c3d0a6917fcad`, with unchanged native SDK 3.0.19
through modsecurity-rs. All four selected stock-host/physical-compiler cohorts
pass the synthetic H3 fixture, including its separate P3 redirect request.

| Stock NGINX | Physical Rust | HTTP requests | Original native transactions | Common events | Normal cleanups |
| --- | --- | ---: | ---: | ---: | ---: |
| 1.31.11 | 1.100.1 | 20 | 19 | 91 | 19 |
| 1.31.11 | 1.90.0 | 20 | 19 | 91 | 19 |
| 1.30.9 | 1.100.1 | 20 | 19 | 91 | 19 |
| 1.30.9 | 1.90.0 | 20 | 19 | 91 | 19 |
| Total | Four cohorts | 80 | 76 | 364 | 76 |

Eight verified TLS 1.3/ALPN h3 connections use actual UDP and retain eight
original Strict/default-Off `StreamReset` events with code `0x102`. Sixteen
initial/reloaded workers have captured kernel UID/GID 65534; eight distinct
workers actually own native transactions. These counts describe observed
workers and executing owners separately. Each original transaction has one
normal cleanup. Common hash predecessors continue per worker, while transaction
sequences remain separate; all 364 original event hashes are independently
recomputed.

All four cohorts observe P3 deny HTTP 403 with a complete 17-byte body and FIN,
HEAD HTTP 200 with zero body bytes and FIN, and P3 redirect HTTP 307 with the
fixed 164-byte stock entity, FIN and exact Location
`https://redirect.invalid/keep%2Fbytes`. Safe returns the full 13-byte body;
Strict/default-Off reset their request streams, while the unaffected stream,
post-reset follow-up and traffic after reload pass. Trusted URI/stream/worker
access records retain association with the original native transaction IDs.
The client reset is a separate wire observation, not a new native reset event.

The four Rust module productions have `fresh=false` in their actual Cargo
records. Four Root build reviews bind physical compiler/ELF metadata, selected
HTTP/3 ABI inputs, host/module/SDK artifacts and recorded live mappings. The
existing Mainline stock host is explicitly reused read-only. Original stock
source files remain byte-identical to their archives: 519 for 1.31.11 and 504
for 1.30.9. This result does not rerun or requalify historical H1/H2 receipts.

Independent read-only review passes at cutoff 2026-12-29T05:49:12.488446Z,
receipt SHA256
`8f6d068a9c28a1cdef2ce2a975202ecbd777b45835e8f47a508393fd30eb7978`.
It reads all 128 runtime files, 774431 bytes, from evidence manifest SHA256
`82c3b21e1a02608bbef9b4ca490c55b9d563caf14252a7b04b76e4c6c7514c71`.
At that review cutoff all 17 bound source inputs match. The older 28-file
runtime FAIL and 6034 sealed target files retain their exact paths, hashes,
sizes and modes. Three separate setup refusals retain exits 2, 1 and 77, each
with zero native hosts and zero HTTP requests. All 20 recorded host PIDs, four
process groups and 12 UDP ports are absent; masters exit zero without forced
termination, and private keys and worker projections are removed.

Stored response lengths and SHA256 are compared against fixed source fixtures;
separate raw response-body files and packet traces are unavailable. This is a
bounded synthetic H3 result. Full protocol/version/configuration/fault/load,
legacy/C differential and profile acceptance remain required; full migration
acceptance stays 0/10. No VM identity, whole-heap bound or coverage percentage
is established. Later Reader commits are not new host qualifications.

Runtime binding details: Parent Rust source fingerprint
`13d404008b8c63cacbb929d60170abf32d2518a7d64dd8ec68bd0983a3074098`;
Framework native source fingerprint
`fdfa3cabc43f392ff7fa183c9b0fd04a2109a8c761787f4e42d5b780dc4d8160`.
The recorded selected-Framework development combination has
`connector_worktree_dirty=true` and `framework_worktree_dirty=false`; it is not
a clean canonical-pair claim. Four same-context positive root-master/worker/path
preflights precede native host traffic.

| Stock NGINX | Physical Rust | Runtime summary SHA256 | Root build-review SHA256 |
| --- | --- | --- | --- |
| 1.31.11 | 1.100.1 | `1801b67ff791b2bda121705c89f57a721b4831700067c4ea1e75147f29444f99` | `d785665a791caff7efa9c14f3083302e875c1655f63b7c6a335d2e5a24cdc282` |
| 1.31.11 | 1.90.0 | `22356ea51f6006d977d0e82b18306d1b8ae9c5176d7ba042d0f64e3aebec6465` | `9848c9bea93ed773618460fb97ec8d7b5f74eadf1490169285b654637bf7c2c0` |
| 1.30.9 | 1.100.1 | `107033047b96a6cb15621a7dc27ef9847988c799b23ef272dd343be9eb1ff392` | `d9bea36e2d2cd6d085232b06996e26f06645812f93e3ae62f67d1252ada8cc7e` |
| 1.30.9 | 1.90.0 | `0eb76e9b224064b48b30eefbf28eef532f324b08261667f3444d28bc885a5ebf` | `62d13ff841cd80e0049ae67aad8cd7b6507b092d1a2136a78aa61ad1489a5132` |

The final producer receipt SHA256 is
`06364d93b2671e525b73b6f21b2a8b2caf7b33cbeaa13457378fde137549c39b`,
with producer cutoff 2026-12-29T05:36:53.886779Z. The independent review manifest
SHA256 is
`172863b8d0bb8278af29410893cacce73072bd7d8d56ef1aeb989d7b89529021`.
It verifies 60 artifact/compiler/SDK/ABI/input hash bindings and the actual
compiler, Cargo, module-producer and loader logs. The 6034 historical target
files comprise 2247, 2121 and 1666 files in the three original sealed roots;
none is reused as a newly produced module.

The first setup refusal is Exit 2 for missing `ON_DEMAND_TESTS=1`; the second
is Exit 1 for missing `CONNECTOR_TEST_OUTPUT_ROOT`; the third is a separate
pre-host preflight Exit 77. The private launcher supplies the prescribed
environment and `umask 0022` before the four successful host runs. Original
refusal outputs and the old runtime FAIL remain unchanged. The earlier Root
reader's incorrect assumption of a zero predecessor for each transaction was
corrected to the existing per-worker Common contract, without a product change.

The 17-input runtime source comparison belongs to the independent review cutoff
above, including then-current Reader documents. This follow-up changes exactly
the eight authorized Reader files; runtime code, source fingerprints, SDK,
client lock, catalogue, archive and protected pins stay unchanged. It starts
no new Rust build, host, unit test, scanner or trace. All other acceptance
criteria and prior H1/H2/source/failed-run histories remain in force.


### Bounded Apache H1 results, 2026-12-29

- [x] All 24 selected cohorts pass: Prefork, Worker and Event, each with the
  physical Rust 1.100.1 and 1.90.0 compilers and the selected httpd 2.4.72 /
  libModSecurity 3.0.19 SDK.
- [x] Five unchanged original YAML definitions complete 30 selected executions;
  18 catalogue readiness HTTP requests are separate. The 47 synthetic native
  legacy47 definitions complete 282 selected executions.
- [x] The selected runs total 330 HTTP requests, 312 native transactions, 1,428
  verified Common events and 312 normal P5 cleanups. The independent review
  verifies all 24 actual summaries and all 1,506 retained native raw files.
- [ ] Complete protocol, configuration/version, load, heap/resource, hard-hang
  and full C differential acceptance, and the remaining old YAML cases are open.
  Full migration profile acceptance remains 0/10.

Every successful cohort uses Parent
`567686a62c49b58a8b84fe9508cebfb316c9a64d`. The actual Framework revisions are
`c33159394ed352fb766f98c53a30d24b193f8eeb` for cohorts 1–16,
`6f3db1501da4057a90a67a785b00bf8c8a24d91f` for 17–20 and
`75778f3d5e606c0ad0cc532d3156e7b6258b6006` for 21–24: 16/4/4 successful
invocations. Later reader heads do not acquire these runtime identities.

| MPM | Physical Rust | Selected cohorts | Actual Framework | Result |
| --- | --- | --- | --- | --- |
| Prefork | 1.100.1 | 13–16 | c3315939 | 4 PASS |
| Prefork | 1.90.0 | 17–20 | 6f3db150 | 4 PASS |
| Worker | 1.100.1 | 1–3, 21 | c3315939 / 75778f3d | 4 PASS |
| Worker | 1.90.0 | 4–6, 22 | c3315939 / 75778f3d | 4 PASS |
| Event | 1.100.1 | 7–9, 23 | c3315939 / 75778f3d | 4 PASS |
| Event | 1.90.0 | 10–12, 24 | c3315939 / 75778f3d | 4 PASS |

Each MPM/compiler pair selects the baseline trio, the original body-pass and
header-name-pass singletons, and one synthetic legacy47 run. These are exactly
five original YAML definitions: `deny_header_marker_403.yaml`,
`deny_with_alternative_status.yaml`, `deny_request_body_marker_403.yaml`,
`response_body_pass.yaml` and `v3_request_headers_names_pass_no_match.yaml`.
Their original inputs, rules, headers and expectations remain unchanged.
The 30 original executions, 18 readiness requests and 282 synthetic executions
must not be counted as additional original definitions or a full old catalogue.

The synthetic runs qualify only their concrete H1 fixture: server/vhost and
Directory/Location inheritance, nested Off/On and ordered scoped rules,
keepalive, P1–P4 including Safe/Strict/Off outcomes, 32,014-byte spool/replay,
parallel requests and graceful reload. The six invalid controls and two
syntax-only controls remain distinct from runtime evidence. Same-context
preflight, exact source/artifact/SDK bindings, observed owner/frontend execution,
worker UID/GID/PGID/TIDs, live module/engine mappings and normal teardown remain
required. Legacy reloads retain two disjoint generations of two workers; observed
thread counts alone are not executed-owner counts.

| Final synthetic cohort | MPM / Rust | Executed frontend TIDs | Executed owner TIDs |
| --- | --- | --- | --- |
| 22 | Worker / 1.90.0 | 7 | 4 |
| 23 | Event / 1.100.1 | 6 | 4 |
| 24 | Event / 1.90.0 | 6 | 3 |

The last three runs verify 141 HTTP requests, 132 transactions, 609 events and
132 normal cleanups. All 66 recorded process/thread identities and six listener
ports are absent after teardown; the worker projection parent is empty and no
task-owned process remains.

The earlier cohort-17 initial-observation failure on `c3315939` and reload
failure on `197b44d3` retain their original evidence and unclassified causes.
The separate Worker cohort-21 failure on `6f3db150` retains its 44 passed checks,
`worker_reload_drain_timeout` and already-read snapshot containing one new,
correctly credentialed worker. The later positive cohorts do not relabel those
failed invocations. Only the Worker/Event fixture capacity changed to
`MinSpareThreads 3` / `MaxSpareThreads 5` for the unchanged two-worker guard;
Prefork, Rust, Core, SDK and the original cases did not change. This is a fixture
capacity correction, not a native Rust or C fix.

For synthetic legacy47 responses, unchanged checks compare actual bodies live;
retained metadata records lengths/framing, without stored raw bodies or body
hashes. The original YAML body assertions and baseline audit readback retain
their separate evidence. Broader body/differential claims do not follow from
the synthetic metadata.

The frozen evidence belongs to private run `finish-apache-mpm-20261228`, phase
`two-worker-spare-fixture-native`, continuation `remaining3-20261229`.
The 24-row `cohort-table.json` SHA256 is
`b9b75f2dcf51fba98d4be0730e9899fb51141f3b4ec92e812b038a13bf314d39`;
its CSV and Markdown companions preserve the same rows. The final
`final-manifest.json` SHA256 is
`cee68eaddb185776e7cb13684322aacb7dc470c7d41722787f5f14811d05c7ef`.
The independent `remaining3-independent-review` receipt `result.json` SHA256 is
`222cffba9aa6be7582dbf2d184f0da691bfbcce8f7199960eb41a37bdbb9a13a`;
it reports no findings. The selected source counts remain 316 Parent paths,
123 Framework bindings and 14 Rust rows × 439 source indices. Default
selection, inventory, archive, revision pins and MRTS are unchanged by this
reader follow-up. Complete Apache/profile acceptance remains open.


#### Main source integration, 2026-12-29

The preceding host evidence remains the isolated Parent `567686a6` with
16 Framework cohorts on `c3315939`, four on `6f3db150` and four on `75778f3d`.
Its projection is 316 Parent paths, 123 Framework bindings and 439 source indices
in each of the 14 Rust rows (13 core plus one offline). The combined current Main
projection is 316 Parent paths, 126 Framework bindings and 442 source indices in
each of those 14 Rust rows. The default 75 selectors / 98 cases remain unchanged.
The shared Main reader history for HAProxy, Traefik and NGINX is preserved.

The already recorded Main source checks cover 55 Apache/infrastructure unit
checks, Ruff, official metadata and formatting. This source integration adds no
new Main host qualification: native Main host execution is NOT_RUN. The
330 HTTP / 312 transactions / 1,428 events / 312 normal P5 cleanups above retain
their actual isolated runtime source pairs. Complete profile acceptance remains
0/10. Earlier Prefork-only and unsupported-threaded-MPM paragraphs in the retained
history describe their recorded checkpoints, not the integrated caller contract.


### NGINX original P1 catalogue source integration (2026-12-29)

The combined Main source tree now carries `connector_native_tests/nginx_catalog.py` and its reviewed producer
tests. This integration preserves all existing Main Apache/MPM, HAProxy,
Traefik buffered-action and NGINX H3 code, reader text and open requirements.
The two lighttpd preparation hooks retain all previous execution statements
in order; no validation or runtime guard changes. Main keeps its 126 existing
Framework sources and 316 Parent paths, adds the two real catalogue callers,
and therefore declares 128 Framework plus 316 Parent inputs in all 14 unchanged
Rust rows: 444 references each, 13 core and 1 offline. Default 75 selectors/98 cases
and the recorded Framework/MRTS/version pins remain unchanged. The official
archive now records 10259 retained definitions in 769 sources.

The combined source integration passes 97 focused source methods, Ruff on 7
affected Python files, syntax/import, official Rust/default binding checks and
the official archive author/check. These are source checks. Native/HTTP/Cargo
runs are not part of this integration; Main Canonical waits for Root's new
checkpoint, and shared Rust compilation remains separately scheduled.

The following capsules preserve their exact original dated source, failure and
runtime sections from the frozen component reader bytes. Their smaller
historical source-graph counts and source-validation totals belong to those
recorded stages. Their qualified host runs retain the isolated producer pairs
printed in the capsules; later reader heads and this combined Main do not
inherit a new host qualification. Full-profile acceptance remains 0/10.

#### Original NGINX H1 P1 catalogue (source checkpoint, 2026-12-29)

[The Framework H1 catalogue](https://github.com/Easton97-Jens/ModSecurity-test-Framework/blob/45026f1319eb6585a6207ce26cecb7d04bbba04c/connector_native_tests/nginx_catalog.py) selects exactly the existing `deny_header_marker_403` and
`deny_with_alternative_status` YAMLs. Original GET targets, `X-Modsec-Smoke`
values, canonical no-CRS preamble, rules, normalizers and expectations remain
unchanged: HTTP403/audit1100001 and HTTP429/audit1100002. No correlation header
is added. The planned original native ID remains `ngx-workerPID-sequence`;
trusted access method/URI/PID records join it to the observed nonroot worker.
For429 the engine requests `rate_limit`, while NGINX's actual host action is
`deny`. Buffered P2 and every other selection are refused before artifact or
lane preparation.

This explicit H1 consumer reads unchanged `PASS_NGINX_H3_BUILD_REVIEW`
provenance for stock1.31.11/1.30.9 and physical Rust1.100.1/1.90.0. Closed
host/module/libModSecurity3.0.19 hashes, selected ABI inputs, compiler hash and
actual compiler/ELF/loader/production logs must agree. Original build producers
remain Parent `be9a4b144c297ddb9baaf6a9e0305df4d6934b61` and Framework
`693762adbee28d6df357afccbd3c3d0a6917fcad`. Their H3 profile and historical
Framework fingerprint are retained. The current H1 caller captures and rechecks
its own separate Framework source binding. Root Rust fingerprint must remain
`13d404008b8c63cacbb929d60170abf32d2518a7d64dd8ec68bd0983a3074098`;
the different Main fingerprint cannot reuse these build reviews.

The explicit entry `python -m connector_native_tests.nginx_catalog` requires
`ON_DEMAND_TESTS=1`, profile `nginx-rust-native-h1`, both repeated `--case`
arguments, `--build-review`, its exact `--build-review-sha256`, explicit
`--nginx-version`, `--rust-version` and an external `--worker-parent`.
Three historical reviews contain the original build-receipt SHA without its
path: `--original-build-receipt` must supply that path and match that authentic
SHA. An embedded path, when present, must also agree exactly. No old review or
missing hash is fabricated. This consumer never calls Cargo or rebuilds a host.

The source enforces the root-master/nonroot-worker/path preflight, private
original audit output, TCP-only readiness with zero HTTP requests, full client
body/framing checks, zero P1 origin dispatch, original Common hash chains and
one normal P5 cleanup per transaction. Extra native transactions fail; an empty
non-HTTP TCP access record is counted separately. Every host/controller or
cleanup failure returns1; forced teardown cannot pass.

- [x] New caller and32 source-only units;17 unchanged infrastructure units also
  pass (49 total). Initial RED assertions and unchanged-test GREEN are retained.
- [x] The four authentic build tuples pass read-only admission. A real new
  producer binding is registered through the unchanged official author:
  126 Framework plus311 Root inputs,437 references for each of14 executions.
  The default75 selectors/98 cases, identities/groups and protected pins stay
  unchanged. The official archive now retains10206 definitions in767 sources.
- [ ] New original-case H1 host runs and independent runtime review. This caller's
  host/HTTP evidence is `NOT_RUN`; existing H3 runtime receipts do not qualify it.
- [ ] Full H1/profile/migration acceptance, including remaining corpus, buffered
  P2, worker/reload, differential, fault and load requirements. Overall full-profile
  acceptance remains0/10; coverage is `NOT_RUN` because the owned tool is absent.

This checkpoint performs no native build, host, H1/H2/H3 rerun or full-profile
promotion. All existing history and open criteria remain; later Reader commits
are not new runtime qualifications.



#### Retained H1 preflight block and fixture permission fix (2026-12-29)

The first public original-case CLI at Parent `bb9ad70d9ea4b1885654b0455a562bcedcbb738f`
and Framework `aa535c7c1458bb5b581a79aa49f313b9a70a1c45`, selecting NGINX1.31.11
and Rust1.100.1, returns1 after the fresh execution-context preflight returns77:
`worker_read_denied` for the harmless `allow` fixture. Root identity, mapped
UID/GID65534, identity transition, capabilities, chown, state write, all four
private-path deny checks and the port probe pass. Host-version, ELF-producer
and SDK-loader metadata stages also pass. No NGINX master/worker, original HTTP
request or native transaction starts. The origin fixture thread and worker
projection are removed, the CLI process group is gone and both observed ports
have no listener. The remaining three cohorts are `NOT_RUN`; there is no retry.
The retained public failure receipt has SHA256
`0d600b0de2fbbfbbd12018c4ef1b6f3b54aa4d8214babe5a0a65da0dd4702c33`.

The source keeps `umask0077`, but `mkdir0755` alone creates `www0700` under that
mask. The removed runtime projection cannot be measured after cleanup; this
cause is derived from the source and actual launcher mask. A new source test
runs the real `execute` filesystem preparation under0077 and0022 and intercepts
the unchanged preflight before any host start. Its real pre-fix0077 assertion
observes0700 instead of0755. Exactly one statement, `docroot.chmod(0o755)`, now
sets the declared public static directory mode after mkdir. It contains only
`allow` with bytes `ordinary-response\n` and mode0444. State remains0700 owned
by65534:65534; the runtime/audit directories remain0700, rules/config/audit/events
remain0600 and the global mask and every preflight/isolation check remain exact.
External command metadata, networking, the origin thread and host launch are
intercepted in this source-only test; projection preparation is real.

The identical RED/GREEN test bytes pass both masks. All32 prior catalogue and17
infrastructure method bodies remain byte-identical; the complete focused suite
now passes50 methods. The official author refreshes only the real caller digest;
126 Framework plus311 Root inputs still give437 references in all14 unchanged
executions, with13 core/1 offline and default75 selectors/98 cases unchanged.
The official archive now retains10207 definitions in767 sources.

The historical13-file source snapshots, first preflight block, earlier private
mode-comparison failure,128 old H3 raw files,28 old H3 failure files,6034 sealed
target files and519/504 original stock source members remain retained. Rust
source fingerprint `13d404008b8c63cacbb929d60170abf32d2518a7d64dd8ec68bd0983a3074098`
and the original ELF/compiler/SDK identities stay unchanged. The new caller and
12-file source checkpoint receive fresh source hashes; older snapshots are
historical provenance, not substituted current sources.

- [x] One-line fixture permission fix and source-only RED/GREEN regression.
- [ ] Independent source review, source checkpoint/Canonical and a separately
  authorized single retest. This source fix performs no native or HTTP run.
- [ ] Original-case matrix and full H1/profile acceptance; full migration remains
  0/10. No Rust/SDK or C fix, production qualification or coverage percentage
  follows; coverage remains `NOT_RUN` because the owned tool is absent.




#### Original NGINX HTTP/1 cases: requested Deny correction (2026-12-29)

The earlier catalogue wording that the original429 rule should request
`rate_limit` is superseded by this correction. The actual Rust emitter preserves
`DecisionKind::Deny`: both `engine_decision` and `phase1_intervention` request
`deny`, including HTTP429, and the host event retains `actual_action=deny`.
The separate host-dispatch classification of status429 does not change that
original engine action. The unchanged original YAML intervention and rule1100002
are deny. Only the two expected `requested_action` fields in this explicit
two-case caller are corrected; no generic RateLimit, Rust, Core or SDK code
changes. The original403/429 inputs, headers, rules, preamble, audit IDs1100001/2,
phase, status, PID/owner joins, FNV chains, event counts and normal-P5 guards
remain strict. The previous explicit public-directory chmod fix remains.

The retained execution history has three distinct results:

- The first public invocation was `BLOCKED77` at worker-read preflight, with
  zero NGINX masters, original HTTP requests or native transactions.
- The first Root Canonical invocation failed because child umask0077 made
  cloned public fixture files0600. A small real clone reproduced0077/0600 and
 0022/0644 with identical bytes; the subsequent Canonical v2 under0022 passed
  without a product or test-guard change. Both results remain retained.
- The separately authorized1.31.11/Rust1.100.1 retest passed preflight and sent
  the two original requests. It retained complete403/154-byte and429/170-byte
  bodies, both original body/audit assertions, six FNV-valid events and two
  normal P5 cleanups. It still ended `FAIL` on the incorrect caller expectation.
  No origin counter was retained in that failure summary, so `Origin0` and a
  lane `PASS` are unproved. The other three cohorts remain `NOT_RUN`.

The actual retest producers remain Parent
`38f93835b7ebf167b64beaf0a78b402f2693831b` / Framework
`c6cc483a7daaa454d7333c72d6df1535a070c643`; these later source-only changes do not
qualify a new host run. The43-file raw manifest has SHA256
`40db5cdbadde1889fd3ab1359b768d53c9d5a238cc692a2712984b6e8af190d0`;
the independent diagnosis has SHA256
`b70a91f7bfba84cf838b42e4bdd5d973f5f40f47da9e618f2922e29eb701a301`.
Master exit and owned process/projection/port cleanup passed in the retained
failing run. No native product bug or successful lane is inferred.

Two new source tests first fail on the unchanged caller: true original429 Deny
events are rejected, while changing both action fields to `rate_limit` with a
valid recomputed FNV chain is wrongly accepted. Identical new test-method bytes
then pass after the two-field fix, including negative checks of each event and
both events together. The synthetic helper now uses the original deny
intervention; two existing assertions follow that correction, while48 other
old test methods remain byte-identical. All52 focused source methods, Ruff,
syntax/import and official inventory/archive checks pass. The official author
refreshes only the real caller digest.126 Framework plus311 Root inputs still
give437 references in each of14 unchanged Rust rows:13 core and1 offline.
Default75 selectors/98 cases remain unchanged. The official archive now retains
10209 definitions in767 sources.

All eight readers retain their earlier bytes as history. Historical source
snapshots, both public failures, earlier private failures, both Canonical
results,128 old H3 raw files,28 old H3 failure files,6034 sealed targets and
519/504 original stock source members remain retained. Rust source fingerprint
`13d404008b8c63cacbb929d60170abf32d2518a7d64dd8ec68bd0983a3074098` and the
original ELF/compiler/SDK identities remain unchanged. This source-only step
performs no native/public-CLI/HTTP, Cargo/build or Canonical execution.

- [x] Two-field caller correction with genuine same-test RED/GREEN evidence and
  strict negative rehashed-action checks.
- [ ] Independent source review, new source checkpoint and genuine Canonical,
  then a separately authorized single retest.
- [ ] Original-case matrix and full H1/profile acceptance; full migration remains
  0/10. No production, heap or coverage qualification follows; coverage remains
  `NOT_RUN` because the owned tool is absent.




#### Verified original P1 HTTP/1 cases: four NGINX/compiler cohorts (2026-12-29)

All four bounded H1 cohorts independently pass: NGINX 1.31.11 and 1.30.9, each
with physical Rust 1.100.1 and 1.90.0. Two unchanged original YAML definitions
produce eight original case executions: 8 HTTP requests,8 native transactions,
24 Common events and8 normal P5 cleanups. Every run stores explicit
`backend_requests=0`, `origin_observations=[]` and `origin_errors=[]`. Across
the four runs, readiness uses 4 TCP connections and 0 HTTP requests/0 native
transactions. This completes the limited original-P1 H1 matrix described here.

The actual H1 runtime producer pair is Parent
`8d948212dbf70b5ef9314fb3c86cbba02948747f` / Framework
`32bca75a6332eced7afbf480b2e6c8e04f557b93`, with Rust-source fingerprint
`13d404008b8c63cacbb929d60170abf32d2518a7d64dd8ec68bd0983a3074098` and caller
fingerprint `47349ebeec6ec2b484448dadbca06e959acc008a5f6f31166394598d1a20e4c4`.
The four original H3 builds remain at Parent
`be9a4b144c297ddb9baaf6a9e0305df4d6934b61` / Framework
`693762adbee28d6df357afccbd3c3d0a6917fcad`, whose Framework fingerprint is
`fdfa3cabc43f392ff7fa183c9b0fd04a2109a8c761787f4e42d5b780dc4d8160`. The
unchanged original build proofs and immutable ELFs are admitted separately from
the current H1 caller closure. They retain profile `nginx-rust-native-h3`; H1
host qualification comes from the actual new runs. Original receipts retain
Cargo `fresh=false`; these H1 runs perform no module rebuild or Cargo execution.

Actual physical identities and H1 summaries from the four-row aggregate:

| NGINX / physical Rust | Compiler SHA256 | Host SHA256 | Module SHA256 | H1 summary SHA256 | Original H3 build-review SHA256 | Original build-receipt SHA256 |
| --- | --- | --- | --- | --- | --- | --- |
| `1.31.11 / 1.100.1` | `4b5fa0c9e8728ad557ac46724cfeee63b8e5849dd3c3e93f9f21ff32967730df` | `24873f5a82f630fa8bd29319aca2fc6926846e84b306a9bfab74d7827097c044` | `f294fd5ee00f347ce4dd99bedcefedd4bba404620ec02aa7a469b7e8749bf997` | `5fef9ee1d72c2004ad584781b79996eff91be8922a5652524bf19376646d5843` | `d785665a791caff7efa9c14f3083302e875c1655f63b7c6a335d2e5a24cdc282` | `dbc34d0624901a1d2f7a307a9649fd97c885b8cf0ef3641fc9bb83eaf6fc2f91` |
| `1.31.11 / 1.90.0` | `e6abf55ab1859e7c990be77fd593f51661ea99fb2fde626ae9f4108aaa34e7fa` | `24873f5a82f630fa8bd29319aca2fc6926846e84b306a9bfab74d7827097c044` | `76ea2917b1b7a3c5ad132c8cff4509ec25112578145509be0eb1db054090fca1` | `58a404be085c72d76b788e2e9ae6ff726f5d33eaa8592b599cfc3db6a282fa4a` | `9848c9bea93ed773618460fb97ec8d7b5f74eadf1490169285b654637bf7c2c0` | `8cc0634e534575b1b7f2ad029b67dab154d8d292ac10fab7bf2a23e8599a624d` |
| `1.30.9 / 1.100.1` | `4b5fa0c9e8728ad557ac46724cfeee63b8e5849dd3c3e93f9f21ff32967730df` | `cd5e3032d61514f193a19ce873f0ca5443817757e1ac07013f5572ae040fe57c` | `55a2eda2249758f6c884deca4dbc4eb34944d085aaf4003f317d083e24e18783` | `fe6c5098c658534bc848b76274a7a357e245780f354d2b04362d39bdc63b2d79` | `d9bea36e2d2cd6d085232b06996e26f06645812f93e3ae62f67d1252ada8cc7e` | `dc88f68a8b7211e05fb3a8a0bf2a5c0a3616a90e99632a2034bb9093e382ed1c` |
| `1.30.9 / 1.90.0` | `e6abf55ab1859e7c990be77fd593f51661ea99fb2fde626ae9f4108aaa34e7fa` | `cd5e3032d61514f193a19ce873f0ca5443817757e1ac07013f5572ae040fe57c` | `5b14c35b81cf168e161677446b6dfef994aa0bf490a6d5702f68980783b581f7` | `74453262ab681e35e73e2edb988e15ef4994205d8a92c079e122ebd3baef2558` | `62d13ff841cd80e0049ae67aad8cd7b6507b092d1a2136a78aa61ad1489a5132` | `53ddbc0dba119e8fb57d31e5e1f0ea8fd26fb6b902e98b816727a5aefb0d0588` |

All four tuples use libModSecurity3.0.19, SHA256
`57ac2eae5b21603213cd853d141287410847b4e114e6fda3004bbba8671da298`. The
first d785 build review contains `root_review.build_receipt` and its authentic
receipt hash. The other three original reviews contain only
`root_review.build_receipt_sha256`. Their admission requires the explicit
`--original-build-receipt` path and checks it against that original hash; an
embedded path must agree with the explicit path. No historical review or
receipt is rewritten, relabeled or supplied with an invented missing property.

Both `deny_header_marker_403` and `deny_with_alternative_status` keep their
original method, URI, headers, rules, preamble, expectations and normalizers.
No correlation request header is added. Their audit rule IDs remain 1100001/2,
with actual statuses 403/429. Both original body/audit assertions and the
unmodified Common FNV/original-event verifier pass in every tuple, including
`requested_action=deny`, `actual_action=deny`, real PID/native-owner joins and
one normal P5 per original transaction. Complete client bodies are retained
and reported separately by host version; both compilers agree within each
version:

| NGINX | 403 body bytes | Complete 403 body SHA256 | 429 body bytes | Complete 429 body SHA256 |
| --- | --- | --- | --- | --- |
| `1.31.11` | `154` | `a2ca9c630b7725f33a632bf563da396cddbb1f8648721b238113eba2e4504769` | `170` | `b9c46004d604647f8b496fe6cd93c83e3e1d55fae9d62e7b601f98a2c8e558d2` |
| `1.30.9` | `153` | `206c2f0b4ecdda6c36ff9efabe0f84440f887763a7d8d52ad9554551a28a890a` | `169` | `5c82cd249b6095493c8dbdf5b8dcbf79c09f392f76ea086f62ca691129bf11e6` |

Each tuple passes 14 unchanged same-context preflight checks. Four actual root
masters and eight observed, executed workers with UID/GID65534 are bound to
the runs. Load maps are retained only on the master side, twice per tuple,
matching the selected module and SDK; separate worker memory maps were not
collected. All four masters exit normally with code0 and no forced shutdown.
The 12 native PIDs, owned CLI process groups, origin threads and worker
projections are gone; all 8 observed listener ports have no LISTEN entry at the
independent review cutoff.

Independent first-run review SHA256:
`6e15bebf733b7b62ee0abb3e186265dc7d66ffeca00cddb239ecaf9badc70175`.
Independent remaining-three review SHA256:
`b55ae7bd61776cd3b65425a9d577e872500c2bd98edb659204f910de7477cd40`.
The actual `aggregate-four.json` has SHA256
`cb30d601d722069590f601aa6b3e7ce4a855d5417b3d97fbe74277bcbbef80ff`.
The first package retains 40 raw files; the separate three-run package retains 94.

The source checkpoint retains 52 passing focused source methods and genuine
RED/GREEN evidence. Independent source review SHA256
`d589716bccc79fd2c0350bbd058b98926752501f504691a478163dec7c42b1c7` confirms the
two-field caller expectation fix and preserved guards; Rust, Core and SDK
behavior is unchanged. The actual current-head Canonical passed, log SHA256
`e4634ceb4c0fcd5d2e98ccebece206a4e1ed94661c5086fb4ed4b6e9118b4a94`.
Normal fast-forward source publication of both exact 8d/32b checkpoints is
retained with SHA256
`bb460a2074f9f660544b9052b5db1d29e8167d00d05b70ee852457c95ad6def7`.
These are retained source/canonical/publication results, not tests rerun for
this reader-only addition.

Earlier results keep their original status: the 37-file `BLOCKED77` preflight
started0masters/0originalHTTP/0 nativeTX; the 43-file requested-action lane
`FAIL` retains its partial HTTP/body/audit/FNV/normal-P5 evidence but lacks an
origin counter and does not become an `Origin0` or lane `PASS`. The earlier
Canonical clone-fixture failure under 0077 remains `FAIL`, alongside the
subsequent genuine 0022 pass. Historical 13/12/12 source snapshots, 128 H3 raw files,
28 H3 failure files,6034 sealed target files and 519/504 stock source members stay
retained with their original producer boundaries. All previous reader bytes
and open requirements remain as history; this section updates the current
status only for the two original H1 P1 cases.

- [x] Four version/compiler tuples independently PASS for the two unchanged
  original H1 P1 definitions and eight executions.
- [x] Original assertions, source/artifact/receipt identities, native ownership,
  FNV chains, normal P5, Origin0, readiness0HTTP and cleanup are retained.
- [x] 52 source methods, actual Canonical, independent source review and normal source
  publication are retained.
- [ ] Full H1/profile acceptance, P2, complete effective configuration/dependency
  closure, load/reload and heap analysis remain open. This milestone performs
  no H2/H3 rerun.
  Full-profile acceptance stays at 0/10; coverage remains `NOT_RUN` because the
  owned tool is absent. This milestone does not qualify combined Main. Later
  reader/integration heads require their own admissible source binding and do
  not establish a new host run. This documentation step changes only eight
  readers, runs no native/Cargo/source tests and leaves guards, default
  inventory/archive and version pins unchanged.


### lighttpd original P1 catalogue source integration (2026-12-29)

The combined Main source tree now carries `connector_native_tests/lighttpd_catalog.py` and its reviewed producer
tests. This integration preserves all existing Main Apache/MPM, HAProxy,
Traefik buffered-action and NGINX H3 code, reader text and open requirements.
The two lighttpd preparation hooks retain all previous execution statements
in order; no validation or runtime guard changes. Main keeps its 126 existing
Framework sources and 316 Parent paths, adds the two real catalogue callers,
and therefore declares 128 Framework plus 316 Parent inputs in all 14 unchanged
Rust rows: 444 references each, 13 core and 1 offline. Default 75 selectors/98 cases
and the recorded Framework/MRTS/version pins remain unchanged. The official
archive now records 10259 retained definitions in 769 sources.

The combined source integration passes 97 focused source methods, Ruff on 7
affected Python files, syntax/import, official Rust/default binding checks and
the official archive author/check. These are source checks. Native/HTTP/Cargo
runs are not part of this integration; Main Canonical waits for Root's new
checkpoint, and shared Rust compilation remains separately scheduled.

The following capsules preserve their exact original dated source, failure and
runtime sections from the frozen component reader bytes. Their smaller
historical source-graph counts and source-validation totals belong to those
recorded stages. Their qualified host runs retain the isolated producer pairs
printed in the capsules; later reader heads and this combined Main do not
inherit a new host qualification. Full-profile acceptance remains 0/10.

#### Original P1 catalogue source candidate (2026-12-29)

The Framework now provides an explicit `connector_native_tests.lighttpd_catalog`
caller for separate `--route stock` and `--route patched` original-case runs.
It preserves both original No-CRS P1 YAML definitions, rules/preamble, input
bytes, HTTP 403/429 expectations and audit IDs 1100001/1100002/messages. It adds
no request correlation header. Stock uses a fresh one-shot service for each
case and binds Core fallback `lighttpd-1` through the owned process/event file/
snapshot; patched joins its native response ID and host PID. Existing Stock
429 `rate_limit` and patched `deny` host actions remain distinct.

The minimal existing host-preparation extracts preserve all original statement
sequences and checks, including 12 patched configuration controls. Both routes
retain streaming body modes and refuse buffered-P2 cases before native work.
The [Framework native caller documentation](../../../modules/ModSecurity-test-Framework/connector_native_tests/README.md)
provides the explicit profiles, original paths, build-review/SDK/source
prerequisites and command. Default75 selectors/98 cases are unchanged.

This increment changes Framework callers and paired reader documentation;
Parent Rust, SDK, dependencies and version/pointer contracts remain unchanged.
The 43 focused methods (16 new/27 existing) pass, including original request
serialization, audit failure, event ownership/normal cleanup and one-shot
process sequencing. Native/compiler builds, hosted original-case execution,
canonical acceptance, independent review and publication have not run for this
candidate. Earlier host evidence stays at its original source pair. Coverage
is NOT_RUN because the already-owned environments lack `coverage.py`; no tool
is installed. Full-profile acceptance remains 0/10; stock protected attestation,
P2 buffering, Strict/late action, threads, reload and whole-heap claims stay open.

The two affected real metadata guards also pass: 45 focused methods in total.
Official Rust/default binding checks and archive generation/check pass with
125 Framework sources, 311 Parent sources and all 14 rows referencing the exact
436-source graph. The archive records 10181 available definitions/767 sources,
not executed WAF cases.




#### Stock snapshot expectation follow-up (2026-12-29)

Historical native evidence stays at Parent `a25c0906` / Framework `0ef8a501`.
The Stable Rust 1.100.1 patched original-case run passed with two HTTP requests,
two native transactions, six events, two normal P5 cleanups and zero origin
requests. The first Stable stock run completed all seven preparation stages,
both original HTTP 403/429 and audit 1100001/1100002 assertions, six events and
two normal P5 cleanups in separate sidecar processes. Its overall result remains
FAIL: the final 429 snapshot reports `engine_decision=rate_limit`, while the new
caller requested `block`. Both original failure packages, including the earlier
private `nlink == 1` assumption failure, remain retained without relabelling.

This source-only correction changes that one caller argument to `rate_limit`
for the original 429 status and `block` otherwise. The shared strict snapshot
verifier, original YAML/rules/requests/audits/status expectations, Stock
`contract_action=rate_limit` and patched host action `deny` remain unchanged.
Two genuine RED regressions exercise the actual Stock execution and snapshot
reader with the unchanged strict verifier; identical test bytes then pass GREEN.
A wrong 429 block snapshot remains rejected. These two source checks accompany
the unchanged 45 methods. The source graph remains 125 Framework plus 311 Parent
inputs across all 14 rows, with 75 default selectors/98 cases and 13 core plus
one offline row. No native/Cargo/retry or canonical run is part of this source
correction; historical patched PASS does not qualify its new source revision.
Independent Root review, checkpoint/canonical verification and a separately
authorized stock retry remain pending. Full-profile acceptance remains 0/10.




#### Original lighttpd P1 YAML results on both physical compilers (2026-12-29)

This dated result follow-up completes the two-case native milestone described
above. It reuses the unchanged `deny_header_marker_403.yaml` and
`deny_with_alternative_status.yaml`, with original rules, requests, headers,
expectations, normalizers and audit rule IDs `1100001` / `1100002`. Four passing
HTTP/1.1 tuples execute these **2 definitions 8 times**: **8 HTTP, 8 original
native transactions, 24 original events, 8 normal P5 cleanups and 0 origin
requests**. No request correlation header or readiness HTTP request is added.

All rows use external lighttpd **1.4.85** and libModSecurity **3.0.19**. The
physical compilers are Rust **1.100.1 (20ddd0171 2026-11-25)** and
**1.90.0 (1159e78c4 2025-09-14)**. Counts and PIDs below belong to each stored
runtime receipt; the earlier failed attempts are excluded from these totals.

| ID | Route | Physical Rust | Runtime Parent / Framework | HTTP / TX / events / normal P5 / origin | Body bytes 403 / 429 | Native PID 403 / 429 |
| --- | --- | --- | --- | --- | --- | --- |
| P-S | patched | 1.100.1 | a25c0906 / 0ef8a501 | 2 / 2 / 6 / 2 / 0 | 158 / 174 | 3763738 / 3764007 |
| S-S | stock | 1.100.1 | aa461499 / d5027f5b | 2 / 2 / 6 / 2 / 0 | 0 / 0 | 4122931 / 4123046 |
| P-M | patched | 1.90.0 | aa461499 / d5027f5b | 2 / 2 / 6 / 2 / 0 | 158 / 174 | 435859 / 436113 |
| S-M | stock | 1.90.0 | aa461499 / d5027f5b | 2 / 2 / 6 / 2 / 0 | 0 / 0 | 684098 / 684190 |

`P-S` retains historical Parent `a25c0906c2a6f3364c68b92a06cfd589e794a68e` /
Framework `0ef8a50196ae4429f529649d1ca7ee84160f97ec`. The other three runtime
rows bind Parent `aa461499b14e5b8c7e8fd3271985f55b9f864637` / Framework
`d5027f5b50d5215bb7958563667c3584e37ea74c`. Their shared Parent Rust source is
`8f7a86ff89853afa153a3ec6b0cbda1dcd2d2f5f7de03f77608a2d76ffbf8a13`;
`P-S` has Framework native-source digest
`94c602513205a940d6938d186020a75f8b3f49dc309a1f9df31b8be928618096`, while
the three later runtime callers bind
`9ecdb75afe8e872f88ef6c36f4e0f819c88dd210dd9ee502fb579555396b0d8d`.
The Stable Stock ELF was physically produced before the caller correction, at
the historical pair with the same Rust bytes; its later runtime receipt keeps
its own caller/source identity. This is not a new four-row qualification of
current Main or of a later documentation commit.

| ID | Selected ELF SHA256 | Build/production receipt SHA256 | Independent artifact review SHA256 |
| --- | --- | --- | --- |
| P-S | `1b155d7c6dd623bfc6cc84926f011b9c0bab0bfd21b3af0259b9a4aae50b4757` | `f726030c40177a0309924c31b4c8f18859fbf01196acba47f6f551177f54d4c7` | `81b5f69006c1f18af0b6f56531d1ffe8e9fcad784f75e3fa266f3cf1bb31db0c` |
| S-S | `5585359729bce8b8016452feac5032ae88fc20ef7f916d88cb7390d69a038b44` | `9bbe05930b040757f0bc6fa3e1a99c83eb03225dbcc70501922afc638cac2804` | `ee9a6df538782acf756863d81a1c232c6977ac6c76385902f6ed672a23577641` |
| P-M | `7e23b49ca180059d1bc51fd5e1dca58e771e5c22a16e61294c83923804c09011` | `68c13346aca8252c667b19c6c975fd0bd77070f0d0dc41bc70086dba405d9ff5` | `f351a36b6105668162ff225c16d66ed11541e862805c0212d9c0d9b70a59802d` |
| S-M | `fb7f834aba7b27bd65b48a417c1d080410d8f891f277109e755b805c84742e1a` | `eea0e4ac1a3604e236a675ca9ff13564640a9e2c4efba17ac356dfd4e140b515` | `0a1aa4abb2b0410bafef9d131e3de974075ae69c53ba8f84cfbe71dd7d6f3ed9` |

The patched build receipts are the actual ABI-2 build reviews. `S-S` identifies
the read-only metadata follow-up to its original Cargo production; `S-M`
identifies the one new Stock production result. Their independent artifact
reviews are separate from the unchanged Stock C-host review
`4311a9dd704881736d671f39935db836c676fba28a96503746d4034e336cafbb`.
All selected SDK libraries bind
`57ac2eae5b21603213cd853d141287410847b4e114e6fda3004bbba8671da298`.

| ID | Raw summary SHA256 | Independent raw review SHA256 |
| --- | --- | --- |
| P-S | `4f6823842174b7f10ef2bf5af959c52ba18217fb1270a3c56df569ee53c3bb77` | `4a1a6b6eea0eafcdeb09a7b9dfd67972c3d4d404a53f9473599b76b38433a7cb` |
| S-S | `e4c94a82f3e127fcc643eaada3da7eef2a4406eb88a9fc024d47df921e547851` | `dd8feb74dc32220c09e3b95f053e77748fa9bf9448639266bebfe3456d618980` |
| P-M | `b33e46e2caab6dd0b9d81dea684626415310a936cde8373accf042b5966f10b5` | `7c7d62bef2a0a2f57ffb262bf3834975ea7147c5d21f4e666d308e8fc904bebd` |
| S-M | `b505e146d3e4f3714110db53eb3be540706e144868f273723c40836b8e6fecbf` | `46d76339540633cd8c18b0ab9c6adef47098ac9574a98eaef0bdc11cb3d6d4c2` |

Patched receipts retain the full **158 / 174-byte** bodies; Stock retains both
complete **0-byte** bodies. Original body/framing/status assertions, audit
messages/rule IDs, exact materialized rules and native FNV chains pass. In Stock,
`lighttpd-1` is local to each separate one-shot sidecar process: correlate the
original method/URI and case through its actual PID, event file, receipt binding
and individual schema-2 snapshot. Never join repeated IDs across these PIDs.

| ID | Original status | Native owner PID | Native TX | Individual snapshot SHA256 |
| --- | --- | --- | --- | --- |
| S-S | 403 | 4122931 | `lighttpd-1` | `79b8583eb23a981ad24b0b36104bfb6ac13423bb18b77360509b5fb0f8f70098` |
| S-S | 429 | 4123046 | `lighttpd-1` | `269fc069eb253375f5a55f04d7a45f5601741050ddd98c2fbfddf83f6d4b5f3f` |
| S-M | 403 | 684098 | `lighttpd-1` | `9101fb5e0dca9e87b8e91530189402ae75662c41e67f920c90310a76d859a067` |
| S-M | 429 | 684190 | `lighttpd-1` | `7143b02c0df2e41c61ba7124e06253b8432301908f98b61602f7085a9c8485c5` |

The Stock 403 snapshot is `engine_decision=block`, `contract_action=deny`; the
429 snapshot is `engine_decision=rate_limit`, `contract_action=rate_limit`.
Patched native host actions remain `deny` for both original statuses.

The independent four-row aggregate
`3cc61e107fa132a220827bb0278532db6fcaf292824e74583957696867ffc343`
records **404 physical comparisons / 337 files**, including all four raw
manifests and existing original-assertion/FNV/audit/rules/snapshot readers.
Primary Stock MSRV review
`46d76339540633cd8c18b0ab9c6adef47098ac9574a98eaef0bdc11cb3d6d4c2`
retains source-read cutoff **2026-12-29T11:45:54.904735Z**. The aggregate is a
read-only review of recorded exchanges, not another native run.

Stock MSRV production took **17.517s**, with **4** actual compile lines. Its
subsequent public CLI executed both unchanged mandatory Cargo actions—service
`build --locked` and the exact `engine_lifecycle` SDK-identity test—and each
actually reported **0** new compile lines. Patched MSRV production retains
**54** compile lines / **30.44s** Cargo time; its later mandatory SDK guard
compiled **1** unit and passed **1** test, with **17** filtered out. Reuse counts
are observed log facts, not an assumed cached result.

The retained source correction passed **47** focused methods and independent
source review
`83e8a76db784dadd821ea20091cbbf0ae2c1d4fb1e19cacdfd06edf73082f640`.
Its genuine canonical PASS log is
`e23d64d468c3936303d3c092bd1d4452b4ba1c6d2b48650d8a5b1e53ed924aee`
(**74.957s**); normal component publication is recorded in
`a846edceaf8dfb774faaa5c2d9615287a2e2caf6cc13d27ed6a3824dbb64dfcd`.
These source/canonical/publication checks are historical and are not rerun by
this reader-only update. Coverage remains NOT_RUN without an installed
`coverage.py`; no coverage percentage is claimed.

The original snapshot-expectation FAIL, private `nlink == 1` STOP, first MSRV
`PRIVATE_MONITOR_ABORT` from the ephemeral `.global-cache-journal` reader race
and private reader-path/schema failures remain retained. The **684** partial
files stay in their unchanged archive
`f97feab5fca108bb7d80040a57fdd25b23f0faa7d953c3a5b5b9e30fc9652cd3`.
No failed receipt is relabelled PASS, and no C/Rust/SDK defect is inferred from
those caller/observer failures.

Root closed the native window with
`69e6d9ea0f5416564a3ece97301d77e6450e736f1e3f7c7c5f6793760df90697`: owned
native/host/Cargo/CLI processes and sessions are **0**, actual owned ports are
gone, and no further Lighttpd start is scheduled. Root handed the serial Cargo
Home writer lease to Envoy. Only individual raw files and selected artifact
records are frozen; **the complete Home and targets remain unsealed**. Stored
live mappings qualify the recorded **UID0** execution context and PIDs only,
with no nonroot or general process-isolation claim.

All **38** recorded SDK bootstrap inputs retain their hashes, but independent
bootstrap reproduction remains unproved. The SDK still maps system PCRE
outside its full prefix, so complete SDK dependency closure is not established.
No code, guard, original case, default selection, inventory/archive or revision
pin changes belong to this result-documentation step. No new whole-Main, P2,
threads, reload, load or full-profile qualification follows. **Full-profile
acceptance remains 0/10**; the wider migration remains unfinished.


### Pinned Framework documentation-link follow-up (2026-12-29)

The actual Parent CI at `7fb2b3da` rejected a local link to the new Framework catalogue because the recorded Framework gitlink still selects `42f34b33`. The four reader links now name the immutable, already published Framework source at `45026f1319eb6585a6207ce26cecb7d04bbba04c`. The recorded gitlink and all validation gates are unchanged. The earlier 97 source tests, six doc targets and 83.096s canonical PASS remain bound to the `7fb2b3da` / `45026f13` integration checkpoint; this follow-up changes documentation links only.


### Funded Envoy composite gRPC pool, 2026-12-29

This dated continuation leaves every preceding CR byte and historical N=1 result
unchanged. The reviewed source-v3 snapshot is
`ec1e0982bb5618f1eecb3ceda6a8c4c096073167f888c85f91bf91798d651a59`,
on base `e3f7becb7230a2779f449b011cd9de7c96fa1b6d` plus ten declared source/test
files. This is a private source snapshot, not an invented published feature commit.

#### Implemented contract

Funded composite gRPC pools retain conservative Pi/Ti/Ai/Bi totals and reject
unfunded resolved counts before startup. A successful authorization and its
observer use the same actual ready slot and `mark_ready` generation. Canonical
decimal-string `pool_slot`/`pool_generation` accompany the unchanged opaque
`lease` and numeric Protobuf `version` value `1` in
`envoy.filters.http.ext_authz`. The first observer frame stays inside tracked
registration/global IO reservation and the original/idle deadline, binds the
worker share and is forwarded once. No token-owner search/retry/broadcast or
parent native TX is introduced. Native one-claim/TTL/P5 ownership remains in the
child, distinct from global/worker body/frame wire permits; IO weights do not
measure native heaps/RSS. Explicit N=1 and the unset worker-count path remain.
HTTP pools remain rejected. `auto` uses its actual resolved-count funding checks;
funded auto>1 is implemented but not runtime-qualified by the N=2 evidence.

#### Observed validation and preserved failures

- [x] Genuine baseline guard RED remains retained. The later actual Protobuf
  value-literal `E0639` compile FAIL also remains; existing `crate::string_value`
  and `Struct::default` correct construction without changing routing/ownership.
- [x] Green4 retains 38 raw records and three exact Stable 1.100.1/SDK 3.0.19 pool
  PASSes: 8 original native TX, 39 independently verified FNV events, 8 normal P5,
  six concrete native child PIDs. Independent review reports 0 findings.
- [x] Stable regression plus its continuation passes 36 distinct selected tests:
  18 library, 10 singleton, 8 direct. Adding the three new pool cases gives 39
  distinct selected Stable tests; no complete workspace assertion follows.
- [x] Selected Clippy `-D warnings` passes in 73.970 s.
- [x] Physical Rust 1.90.0 passes the same 39 exact selected cases on source-v3:
  18 library, 3 SDK pool, 10 singleton and 8 direct. Compile PASS in 108.490 s
  (0 fresh/101 rebuilt); subsequent Clippy `-D warnings` PASS in 80.626 s,
  without a diagnostic. Stable39 plus MSRV39 is 78 executions of the same 39
  definitions; the three SDK pool cases per compiler remain separate from the
  36 regression definitions. The result below binds only source-v3/ec1e0982 at
  the E3-plus-ten-file snapshot, with no invented feature commit or proxy host.
- [ ] Coverage is **NOT_RUN**; no percentage is claimed. New physical Envoy
  proxy-host, load/multicore and full-profile acceptance remain open (0/10).

| Private receipt | SHA256 |
| --- | --- |
| `native-baseline-20261229/result.json` | `3da7d3d72aaee4452ce9c3bdc3fbc918b7556e9b96ae843bd5bcc6af71bc0599` |
| `green-run-3/result.json` | `a4e983ddb76c4b2b6df0b0729bd5e74d89acabb3c1cc7ccfd58e210f38b08d31` |
| `green-run-4/result.json` | `9139e03f77078dc4ef868f49cf6c096f15308293d2a47300ff1e886d4a4f85d5` |
| `green-run-4/raw-manifest.json` | `72c4abbfc19f38f7b00e5861b14a38fc277021c3b25647d377cd0619e740c4e1` |
| `native-result-review/result.json` | `72c6eddad611828427fef35aaa52a766db3d8f92c0cb8c62f404bb24a33410d1` |
| `stable-regression-1/result.json` | `25a0937a7d36e9b9071673c4f12acd441abb51367a1bb7b844be7cd28e3ab05f` |
| `stable-direct-continuation-1/result.json` | `6adef3c3d8b12e29cecb33a974654933601e452cd6eec6ab4393ac554bf59c67` |
| `stable-clippy-1/result.json` | `eec630e2e44ea8e335fe3ae4658fc0b83213f4a67459f2059ab2ce0bf61268f9` |
| Root physical Rust 1.90.0 result, source-v3 | `7be51b8c173122cf3073ff6991fdb21e866274bdcda5cc18fc56f8d05e0556ef` |

Native child identities are established by successful fixture exe/SDK/socket
assertions and saved start/cleanup markers. The slow sampler is not a complete
OS census. Independent `0500`/nlink1 ELF copies retain the tested images; the current MSRV
target and Home remain unsealed after the recorded Stable disposition below. Historical Envoy 1.40.2 host evidence keeps its
original source/artifact pair and does not qualify this new source.

#### Final test-runner, artifact and metadata binding

The existing `ci/tools/run-rust-tests.sh` now exports its already validated
`OUTPUT_ROOT` as `TMPDIR` only when `${TMPDIR+x}` is empty; caller-provided
values remain intact. `sh -n` passes. ShellCheck has only the same two existing
SC2016 information diagnostics before/after, with no new diagnostic; this is
not an unqualified ShellCheck PASS and no warning was disabled.

The SDK tests used source-v3 without an initialized Framework/MRTS. After the
MSRV/Clippy terminal, Root moved the prepared Framework worktree into the actual
nested layout with all six metadata files unchanged. MRTS remains uninitialized.
Four Rust paths are locally registered: 320 Parent + 128 Framework, 14 rows
with 448 references each. This is metadata integration, not additional
host/caller qualification. Without `--product-contract`, the legacy CLI selects
the C contract and fails in the Rust product on 154 missing out of 234 old
Parent paths. Default bytes and 75/98 remain intact; explicit complete Rust
admission follows the checkpoint.

Nine independent `0500`/nlink1 copies retain seven Stable and two MSRV ELFs.
Root released only the new task-owned unsealed Stable Cargo target after
verified copies and a complete 2093-entry manifest; receipt
`5e3fa7237e778c8ab056d644ad1309eafafd6da87a636c78d58ed22d65c7ff0e`.
The MSRV target and Home remain unsealed. Retained test ELFs require the
original `CARGO_BIN_EXE` path restored from the matching product image and the
recorded SDK environment for replay.

| Rust | Product ELF SHA256 | Pool-test ELF SHA256 |
| --- | --- | --- |
| 1.100.1 | `255ef711cf20e0ef931e2890413b23a52f17d0357e24d14d9859fab6675e82cf` | `9549bb9d5145e93395d63339a6d2c28d6aa07d710b45a0a007dbb04e533b00ac` |
| 1.90.0 | `c2d8c9bacbd4e24d1b228e1d37c9c2cecc210ac08b1bbeea7d46b0caf6753b27` | `bc6b2a3960be204aa73358d244e24a5accbbf67fc55068bba245394d32738564` |

MSRV raw manifest `257ab4cb22e0e79e962777619e1430d53351899fe24defcd399526485e59ffae`
with 285 physically checked records and Root artifact retention
`2b5b23635e93cbb983ac197c728e23e98b7a4c39ed79a27ead9fba9070285c99`
remain distinct from the earlier Stable review. Docs, commits and source
checkpoints do not establish new Envoy proxy-host or complete profile acceptance;
0/10 remain open.


### Bounded Envoy composite gRPC/H1 host evidence (2026-12-29)

The actual runtime source pair is Parent `028f61494071637d7862c1df55f1aebba7a83b51`
and Framework `dceec0249dc9c973864efd9d230f79a6c1435eea`, with SDK 3.0.19,
Envoy 1.40.2, physical Rust 1.100.1 and 1.90.0. Each compiler ran the two
existing public CLIs with explicit `engvoyext_proc` / `ext_authz` / gRPC /
`--engine-workers 2`, downstream and upstream HTTP/1.1 TLS.

| Per compiler selection | HTTP | Pools | Native TX | Common events | P5 cleanup |
| --- | ---: | ---: | ---: | ---: | --- |
| Native controlled scenarios | 17 | 6 | 16 | 69 | 15 normal + 1 expected `transaction_error` / `error` |
| Ten unchanged original YAMLs | 10 | 10 | 10 | 32 | 10 normal |

Across both compilers: 54 HTTP checks, 52 Native TX, 202 Common events,
50 normal P5 cleanups and two expected Native-limit error cleanups. The
host-body admission cohort has two HTTP observations but only one Native TX.
EOS flags retain their actual per-transaction values.

Per compiler, 32 concrete children were observed/configured and 20 executed
transactions in original journals. Both children actually executed in the
four normal multi-request cohorts: `streaming-off` (8 HTTP),
`streaming-safe` (2), `streaming-strict` (2) and `buffered-off` (2).
Each original YAML starts a new pool; its single transaction does not prove
that both children executed. Original journals remain separate, with each TX
owned by exactly one child and its original FNV chain. Sources and the bound
32-artifact manifests stayed unchanged; shutdown was unforced and left no
owned process or port.

Both compiler producers and both public CLI selections passed. The independent
Stable and MSRV reviews of their 273 raw files each passed with zero findings.
Native17 retains actual original validator/client observations, without saved
raw HTTP body bytes. The ten catalogue bodies and audits were replayed from
their original files. Owned-process/port checks are bounded to the recorded
identities; they are not a full OS census.

The separate source/SDK evidence remains 39 cases per compiler plus both
Clippy checks; the caller at Framework `dceec024` has 23 unit methods.
Apache's component checkpoint `3342d1bb8293c433705aaa6ebb01c840e0cebf7b`
contains 49 source-unit definitions: V1 ran the complete 48-method selection,
then V2 ran 27 Apache methods while the unchanged Shared22 were not rerun.
That checkpoint's genuine Rust product admission, 17 infrastructure methods
and Canonical passed. Its earlier pre-checkpoint Exit2 remains historical.
The original Apache P3 host case remains `NOT_RUN` / `NO_GO`; its required
origin request and separate readiness have not been newly executed.

This qualifies only the recorded explicit two-child gRPC/H1 selections.
The earlier source-only `NOT_RUN` and pending-checkpoint paragraphs retain
their historical cutoffs. The integrated Main sources/readers are not a new
Main host run. Auto greater than one, HTTP pools, H2/H3, reload and load
acceptance remain open; Main/full-profile acceptance stays 0/10.

| Retained evidence | SHA256 / status |
| --- | --- |
| Stable 273-file raw manifest | `5676d5b2207ca846313b97c1aaeda4997b246eab2e8aff64fe3011952cb1900e` |
| Stable independent host review | `40ca509846fdc317b7cc423cb8491d73c5213ae526993584e7efe67ddc8529e0` |
| MSRV host producer result | `1ed1324880dc22f50e8e182201e418dbbf9a4269e0d7965c41c5cd8ac640e185` |
| MSRV 273-file raw manifest | `6f6d6b27df5515d0ceb64a73e5072abe6fd74b7b81e96f54ab6145e88a2202da` |
| MSRV independent raw review | `c13633fd53aed3c0f44fd0e16da4237fa5522aadd7692994dbd2e82c49393b4f` |
| Apache3342 product admission log | `e2da4fb743347c9286b00f54a822c8d19ea2a8e2a457de111f6eb7f3fdf1eb06` |
| Apache3342 Canonical log | `3711a0f64871b1504684030d6bbecf462e362750c0d4364f28c27212aa209bab` |

The independent MSRV review confirmed 116 PID/birth identities, 32 groups and 50 subsequently closed ports. Two private replay-reader corrections (blanket EOS and a renderer before startup) remain separate from the actual Native PASS; they count as neither Native FAIL nor new product tests.


### Subsequent Apache original-P3 qualification status, 2026-12-29

The later component source pair028f6149/fe22adf1 passed genuine Rust
product admission, 17 infrastructure methods and Canonical. Its focused
proxy regression first reproduced the original URI duplication, then all
28 Apache unit methods passed with the corrected capture/backreference.
The original YAML, rules, expectations and the earlier404 evidence remain.

The second actual Prefork/Stable run produced the required client403 and
exactly one original backend GET; its original case assertions passed. The
public native caller still returned **FAIL**: the access log reports263
body bytes while the retained complete client body contains239. Original
FNV/grouping/case-assertion replay passed, but the strict host/client byte
join did not. No additional Apache host PASS or full acceptance follows.
Both failed runs and targets remain retained, with unforced cleanup and no
owned process. No new run or relaxed byte assertion is inferred here.


### HAProxy SPOP retired; HTX retained, 2026-12-29

The user explicitly removed HAProxy SPOP/SPOA from the active product and
Framework. This changes the migration scope from ten to nine profiles; full
acceptance remains **0/9**. It does not mark the former SPOP work complete.
Historical source-bound evidence and earlier results remain unchanged.

Parent removes the two SPOP binaries, their Rust codec/agent/diagnostic modules
and the exclusive legacy C agent/runtime/backend/configuration/test files.
The native HTX filter, mapper, binding and shared Core/MRC1 contracts remain.
The HTX builder now always links the genuine direct engine and explicitly
selected native SDK; `--direct-engine` remains a compatibility alias. Build
and smoke entry points select this HTX route. The C/Rust registries contain
nine profiles: HTX keeps id3, retired id4 stays reserved, and all later IDs
keep their values. Current EN/DE guides describe HTX only; dated checkpoints
are explicitly historical. The dependency set and root Cargo.lock are unchanged.

Observed checks on physical Rust1.100.1, offline/locked:

- Registry regression: genuine RED with two failures, then two passing tests
  for nine entries, stable IDs and rejection of the removed name/adapter.
- All547 Core library tests pass. The first run failed eight Unix-socket setup
  checks with an overlong task temp path; its539/547 result is retained. The
  rerun uses a fresh short private external temp directory and changes no
  product guard.
- HAProxy default library:3/3 tests, including both actual native-SDK lifecycle
  tests, pass. Mock selection:3/3 pass. Strict all-target HAProxy Clippy passes.
- Cargo metadata has no HAProxy binary targets. The first HAProxy compilation
  was stopped at the declared cache bound; a fresh passing storage preflight
  authorized bounded continuation. No failed/partial run is counted as a pass.
- Changed Rust formatting, Python builder syntax/style and source wiring checks
  pass. These library/source checks are not a fresh native HTX host receipt.

Framework inventory remapping, current-source admission and separate delivery
are in progress at this checkpoint. The actual HTX host rebuild/run, native
feature tests, MSRV verification, broader protocol/worker/operational acceptance
and current-head CI remain separately required. No manual scanner campaign,
security deepening, dependency upgrade, production-pin change, gitlink update,
MRTS write or merge is part of this source checkpoint.


### HTX-only build verification and preserved CI recovery test, 2026-12-29

The published Parentf677 HTX-only component now passes an actual fresh stock
HAProxy3.2.28 build on physical Rust1.100.1 against the unchanged3.0.19 SDK.
The builder was deliberately invoked without `--direct-engine`: the resulting
receipt records `native_engine_feature=true` and the real selected SDK digest.
All13 native-HTX/engine feature tests and strict all-target feature Clippy pass.
Development/test debug symbols alone were omitted to limit the task cache;
debug assertions, overflow checks, compiler warnings and product validation
remain unchanged. This is build/library proof, with no new host HTTP receipt
or MSRV/full-profile qualification. Build review SHA256:
`40f65644756b2b070e91c1ab0dc7e4ed591f12baede48c5360fe42ae1386dc49`.

Main additionally preserves the earlier reviewed Envoy test-only correction:
`composite_expired_pending_lease_cleans_original_state_and_recovers_capacity`
waits for the native owner cleanup and released capacity within its existing
five-second deadline. It retries only ResourceExhausted while recovering the
slot; every other error still fails. Original TTL, worker/capacity limits,
exact transaction/cleanup assertions and production source remain unchanged.
The old Stable CI failure is retained. The complete19-method local/CI rerun
is pending fresh source/budget binding; the change is not recorded as a
current-head test PASS. Parentf677 host/build evidence does not qualify Main's
additional Envoy test source. Existing required CI gates remain independently
applicable. Full migration remains0/9.

### Observed HTX build and original-case checkpoint after SPOP removal

The new Stable build on physical Rust1.100.1 uses stock HAProxy3.2.28 and the
existing libModSecurity3.0.19 SDK. The builder is deliberately invoked without
`--direct-engine`: the resulting review records the native-engine feature and
the actual SDK, host and Rust static-library digests. All13 retained native
feature library tests and strict all-target Clippy pass. The newly checked-in
direct-HTX example loads successfully in that host. These observations verify
the retained default build/configuration path.

A separate unchanged-source development pair, Parent
`ee4b14d4cf24c88e77db7bf98bdde952d56c8255` and Framework
`6173eb194dd13cbad202819822109989d310e6a1`, passes genuine source admission and
Canonical. Its actual original-case caller then passes both existing P1 cases:
the client receives403 and429 with the corresponding original audit rule IDs.
The first attempt stops before host startup because the SDK path variable was
missing; that failed result is retained. The corrected environment proves SDK
version3.0.19 through the existing lifecycle test and runs the existing caller
without changing requests, rules or expectations. The caller returns0 after
25.459 seconds; its raw/source/artifact/cleanup readback is a separate step.
This is evidence for those two cases and that exact source pair, not a complete
HTX profile or newest-Main qualification. The reviewed build digest is
`40f65644756b2b070e91c1ab0dc7e4ed591f12baede48c5360fe42ae1386dc49`.

The remaining14 mixed Framework test modules and source inventories are now
reconciled. The portable contract target passes29/29 tests and preserves the
legacy five-connector aggregate's explicit unavailable HAProxy cell. Default
remains70 executions/92 cases; the actual direct-HTX configuration adds one
Rust product source, giving312 Parent paths plus124 Framework bindings,436
indices. The official authors/archive and17 infrastructure/5 setup/9 retirement
tests pass. Independent final source review has no findings. The exact current
HTX action amendment retains immutable action anchors and gates. There are no
new blanket skips or transferred SPOP results. Full acceptance remains0/9;
broader host/MSRV/protocol/operational work and independent current-head gates
remain open.

During Rust-branch integration, the NGINX body-ready boundary now records its
entry phase before callback work. If the synchronous Starting callback unwinds,
it stores failed/status500/Ready on the original request context and leaves
finalization to the initiating access handler. The existing asynchronous
finalization and body-reader reference/resume path are preserved. No Rust borrow
crosses the callback. The bounded source review and Rustfmt1.90 fragment check
pass; compilation and current-head regular CI are pending at this commit. No
host error injection or new security assessment is performed. Full profile
acceptance remains0/9.

The authorized Rust integration now incorporates the normally merged updater
route from Parent628. The merge retains its official Master/Rust selection,
immutable Parent SHA and fresh-only Rust publication, together with this
migration's existing six-path production staging and retired compiler-guide
removal. The paired CI runbooks preserve the Rust build/test/evidence sections
and add the exact updater routes. Workflow Actionlint/ShellCheck passes. Rust
product source remains identical to659f7956, whose Stable/MSRV CI passed; the
separate official Framework pin/gitlink transition remains pending. No retired
C/Go/SPOP source or caller is restored. Full acceptance remains0/9.
