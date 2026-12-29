# Native Rust NGINX module

**Language:** English | [Deutsch](README.de.md)

The crate implements a native HTTP module using the official `ngx` bindings,
the shared Core Runtime and `modsecurity-rs`. The bounded H1 lane has loaded the
real module and exercised rule decisions, worker replacement and cleanup.
Complete host/profile acceptance and production readiness remain open. The
retained C connector remains the differential reference.

## Build against the selected host

The workspace selects `ngx` 0.5.1 and pins `nginx-sys` to the official ngx-rust
commit `1070e741708843c0b1c8fa740df7abf4e0c89e3f`. Its bindgen 0.73.2 generator
correctly represents the tested NGINX request bitfields, including the stock
configurations below and the earlier canonical 1.31.8 configuration. A module ABI
must match the actual host's sources, generated headers, configuration flags
and patches. The version string and `--with-compat` alone do not prove this.

Select the existing external SDK with `MODSECURITY_INCLUDE_DIR` and
`MODSECURITY_LIB_DIR`; current validation uses the unmodified official GitHub
libModSecurity v3.0.19 release. The wrapper's API minimum remains 3.0.18.
Set an external `CARGO_TARGET_DIR`, `NGINX_SOURCE_DIR` and `NGINX_BUILD_DIR`:

```sh
cargo build --locked -p modsecurity-connector-nginx
```

The build directory must contain the selected host's `Makefile` and generated
headers. The result is `debug/libmodsecurity_connector_nginx.so` below the Cargo
target. Give different ABI configurations different target directories. Install
and select Cargo, a C toolchain, make, pkg-config, clang/libclang and the selected
host's development prerequisites through the approved environment workflow.
`LIBCLANG_PATH` selects an existing libclang when discovery needs it.

Without explicit source/build directories, the vendored build provides NGINX
1.30.4 for tests/CI. This is a separate host build, not a deployment ABI promise.
The crate exports the actual `ngx_http_modsecurity_module` descriptor and NGINX
module-name/order tables. There is no C implementation shim.

## Configuration

Load the resulting library through NGINX `load_module`. Use `http`, `server` or
`location` scope for these directives:

| Directive | Current behavior |
| --- | --- |
| `modsecurity on\|off` | Explicit child `off` survives parent `on`; default off. |
| `modsecurity_rules 'inline rules'` | Repeatable ordered inline source. |
| `modsecurity_rules_file path` | Repeatable local file, resolved against the NGINX configuration prefix. Inherited sources precede child sources. |
| `modsecurity_rules_remote key url` | Rejected; no implicit network rule loading. |
| `modsecurity_transaction_id value` | Core-validated literal ID; dynamic `$variable` expressions are explicitly rejected in this revision. Default IDs contain the worker PID and a worker-local counter. |
| `modsecurity_phase4_mode off\|safe\|strict` | Default off selects legacy late handling and keeps configured engine body inspection. Safe may continue an eligible committed P4 rule response; Strict stops that output. |
| `modsecurity_phase4_log path` | Shared Core JSONL events, opened privately by the master. |
| `modsecurity_event_run_id token` | Optional trusted launcher/configuration identity validated by Core; never copied from a client header. |
| `modsecurity_engine_call_budget_ms number` | 0 disables the budget; maximum 600000. Measured after synchronous calls return, including Core bookkeeping. No hard interruption; exact legacy timing parity remains open. |
| `modsecurity_use_error_log on\|off` | Core/native engine error-log policy; default on. |

Enabled scopes require rules. Duplicate scalar directives, empty/NUL-bearing
values, invalid modes and unsupported dynamic IDs fail configuration. Private
rules/event paths are opened before workers fork/drop privileges; workers do
not reopen them. A configuration-test pass remains distinct from host execution.

## Ownership and phase handling

The host event loop remains authoritative; the module creates no Tokio runtime
or additional engine threads. The master prepares distinct policies sharing a
thread-affine native instance. Each forked worker owns its Runtime references;
reload generations use weak ownership without extending a dead engine's life.
`LoadedEngine` has no unchecked Send/Sync implementations. Core and the native
bridge forbid their own unsafe code.

NGINX pools own configuration values and exactly one cleanup for each request
context. `self_cell` binds an owned Runtime reference to its borrowed transaction.
Internal redirects recover the same context by request identity; a subrequest
cannot adopt its parent's context just because they share a pool.

P1 runs in preaccess; P2 completes after the asynchronous body reader. Memory
buffers are borrowed; existing file descriptors are duplicated/read in bounded,
zeroized chunks without consuming host offsets. Header/body filters drive P3/P4
and observe EOS and commitment. P5/finalization run once through the common
Runtime, followed by native cleanup.

Safe continuation requires the exact Core rule/phase/commit eligibility guard.
The observed host action records accepted output and `log_only`; it does not
claim client acknowledgement. Strict's engine decision and truncated client
response are separate evidence; the adapter does not invent an unobserved reset
or abort event. An error after P3 cannot resume the rejected response body.

Before HTTP/3 response headers commit, a terminal P3 decision cleans the old
headers, then applies its status and any redirect Location and returns that
positive status to the stock content/upstream caller. Those callers stop the
original body and let normal special-response finalization complete the local
response. The HTTP/1 and HTTP/2 path retains the filter-finalize API; late Strict
handling is unchanged. The first real H3 run retains its P3 reset failure; the
four corrected source-bound host results are recorded below.

## Verification and remaining acceptance

The separate Framework's `connector_native_tests/nginx_native.py` performs
same-context preflight, actual DSO loading, H1 requests, initial/reloaded worker
identity checks, source/artifact/input rebinding and bounded process cleanup.
It checks Common event hashes/links, ordered phases, EOS and a single successful
logging/cleanup per transaction. See the [current Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.md)
for the exact tested source and host tuple. The Parent Framework gitlink is
updated only through its dedicated workflow.

Full C differential parity, all supported versions/configurations, subrequests,
HTTP/1.0 without Host, Unix listeners, compression, H2/H3, trailers, large-body/
limit equivalence, fault/cancel/timeout paths, complete Strict transport metadata,
sanitizers, fuzzing, long-duration load and resource measurements remain required.
No C reference is removed by this package.

## Current stock host matrix, 2026-12-24

The [official download page](https://nginx.org/en/download.html) identifies
1.31.11 as Mainline and 1.30.9 as Stable on this date. Exact official release
archives were checked against GitHub asset size/SHA256, safely extracted and
built without changing original source files. Generated Makefiles and external
build directories remain separate from the retained release file manifest.

| Host | Official source archive SHA256 | Actual H1 lanes |
| --- | --- | --- |
| Mainline 1.31.11 | `70a9423c0adb82c6092ce2aed7b724c0fb5a50ca15749b1be36f5d76eb19915e` | Rust1.90.0 and Stable1.100.1 PASS |
| Stable 1.30.9 | `ac9d2bdee6da1f98e12eedf25775048dab2ca2253a4979f54f0402eaaf414039` | Rust1.90.0 and Stable1.100.1 PASS |

The stock builds use `--with-compat --with-http_ssl_module
--with-http_v2_module --with-threads`. Each compiler/ABI combination passes
strict Clippy and the three existing module unit definitions. The four real
host lanes each pass27 HTTP checks/26 native transactions/123 original events:
108/104/492 overall. Actual compiler records and each module's ELF producer
agree. Exact published Parent6272f71b/Framework81c5dce5 binds unchanged Rust
sourcebc36454f/Framework runtimeb9e1cd70 and native SDK3.0.19.

All16 initial/reloaded worker PIDs are non-root and appear in the original
native transaction IDs. Fresh same-launcher identity/read/write/deny preflight,
actual module/SDK mappings, P1/P2/P3/P4/default/Off/Safe/Strict, keepalive,
asynchronous file-backed request body, internal redirect,12 parallel requests,
reload and normal cleanup pass. An independent review rechecks the original
receipts, hashes and stored client observations. Client body bytes are compared
live; these receipts retain lengths/status/truncation rather than raw bodies or
body hashes. Strict proves client truncation; its separate transport event is
still unobserved. SSL/H2 build flags supply no H2/H3 runtime acceptance.

These are explicit additional stock-host compatibility runs. The reviewed
Framework release tuple, vendored1.30.4 fallback and all dependency/gitlink pins
keep their existing identities. Full version/configuration/protocol/fault/load
and profile acceptance, including the remaining items above, stay required.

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

### Original NGINX H1 P1 catalogue (source checkpoint, 2026-12-29)

[The Framework H1 catalogue](../../modules/ModSecurity-test-Framework/connector_native_tests/nginx_catalog.py) selects exactly the existing `deny_header_marker_403` and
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

### Retained H1 preflight block and fixture permission fix (2026-12-29)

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


### Original NGINX HTTP/1 cases: requested Deny correction (2026-12-29)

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
