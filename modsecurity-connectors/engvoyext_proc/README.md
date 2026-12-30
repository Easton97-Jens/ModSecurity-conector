# Envoy Rust gRPC service

**Language:** English | [Deutsch](README.de.md)

Current scope, 2026-12-29: HAProxy SPOP/SPOA is retired at the user's request.
Nine profiles remain; complete migration acceptance is 0/9. Ten-profile counts
in dated checkpoints below describe their historical scope.

`engvoyext_proc` runs the actual libModSecurity backend through Core
`Runtime`/`RuntimeTransaction`. Each native process keeps admitted gRPC streams
on one dedicated owner using bounded channels and local futures; native handles
stay on that thread. An explicit process pool isolates direct ext_proc owners
and supports funded composite gRPC owners on multiple children, as described
below. Full multicore, native-hang and profile acceptance remain required work.

The operator selects exactly one nonempty input:

- `ENGVOYEXT_PROC_RUNTIME_CONFIG`: the shared Runtime configuration file;
- `ENGVOYEXT_PROC_RULES_FILE`: the retained rules-only entry, using streaming
  request/response bodies, `phase4_mode=off` and `x-request-id` selection.

With the explicit SDK selected, build `cargo build -p
modsecurity-connector-envoy-ext-proc --locked`. For example:

```sh
ENGVOYEXT_PROC_RUNTIME_CONFIG=/private/envoy/runtime.conf \
MSCONNECTOR_ENVOY_NATIVE_RUN_ID=operator-run \
ENGVOYEXT_PROC_LISTEN=127.0.0.1:9903 \
  "$CARGO_TARGET_DIR/debug/engvoyext_proc"
```

Unset the other input when changing selection. A configuration can contain:

```ini
enabled=on
rules_file=/private/envoy/rules.conf
request_body_mode=streaming
response_body_mode=streaming
phase4_mode=off
transaction_id_header=x-request-id
event_path=/private/envoy/events.jsonl
```

Use trusted operator files and the existing Core path/permission requirements.
The event destination needs an owned private parent. Request mode can be
`streaming` or `buffered`; response mode must be `streaming`. This preserves
the integration target's buffered-request support. Configure Envoy's processing
mode consistently; the service does not reconfigure the external host. The
[streaming template](../../connectors/envoy/config/envoy-ext-proc-streaming.yaml.in)
also supplies the required request transport attributes.

`MSCONNECTOR_ENVOY_NATIVE_RUN_ID` is optional operator provenance with at most
80 ASCII alphanumeric/`._-` bytes; empty/unset means no run identity. The value
enters Core's trusted-run-ID API. Request headers and processing attributes
cannot select it. Direct event identity is connector `envoy`, integration `ext_proc`,
canonical profile `envoy-ext-proc`. Transaction IDs come from the actual
Runtime configuration and are returned through `msconnector/transaction.id`
dynamic metadata. Envoy must receive the `msconnector` untyped namespace.

The service remains plaintext and unauthenticated, defaulting to
`127.0.0.1:9903`. Protect a deployment's RPC trust boundary. Existing settings
remain available:

| Setting | Default / behavior |
| --- | --- |
| `ENGVOYEXT_PROC_LISTEN` | `127.0.0.1:9903`; composite mode requires loopback |
| `ENGVOYEXT_PROC_MAX_MESSAGE_BYTES` | 4194304; per decoded message, not a native total inspection limit |
| `ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS` | 64, capped at 128 |
| `ENGVOYEXT_PROC_STREAM_IDLE_TIMEOUT_MS` | 30000 |
| `ENGVOYEXT_PROC_STREAM_MAX_LIFETIME_MS` | 300000 from admission |
| `ENGVOYEXT_PROC_COMPOSITE` | `1` selects canonical ext_authz with its response companion; default `0` |
| `ENGVOYEXT_PROC_AUTHZ_TRANSPORT` | `grpc` by default; explicit `http` requires composite mode |
| `ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET` | Required unused absolute Unix-socket path for HTTP; rejected in gRPC mode |

Core configuration additionally controls ordinary-header and event budgets.
Existing transport ceilings remain in force. Native inspection limits and
Reject/ProcessPartial policy belong to libModSecurity. Appending a chunk does
not invent body EOS; the native decision finishes at declared EOS or trailers.
P1/P2 and pre-commit P3 interventions produce the checked immediate response.

After the response-header protocol stage, body callbacks conservatively mark
the response committed, as the retained bridge does. A completed late rule in
Off/Safe mode permits RPC Continue; native P4/audit still runs. Strict returns
gRPC `ABORTED`. Native response-body Reject returns a terminal gRPC failure
even in Safe mode; it cannot become a rule-only Continue. These are RPC-layer
outcomes. The adapter does not invent an observed downstream HTTP status,
physical connection abort or host-action event.

Known read deadlines reach the original native transaction as engine timeout.
Invalid order/EOF records a protocol failure; otherwise dropping an unfinished
owner records local connector failure, retaining an already known cause.
P5 and native cleanup use Core ownership. SIGTERM/SIGINT stops admission and
drains streams before joining the owner. Native callbacks remain synchronous;
deadlines are checked around calls and cannot preempt one. The copied
transaction/run IDs use the already selected zeroize 1.9.2. Startup and inbound
error logs classify failures without dumping rule text, operator paths or peer
status messages.

Composite mode selects canonical profile `envoy-ext-authz`, connector `envoy`
and integration `ext_authz`. After original P1/P2, Core `CompanionRegistry`
retains the original native transaction until the response-only ext_proc
observer claims it once and supplies P3/P4. The checked
[composite template](../../connectors/envoy/config/envoy-ext-authz-composite.yaml.in)
transfers the opaque association in untyped `envoy.filters.http.ext_authz`
dynamic metadata. It removes the reserved HTTP header before authorization.
Internal canonical transaction identity remains separate from the configured
public request ID; both halves keep the original public ID and one cleanup.

Core configuration `response_companion_pending_limit`,
`response_companion_total_limit` and `response_companion_ttl` controls the
registry; TTL is an integer number of milliseconds. The clamped total limit
bounds the owner's native admission. Its native transaction permit stays held
while pending and claimed, until native cleanup. Public RPC/wire admission is
separate. Expiry also retires an idle
claimed transaction without requiring another observer message. Claiming does
not renew the original maximum lifetime. Internal handoff confirmation proves
neither delivery of a gRPC response nor an HTTP host action.

The composite template buffers a complete request up to33 bytes before the
gRPC check and rejects larger bodies at Envoy. This is a fixture admission
bound, separate from libModSecurity inspection policy. Both Runtime request
modes receive that complete sample; the observer stays request SKIP/NONE.
The separate HTTP transport below uses the same native ownership. Both public
programs now share the application; remaining transport/profile acceptance is
tracked separately.

Nineteen actual executable/SDK tests cover existing P1-P4/audit behavior,
buffered P2, configured budgets and admission recovery, operator run identity,
normal/timeout cleanup, native Reject at EOS, Safe/Strict RPC outcomes,
observability, composite continuity, single-use/capacity ownership, pending and
claimed expiry/recovery, invalid metadata, observer EOF/local timeout causes,
startup refusal and graceful shutdown.
JSON checks verify event identities, links and cleanup counts. Independent
hash recomputation and complete C/event differential are separate evidence.
The standard serde_json test reader adds only reviewed dev-graph packages;
existing locked package versions remain unchanged.

Full Envoy-host/physical late-action acceptance, comprehensive HTTP/ext_authz
configuration/protocol/fault/fuzz/mutation/load parity
and multicore qualification remain open. Retained C/Go references remain
available until matching acceptance. Parent gitlink/pins and MRTS are unchanged.

## Shared standalone application

The production binary and [standalone ext_authz entry](../ext_authz/README.md)
now use the same feature-gated application/bootstrap implementation. The direct
entry retains its existing default address, required operator inputs and explicit
composite selection. The standalone entry selects canonical composite ownership,
loopback port50051 and the existing demo rules only for completely omitted inputs.
Empty/ambiguous inputs and direct-mode selection are refused. Both entry points
share limits, original native transactions/registry and graceful shutdown.
Resolved SDK runtime-path metadata passes through the application library to the
thin final executable. This does not add another SDK inspection path.

## Isolated composite gRPC owner

Select `ENGVOYEXT_PROC_COMPOSITE=1`, `ENGVOYEXT_PROC_AUTHZ_TRANSPORT=grpc` and an
explicit `ENGVOYEXT_PROC_ENGINE_WORKERS`, with an unused private
`ENGVOYEXT_PROC_ENGINE_SOCKET_DIR`. Both public entry points share this mode.
`ENGVOYEXT_PROC_ENGINE_WORKERS=1` retains the isolated singleton; leaving
`ENGVOYEXT_PROC_ENGINE_WORKERS` unset retains the existing single-owner application
without a process pool. Each selected child owns its original Runtime,
transaction and CompanionRegistry; the frontend holds routing/transport state.

Exact counts in `1..=128` and `auto` use the actual CPU/active-stream resolution.
The resolved count must then satisfy the companion and wire funding below;
there is no silent singleton fallback. A funded `auto` result above one is
implemented but not runtime-qualified by the explicit two-worker tests. HTTP
authorization with a process pool is still rejected before listener/native
startup. HTTP without a pool keeps its existing behavior. The
[parallel-processing decision](../../docs/decisions/ADR-007-parallel-processing.md)
defines the shared private-path, health, event-partition and shutdown settings.

Both public RPC services share admission before protobuf decoding. Within
`ENGVOYEXT_PROC_WORKER_BUFFER_BYTES` and the global active-stream limit, each RPC
reserves `8 * (max_message + 5 + 32 KiB + 1 MiB)` bytes. Here `max_message` is
`ENGVOYEXT_PROC_MAX_MESSAGE_BYTES`; the added bytes allow for conservative framing,
codec and existing HTTP/2 send-buffer allowances. These wire reservations do
not measure decoded protobuf object heaps, native memory or total RSS.
They cover public and private RPC request/response bodies and tracked relay
work, and remain held by emitted data frames that outlive body EOS or caller
cancellation. They are separate from the
child's native admission, which remains held through
pending handoff, claim and actual cleanup or expiry. Ending an authorization RPC
does not release that native transaction or prove delivery to an HTTP client.

This mode also configures the public gRPC connection's maximum age from
`ENGVOYEXT_PROC_STREAM_MAX_LIFETIME_MS`, followed by the configured worker
shutdown grace. Clients must handle reconnection. These limits and the existing
watchdog bound transport/process ownership; they do not preempt a synchronous
native call on its owner thread. Funded composite gRPC routing is implemented;
HTTP pool routing, reload/replacement and complete Envoy-host/profile acceptance
remain open. The dated two-worker scope below does not establish multicore
throughput.

### Funded multiworker routing, 2026-12-29

Let A be the capped active-stream limit, B the wire-byte budget and N the actual
resolved worker count. Core companion limits are clamped to T=min(configured
Total,A) and P=min(configured Pending,T). Each Pi/Ti/Ai/Bi uses the same quotient/
remainder split, so its sum never exceeds the global budget and Pi<=Ti<=Ai.
Before directory creation, listener binding or native startup, every child must
have a positive pending share and enough bytes for one bounded RPC. The exact
resolved N is refused when it cannot be funded; `auto` is not clamped to P.

Successful authorization adds `pool_slot` and `pool_generation` as canonical
unsigned decimal **strings** in `envoy.filters.http.ext_authz`, beside the
unchanged opaque `lease` and numeric Protobuf `version` value `1`. The generation
is the value returned by `mark_ready` for that actual ready slot. No native
handle crosses the process boundary. The original child alone claims its native
transaction once; TTL, original maximum lifetime and cleanup remain authoritative.

After tracked task registration and global IO reservation, exactly the initial
observer frame is read within the earlier of the original deadline and opening
idle limit. Its slot/generation selects one existing child and binds that worker's
wire share to the existing reservation. The same frame is forwarded once, without
resetting the deadline. Authorization and its successful response observer retain
the same owner; there is no token-owner search, retry or broadcast. No await runs
under the short registration mutex. Native TX admission remains separate from
global/worker wire permits, which follow the last retained body/frame owner.
Neither counter is a native-heap/RSS measurement.

#### Two-worker funding example

Add these existing keys to the earlier Runtime configuration, then use an unused
private pool path. With max_message=4096 each RPC reserves 8,683,560 bytes. N=2,
P=T=2, A=4 and B=40 MiB give Pi=Ti=1, Ai=2 and Bi=20 MiB: one held observer and
one authorization RPC can fit on each child while native admission stays at one.

```ini
response_companion_pending_limit=2
response_companion_total_limit=2
response_companion_ttl=10000
```

```sh
env -u ENGVOYEXT_PROC_RULES_FILE \
ENGVOYEXT_PROC_RUNTIME_CONFIG=/private/envoy/runtime.conf \
ENGVOYEXT_PROC_COMPOSITE=1 \
ENGVOYEXT_PROC_AUTHZ_TRANSPORT=grpc \
ENGVOYEXT_PROC_ENGINE_WORKERS=2 \
ENGVOYEXT_PROC_ENGINE_SOCKET_DIR=/private/envoy/pool \
ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS=4 \
ENGVOYEXT_PROC_MAX_MESSAGE_BYTES=4096 \
ENGVOYEXT_PROC_WORKER_BUFFER_BYTES=41943040 \
ENGVOYEXT_PROC_LISTEN=127.0.0.1:9903 \
  "$CARGO_TARGET_DIR/debug/engvoyext_proc"
```

#### Observed source scope and test prerequisites

Stable 1.100.1 with SDK 3.0.19 passes three exact SDK/gRPC pool tests: 8 original
TX, 39 independently recomputed FNV events, 8 normal P5 cleanups and six concrete
native child PIDs. The additional 36 distinct Stable regressions comprise 18
library, 10 singleton and 8 direct tests; with the three pool tests that is 39
selected tests, not the complete workspace. Selected Clippy passes with
`-D warnings` in 73.970 s. The Change Record binds the receipts to source-v3
`ec1e0982bb5618f1eecb3ceda6a8c4c096073167f888c85f91bf91798d651a59`.

Physical Rust 1.90.0 passes the same 39 selected tests on source-v3: 18 library,
3 SDK pool, 10 singleton and 8 direct tests. Its compile passes in 108.490 s
(0 fresh/101 rebuilt); Clippy `-D warnings` passes in 80.626 s without a
diagnostic. Stable and MSRV give 78 executions of the same 39 definitions.
Coverage is **NOT_RUN**, without a percentage claim. Earlier Envoy 1.40.2 host
results retain their historical source/artifact identities. These SDK tests
grant no new Envoy proxy-host, full-profile, load or simultaneous-native-CPU
qualification.

The new test fixture requires an existing absolute `TMPDIR` short enough for its
Unix-socket paths. `ci/tools/run-rust-tests.sh` exports its already validated
output root as `TMPDIR` only when `${TMPDIR+x}` is empty; a caller-provided value
stays unchanged. An arbitrarily long output path still cannot host these native
Unix sockets. The Rust assertions and existing runner checks remain in force.

## Private HTTP authorization

Select `ENGVOYEXT_PROC_AUTHZ_TRANSPORT=http` and an explicit
`ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET` in composite mode. Use the separate
[HTTP composite template](../../connectors/envoy/config/envoy-http-ext-authz-composite.yaml.in)
and keep its gRPC response observer enabled. Both public binaries accept this
selection; the direct request-owner mode refuses it before native startup.
The HTTP selection does not register gRPC Authorization.Check.

The HTTP socket requires Linux kernel peer credentials, an unused absolute
UTF-8 path shorter than 108 bytes, a canonical owned 0700 parent and safe
ancestors. Startup creates a 0600 socket, verifies real kernel UID/GID in a
self-probe and checks that same service UID/GID on each accepted connection.
There is no TCP fallback. Run Envoy and the service with that identity in the
protected deployment. The gRPC observer remains loopback plaintext and needs
its own protected placement; the HTTP check does not authenticate that link.
Other workloads with the same UID/GID share the HTTP trust boundary.

The template removes eight reserved x-msconnector-envoy-* context headers and
the reserved lease header before authorization. Fixed operator formatters
supply actual endpoints, ports, protocol, TLS scheme and original Content-Length
presence. Raw header values and the complete request body reach the same native
P1/P2 path; absent Content-Length stays absent. Helpers and association data must
reach neither origin nor client. HTTP association version is the exact string `1`;
gRPC retains its exact numeric `1` contract. The fixture still admits at most 33
complete request bytes; the private parser separately caps bodies at 1 MiB and
uses Core header ceilings. These are transport bounds, not native WAF policy.

A pending native handoff stays guarded through the complete bounded HTTP write.
Partial write, cancellation or expiry cleans an unclaimed original context;
an observer that already claimed it retains ownership. A complete local write
does not prove physical Envoy/client delivery. SIGTERM/SIGINT stops both
listeners, drains bounded HTTP work and removes only the owned socket identity
before joining the native owner.

Protocol/mapping failures before native admission use a 503 service-error
envelope and Envoy's internal ext_authz_error cause. Native request denials
remain separate. For native 500–504 the HTTP link carries a denied 403 envelope
plus private terminal metadata: the mandatory observer validates exact version,
no lease, the allowed original status and actual 403/ext_authz_denied host
attributes, then restores :status before downstream headers. Original denial
body/header bytes remain intact. A request/upstream header cannot select this
metadata. Other HTTP terminal statuses keep the native denied/redirect result.

Changed-package tests distinguish startup, parser causes, zero native admission
for incomplete input, actual shutdown, guarded handoff and status-envelope
behavior. Real-host/client/origin and unchanged catalogue evidence remains a
separate layer in the maintained
[Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.md).
Dynamic modules, full protocol/version/error matrices, complete worker/multicore
qualification, hard native hangs and the complete migration remain open.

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
