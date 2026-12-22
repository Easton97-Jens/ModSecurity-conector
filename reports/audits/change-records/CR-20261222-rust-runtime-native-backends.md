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
scaffold with an actual native module. Preserve legacy references and distinguish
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
worker lifecycle and paired crate guide; narrow Apache ownership/helper cleanup
with its scaffold status explicit; SDK/link metadata, pinned dependencies and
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

## Known limitations

Apache remains a native scaffold. Complete HTX/lighttpd/WASM and all external
service profile acceptance, E4 controller/CLI/private-binding/workers, broad E3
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
full-migration criterion; Apache native implementation is the next major package.

Final checkpoint review: Parent bilingual/path/link and Change Record checks
passed (237/238). Framework documentation, inventory and archive checks passed
(239/236/240); only one existing active-inventory source digest changed and
default selection/membership stayed unchanged. Additional archive entries are
on-demand guards. The user's follow-up requests a complete fresh version audit;
newer available hosts are evaluated separately from this tested checkpoint.
