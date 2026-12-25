# Connector runtime failure policy

**Language:** English | [Deutsch](runtime-failure-policy.de.md)

**Scope:** Apache, NGINX, HAProxy HTX, HAProxy SPOE/SPOP, Envoy `ext_authz`,
Envoy `ext_proc`, Traefik `forwardAuth`, Traefik Native UDS, lighttpd Stock,
and lighttpd Patched.

This document is the shared semantic contract for failures, availability, and
cleanup. It separates the intended policy (`implemented policy`) from what was
actually exercised in this checkout (`local evidence`). A source check or a
connector self-test is not a claim that every selected host and protocol was
run.

## Decision rules

The default security decision is fail-closed. A peer-local protocol failure may
close only the affected peer, but it must not turn into an allow decision for a
transaction. An explicit product setting such as SPOP `fail-mode=open` remains
an operator override and is reported as such; it is never an implicit fallback.

For the project-supplied HAProxy SPOE/SPOP closed-default examples, do not set
HAProxy's `option continue-on-error`. With `fail-mode=closed`, that HAProxy
opt-in is incompatible with the security contract: an unavailable or failed
agent may otherwise be treated as an Allow. The supplied harness leaves the
option unset. An admission or handshake failure without an ACK is a closed
SPOP transport failure for that peer; an explicit failure ACK maps to `503`.
The exact native-HAProxy client status for an unacknowledged admission close is
`NOT_EXECUTED`; it is never documented as an Allow. Peer-local admission or
handshake failure still closes only that peer and never blocks the global
accept/HELLO loop.

SPOP response processing is stateful. If its matching request transaction is
missing after bounded-cache eviction, teardown, or an unmatched response
NOTIFY, it always returns `deny`/`503`, `disruptive=1`, `fail-closed`, and
`stateful_response_transaction_missing_closed`. This narrowly scoped closed
outcome also applies when ordinary engine errors were explicitly configured
with `fail-mode=open`: correlation loss makes response enforcement undecidable
and must never become an implicit `pass`/`200`.

Every failed transaction/stream must release its transaction state, buffers,
file descriptors, goroutines/threads, and owned socket/port resources. Cleanup
is idempotent. A legitimate request on a new or reusable connection must be
able to run after a failure, unless the host itself has been deliberately
stopped. When a native engine call cannot be interrupted, the bounded shutdown
path uses a defined controlled restart rather than destroying state still used
by a worker.

### Behavior classes

The matrices below use these classes. The fields are normative for every
connector row that references the class.

| Class | Fail mode | Host action | HTTP/protocol status | Event | User/operator effect | Cleanup | Follow-up |
|---|---|---|---|---|---|---|---|
| E — engine failure | closed | Abort the current decision and terminate the transaction | Apache/NGINX/lighttpd: `500`; HAProxy/Traefik: configured closed error (`500`/`503`); Envoy: gRPC `Unavailable`/`DeadlineExceeded`, host closed response | `engine_error` plus connector error log | Current request is denied or fails visibly; operator gets an actionable error | Destroy engine transaction, release body/response buffers, close failed backend/agent stream | New request may start and is tested where `SELF_TEST_PASS` is shown |
| P — peer/protocol abort | closed for the affected transaction; peer-local close is allowed | Close/reset only the affected peer/stream; never continue with a partial decision | HTTP `400`/`502`/`503` as applicable; gRPC `Cancelled`/`Unavailable`; SPOP protocol disconnect/closed ACK. If HTTP headers are already committed, terminate the incomplete transfer with that committed status; do not invent a retroactive status rewrite. | Connector-owned peer: `peer_error` or `protocol_error`; host-owned upstream: transaction-bound host/proxy error record. A missing record is an evidence gap, never inferred. | One request/peer fails; other peers remain eligible | Cancel stream, close FD, discard partial frame/body, remove transaction state | A fresh peer/request is accepted; no global accept-loop block |
| I — invalid/incomplete engine result | closed | Treat the result as unusable and abort the current transaction | Same closed status as E; no partial allow | `invalid_engine_response` or `incomplete_engine_response` | Request is denied; malformed engine data is never trusted | Free parser/result buffers and destroy transaction exactly once | Follow-up request gets a fresh engine transaction |
| C — cancel/shutdown | closed for in-flight work | Propagate cancellation, close stream/connection, and stop accepting new work during shutdown | HTTP `499`/`503` or host-specific closed status; gRPC `Cancelled` | `cancelled` or `shutdown` | Current work ends; operator sees bounded shutdown or controlled restart | Idempotent cancellation, bounded worker wait, FD/UDS removal; controlled restart if an engine call remains stuck | After restart/new listener, a control request is accepted |
| L — limit/admission | closed | Reject only the over-limit request/stream before unbounded state allocation | HTTP `413`/`431`/`503`; gRPC `ResourceExhausted`; protocol limit error | `limit_rejected` | Caller receives a bounded rejection; service remains available | Release admission slot and partial buffers | A request within limits succeeds |
| A — legitimate control | configured allow/block decision | Preserve the engine and rule decision; do not change security semantics during recovery | Normal configured status, including a deliberate block | `decision` | Positive control remains positive; block control remains blocked | Normal success cleanup | Must succeed after V1–V15 failures |
| U — cleanup assertion | n/a (inherited from preceding class) | Verify process, port, UDS, stream, and transaction state are gone or defined | No stale listener/stream; preceding status remains observable | `cleanup_complete` or `cleanup_error` | Operator can safely retry/reload; leaks are actionable defects | Double cleanup is harmless; missing cleanup is a finding | Next request is not prevented by stale state |

`SELF_TEST_PASS` means a local connector-owned runtime/self-test exercised the
described path and returned success. `SOURCE_VALIDATED` means focused source or
contract tests passed. `BLOCKED_ENVIRONMENT` means the repository did not have
the selected host/runtime prerequisite. `NOT_EXECUTED` means no claim is made.

### Temporary resource shortage

The HAProxy SPOP agent, the Traefik engine, the common authorization service
and the lighttpd Stock sidecar keep their listener when `accept` reports a
temporary error. After `EMFILE`, `ENFILE`, `ENOBUFS` or `ENOMEM` they wait
100 ms and try again. They write one log line at the start of a shortage and
about one every five seconds while it lasts. The SPOP agent and the Traefik
engine treat a failed worker start the same way and close only that
connection. A permanent listener error still ends the service.

### Transaction IDs from a request

The Common runtime accepts a transaction ID from the host or from the header
`transaction_id_header` only when it consists of ASCII letters, digits and the
characters `.`, `_`, `-`, `:`, `+` and `=`. For any other value the transaction
uses a generated ID. The request is evaluated in both cases. An invalid
`transaction_id` in the configuration remains an error.

## Connector-specific policy and evidence

The following tables deliberately repeat all 17 vectors for each connector.
The class column points to the complete host action, status, event, impact,
cleanup, and follow-up contract above. Evidence is bounded to this repository.

### Vectors

| ID | Failure vector |
|---|---|
| V1 | Engine unavailable at startup |
| V2 | Engine fails during a transaction |
| V3 | Engine exceeds the configured operation timeout |
| V4 | Engine returns an invalid response |
| V5 | Engine returns an incomplete response |
| V6 | Client closes early |
| V7 | Backend/upstream closes early |
| V8 | Protocol peer sends an incomplete handshake |
| V9 | TCP, TLS, UDS, or gRPC connection resets |
| V10 | Request body ends early |
| V11 | Response body ends early |
| V12 | Host is terminated during active requests |
| V13 | Connector or agent is terminated during active requests |
| V14 | Multiple requests or streams run in parallel |
| V15 | Maximum size/resource limits are exceeded |
| V16 | Legitimate control request follows the failure |
| V17 | Cleanup is checked after success, failure, timeout, and cancel |

### Apache

| Vector | Class | Local evidence |
|---|---|---|
| V1 | E | SOURCE_VALIDATED: startup/connection failures return closed `500` and `AP_CONN_CLOSE` |
| V2 | E | SOURCE_VALIDATED: native API results require success value `1` |
| V3 | E | SOURCE_VALIDATED: operation error is terminal; host timeout run BLOCKED_ENVIRONMENT |
| V4 | I | SOURCE_VALIDATED: invalid native result is rejected |
| V5 | I | SOURCE_VALIDATED: incomplete body/header result is rejected |
| V6 | P | SOURCE_VALIDATED: connection/URI mapping failure closes request |
| V7 | P | BLOCKED_ENVIRONMENT: diagnostic early-close returned proxy `502`, but the valid follow-up and owner-verifiable cleanup run is blocked by unidentifiable listeners on task ports `29471/29472` |
| V8 | P | NOT_APPLICABLE: Apache module has no agent handshake |
| V9 | P | NOT_EXECUTED: live reset run |
| V10 | I | SOURCE_VALIDATED: request-body append/file failures close with `500` |
| V11 | I | SOURCE_VALIDATED: response-body append failures close with `500` |
| V12 | C | NOT_EXECUTED: live host termination |
| V13 | C | NOT_EXECUTED: live module termination |
| V14 | L | SOURCE_VALIDATED: pool cleanup is retained; parallel host run NOT_EXECUTED |
| V15 | L | SOURCE_VALIDATED: host limit remains bounded; full host run NOT_EXECUTED |
| V16 | A | BLOCKED_ENVIRONMENT: the V7 diagnostic follow-up backend was malformed; no valid same-host post-fault control is claimed |
| V17 | U | BLOCKED_ENVIRONMENT: after the V7 diagnostic, task ports `29471/29472` remained listening without an attributable PID; no unsafe signal was issued and live FD audit remains NOT_EXECUTED |

The observed Apache `502` is diagnostic evidence for the expected proxy
failure mode only. It is not a V7 acceptance result: the follow-up fixture was
invalid, and the current sandbox cannot attribute or clean the two retained
listeners safely. Earlier isolated Allow/Block cases do not supersede this
V7-specific cleanup gap; it is tracked as `FND-HOST-0007`.

### NGINX

| Vector | Class | Local evidence |
|---|---|---|
| V1 | E | SOURCE_VALIDATED: unavailable engine fails closed with `500` |
| V2 | E | SOURCE_VALIDATED: connection/URI/header native failures finalize `500` |
| V3 | E | SOURCE_VALIDATED: operation failure is terminal; live timeout BLOCKED_ENVIRONMENT |
| V4 | I | SOURCE_VALIDATED: invalid native result is rejected |
| V5 | I | SOURCE_VALIDATED: incomplete result is rejected |
| V6 | P | SELF_TEST_PASS: declared 100-byte upload sent 5 bytes then FIN; the client received no response bytes, NGINX logged `400`, host survived, and same-host controls remained usable |
| V7 | P | SELF_TEST_PASS: bounded native-host upstream sent 21 of declared 128 bytes; NGINX logged early upstream close, the client saw committed `200` then transfer failure (`curl_exit=18`, 107 bytes missing), host survived, and valid `200 -> 403 -> 200` controls followed |
| V8 | P | NOT_APPLICABLE: NGINX module has no agent handshake |
| V9 | P | NOT_EXECUTED: live TCP/TLS reset run |
| V10 | P | SELF_TEST_PASS: declared 100-byte upload sent 5 bytes then TCP RST; the client received no response bytes, NGINX logged `400`, host survived, and same-host controls remained usable; this does not separately prove V9 |
| V11 | I | SOURCE_VALIDATED: response body append failure finalizes `500` |
| V12 | C | NOT_EXECUTED: live worker shutdown |
| V13 | C | NOT_EXECUTED: live module termination |
| V14 | L | SELF_TEST_PASS: a direct native-host run served 16 concurrent HTTP/1.1 requests (8 Allow `200`, 8 Block `403`) in one still-live process; this is direct-host evidence only, while the worker-identity harness remains `BLOCKED_ENVIRONMENT` |
| V15 | L | SOURCE_VALIDATED: bounded body mapping; full host limit run NOT_EXECUTED |
| V16 | A | SELF_TEST_PASS: the V6/V10 native host and the V7 native host each returned Allow `200`, Block `403`, then Allow `200` after their failed transfer; the same direct host also preserved `200 -> 403 -> 200` after the 16-request concurrent batch |
| V17 | U | SELF_TEST_PASS: V6/V10 processes and port `29583`, V7 processes and ports `29371/29372`, and the direct parallel host/process/port `29671` were absent after bounded stop; separate current port `29183` was also released and later recheck found neither `29182` nor `29183` listening; live FD audit NOT_EXECUTED |

For the NGINX V7 fixture, the upstream had already committed HTTP `200`
headers before it closed. The client therefore observes a terminated,
incomplete HTTP transfer rather than a rewritten `502`; `curl_exit=18`
and the missing bytes are the failure evidence. This is a peer-local closed
transport outcome, not a fail-open authorization decision or a silent change
of the ModSecurity security model.

For the NGINX V6/V10 upload fixture, the client had already closed before
NGINX could send the server-side `400`; the zero client response bytes and
the access-log `400` are therefore consistent. The request-level TCP RST
uses the same incomplete-upload shape and is not promoted as a separate
transport-reset V9 proof.

### HAProxy HTX

| Vector | Class | Local evidence |
|---|---|---|
| V1 | E | SOURCE_VALIDATED: binding rejects native engine failure |
| V2 | E | SOURCE_VALIDATED: direct native API requires result `1` |
| V3 | E | SOURCE_VALIDATED: terminal binding error; live timeout BLOCKED_ENVIRONMENT |
| V4 | I | SOURCE_VALIDATED: invalid native result is rejected |
| V5 | I | SOURCE_VALIDATED: incomplete result is rejected |
| V6 | P | SOURCE_VALIDATED: transaction-local binding error |
| V7 | P | NOT_EXECUTED: live upstream-close run |
| V8 | P | NOT_APPLICABLE: HTX route has no SPOE handshake |
| V9 | P | NOT_EXECUTED: live reset run |
| V10 | I | SELF_TEST_PASS: a `ProcessPartial`-derived native append failure returns `-1`; current HAProxy `3.2.22` HTTP/1.1 host evidence observed `400`, zero backend dispatches, same-process one-byte POST Allow `200`, and listener cleanup |
| V11 | I | SELF_TEST_PASS: a `ProcessPartial`-derived native append failure returns `-1`; current HAProxy `3.2.22` HTTP/1.1 host evidence observed an affected-stream close with no HTTP response (`000`, `curl_exit=52`), one upstream fault request, same-process HEAD Allow `200`, and listener cleanup |
| V12 | C | NOT_EXECUTED: live HAProxy shutdown |
| V13 | C | NOT_EXECUTED: live filter termination |
| V14 | L | SOURCE_VALIDATED: binding self-test PASS; parallel host run NOT_EXECUTED |
| V15 | L | SOURCE_VALIDATED: bounded binding input; host limit run NOT_EXECUTED |
| V16 | A | SELF_TEST_PASS: `self-test-modsecurity-binding` keeps disruptive decision `403` |
| V17 | U | SOURCE_VALIDATED: transaction cleanup path; live FD audit NOT_EXECUTED |

The bounded host run
`runtime-continuation/haproxy-htx-current-retry-20260825T073000Z` is recorded
as `native_host_runtime_nonpromoted`, not as full 17-vector acceptance. Its
P1--P4 evidence is limited to the following sequence: legitimate Allow
returned `200`; P1 returned `403`/`429`; P2 returned `403` without an upstream
request; P3 returned `403` after an upstream request; and P4 returned a
committed safe `log_only` `200`. The host receipt recorded
`processes_stopped=yes` and task-owned cleanup. This evidence does not promote
any unexecuted vector or establish a complete native HAProxy FD/leak audit.

HTX native payload-append failure has an explicit, separate fail mode. The
binding considers only exact native append success inspectable; any other
result aborts the affected transaction and returns `-1`, never a positive
payload length. For V10 this is a pre-commit fail-closed `400` with no backend
dispatch in the retained run. For V11, headers may already be committed, so the
fail-closed host action is peer-local transport termination rather than a
synthetic HTTP response. There is currently no dedicated structured
connector-error event for either callback failure; the payload-free host
receipt supplies the event evidence. Run
`haproxy-htx-append-failure-20260825T131500Z`, SHA-256
`12e4d30c68ff46f45f2f8481d810eb53099f6512f384520e3942fadb0434da9c`, proves
the same-process controls and listener cleanup only for these HTTP/1.1 cases.
It does not promote H2/H3, reload, full FD, engine-timeout, or complete
17-vector coverage.

### HAProxy SPOE/SPOP

| Vector | Class | Local evidence |
|---|---|---|
| V1 | E | SOURCE_VALIDATED: engine startup failure is terminal for the agent |
| V2 | E | SOURCE_VALIDATED: per-peer worker keeps failure local |
| V3 | E | SELF_TEST_PASS: handshake/operation deadlines are bounded; a running native owner that exceeds `spoe-timeout` makes the queue terminal and requests controlled restart instead of blocking later work indefinitely |
| V4 | I | SOURCE_VALIDATED: malformed protocol/result is closed; default is closed |
| V5 | I | SOURCE_VALIDATED: incomplete result/handshake is closed |
| V6 | P | SELF_TEST_PASS: peer close does not terminate the agent |
| V7 | P | NOT_APPLICABLE: agent self-test has no HTTP upstream |
| V8 | P | SELF_TEST_PASS: incomplete/slow HELLO is rejected by deadline |
| V9 | P | SELF_TEST_PASS: `MSG_NOSIGNAL`/peer reset path recovers |
| V10 | P | NOT_APPLICABLE: SPOP has framed protocol data, not HTTP body hooks |
| V11 | P | NOT_APPLICABLE: SPOP has framed protocol data, not HTTP body hooks |
| V12 | C | SELF_TEST_PASS: terminal owner shutdown waits at most the fixed one-second grace; a still-running native task is retained for process teardown instead of entering an unbounded join |
| V13 | C | SELF_TEST_PASS: a running-owner timeout closes the listener, immediately rejects queued/new owner work, and returns controlled restart exit `75` without freeing reachable native state |
| V14 | L | SELF_TEST_PASS: parallel healthcheck/follow-up HELLO succeeds; a saturated peer is closed locally while the parent accept loop remains free |
| V15 | L | SELF_TEST_PASS: worker count `1..64`, `max-transactions` `1..4096` with at most `65536` slots across workers, header count/name/value/aggregate caps, bounded handshake/socket deadlines, and immediate peer-local close on worker saturation |
| V16 | A | SELF_TEST_PASS: disabled response-phase NOTIFY returns `503` and is followed by a typed Block ACK (`403`) and fresh Allow (`200`) control; a fresh owner instance also accepts legitimate work after the terminal instance is torn down |
| V17 | U | SELF_TEST_PASS: timeout quarantine preserves task lifetime, bounded shutdown does not free a running task, a later finite return drains exactly once, and request-only response-guard/self-test listeners are closed |

SPOP writes use per-send `MSG_NOSIGNAL` (and `SO_NOSIGPIPE` where available);
there is no global `SIGPIPE` ignore. Each peer is isolated in a bounded worker,
and the default malformed/failure mode is closed. The explicit open mode is an
operator choice and must be visible in configuration and evidence.
If a native owner call is still running after its operation deadline, the
agent closes admission and the listener, emits `event=spop-owner-timeout`, and
returns exit `75` for supervisor restart. Its one-second shutdown grace never
uses `pthread_cancel` and never destroys task, backend, transaction-cache, or
engine state that the owner can still reach; process teardown reclaims that
quarantined state.
Response-companion shutdown is independently outer-bounded by the same fixed
one-second grace. Before any listener join or worker wait, Common removes only
the captured owned UDS inode. A failed or incomplete stop emits a terminal
shutdown event and exits `75` without unwinding worker-reachable stack state;
an identity-mismatched replacement path is deliberately retained.

The selected SPOP path has no response-body stream. With
`response-companion=none`, a positive `response-body-timeout` is rejected by
configuration validation before server start with exit `2`; zero/default
remains accepted and `spoe-timeout` remains a per-frame peer deadline. This is
an explicit fail-closed configuration error, not a claimed stream-idle limit.
Self-test PID, ready, and port paths are claimed with
`O_CREAT|O_EXCL` (and `O_NOFOLLOW` where available); a collision is rejected
without altering a caller-owned path, and cleanup unlinks only owned paths.

`spoe-timeout` accepts only `1..60000` milliseconds and `worker-count` only
`1..64`; zero, negative, overflowing, and trailing-text values are rejected
before conversion. Typed peer strings that cannot fit their destination
including its terminating NUL are also rejected rather than silently
truncated. These are peer-local/configuration fail-closed outcomes; ordinary
values retain their existing behavior.

Every `headers_bin`, text-header, and response-header parse is fail-closed
before allocation beyond 256 headers, a 256-byte name, an 8192-byte value, or
16384 aggregate header bytes. The header vector grows geometrically only to
that bound and a failed name/value allocation leaves no partially owned entry.
`max-transactions` accepts only `1..4096`; startup also rejects any
`worker-count * max-transactions` value above 65536 before it allocates a
per-peer cache. An invalid limit is a visible configuration error with exit
`2`, not an implicit open-mode fallback. The compiled SPOP resource-limit
contract covers exact and over-limit header/count/cache controls.

The default `worker-count=8` and the finite 64-worker maximum bound
concurrent peer processes, cache slots, and native-engine initializations, but
they are not a deployment memory reservation. Repeated pre-HELLO connections
can still consume the bounded worker pool while each worker initializes its
engine; live load characterization and an earlier protocol-admission budget
remain a documented residual risk.

The default `response-companion=none` profile rejects every response-phase
activation (`enable-response-headers` or
`response-phases`) with exit `2` before it creates a production listener or
worker. This is fail-closed configuration rejection, not partial response
enforcement; a valid request-only startup is the legitimate follow-up control.
The `response-companion=native-htx` profile is the bounded,
owner-preserving P3/P4 bridge: it permits response phases only after its
private socket, identity, and body-limit validation succeeds.

The current direct protocol run starts request-only with `max-transactions=1`.
A peer response NOTIFY is rejected before transaction-cache processing and
observed as `deny`/`503`/`response_phase_disabled_closed`; a real rule Block
remained `403` and a fresh Allow remained `200`. The older cache-eviction
fixture remains source-level evidence for the separately fail-closed
`stateful_response_transaction_missing_closed` path, but is not a current
production startup mode. This is production-agent evidence, not a native
HAProxy client-status or FD-audit claim.

`connectors/haproxy/harness/run_haproxy_spop_cache_miss.sh` reproduces that
request-only response-guard sequence against a current agent when its build
and runtime roots are explicitly task-owned. It asserts the response-guard
`503`, real Block `403`, and fresh Allow `200`, then terminates the agent in
its cleanup path.

### Envoy `ext_authz`

| Vector | Class | Local evidence |
|---|---|---|
| V1 | E | SOURCE_VALIDATED: common HTTP authorization service rejects unavailable engine |
| V2 | E | SOURCE_VALIDATED: worker returns closed authorization result |
| V3 | E | SOURCE_VALIDATED: bounded connection/worker wait; live Envoy run NOT_EXECUTED |
| V4 | I | SOURCE_VALIDATED: invalid authorization response is not an allow |
| V5 | I | SOURCE_VALIDATED: incomplete response closes authorization request |
| V6 | P | SOURCE_VALIDATED: peer-local `send_all`/read failure closes worker connection |
| V7 | P | NOT_EXECUTED: Envoy upstream-close run |
| V8 | P | NOT_APPLICABLE: ext_authz uses HTTP authorization, not SPOE HELLO |
| V9 | P | SOURCE_VALIDATED: per-write `MSG_NOSIGNAL`; live reset NOT_EXECUTED |
| V10 | P | SOURCE_VALIDATED: incomplete request is denied |
| V11 | P | NOT_APPLICABLE: ext_authz does not process upstream response body |
| V12 | C | SOURCE_VALIDATED: bounded worker shutdown and socket cancellation |
| V13 | C | SOURCE_VALIDATED: worker termination returns failure, not allow |
| V14 | L | SOURCE_VALIDATED: bounded worker admission; parallel Envoy run NOT_EXECUTED |
| V15 | L | SOURCE_VALIDATED: header/body bounds are enforced before allocation |
| V16 | A | SOURCE_VALIDATED: duplicate security-header controls remain enforced |
| V17 | U | SOURCE_VALIDATED: worker socket cleanup; live process/FD audit NOT_EXECUTED |

### Envoy `ext_proc`

The current follow-up fixtures assert `pendingReceives == 0` after an idle
handler returns and prove both cancellation cleanup and a valid following
stream. The tagged Common-Runtime test holds the native mutex and proves that
every queued operation returns its engine context deadline without entering
native code; the service maps that result to gRPC `DeadlineExceeded`, records
`processor_error`, emits no allow response, releases admission, and permits a
valid following stream. Mutex and forced-stop waits are deadline-bounded. An
already-running uninterruptible native CGo operation or destructor remains a
controlled nonzero restart path, not an in-process cancellation claim.

| Vector | Class | Local evidence |
|---|---|---|
| V1 | E | SOURCE_VALIDATED: service config/startup rejects invalid engine setup |
| V2 | E | SELF_TEST_PASS: engine failure returns a gRPC failure, not an allow |
| V3 | E | SELF_TEST_PASS: tagged `TestCommonRuntimeEngineOperationsHonorMutexContext` bounds queued native-mutex waits; `TestProcessMapsEngineTimeoutToDeadlineExceededAndAllowsFollowUp` returns gRPC `DeadlineExceeded`, records `processor_error`, releases admission, and admits a valid follow-up. It is separate from stream idle. |
| V4 | I | SOURCE_VALIDATED: invalid processing result fails the stream |
| V5 | I | SOURCE_VALIDATED: incomplete processing message fails the stream |
| V6 | P | SELF_TEST_PASS: `TestCancellationCleansUpWithoutAttributingTheHTTPReset` closes as `grpc_context_canceled_unattributed`; cancellation releases state and has no synthetic HTTP reset attribution |
| V7 | P | NOT_EXECUTED: live Envoy upstream-close run |
| V8 | P | NOT_APPLICABLE: ext_proc is gRPC, not an HTTP agent HELLO protocol |
| V9 | P | SOURCE_VALIDATED: gRPC reset maps to stream failure; live Envoy reset NOT_EXECUTED |
| V10 | P | SOURCE_VALIDATED: request-body EOF is a failed/incomplete processing stream |
| V11 | P | SOURCE_VALIDATED: response-body EOF is a failed/incomplete processing stream |
| V12 | C | SELF_TEST_PASS: `TestCommonRuntimeEngineCloseHonorsShutdownContext` bounds a mutex-held shutdown; `TestCommonRuntimeEngineCloseRejectsCanceledContextBeforeDestroy` proves no native destroy after an already canceled shutdown context; `TestWaitForServerTerminationStopsOnFatalCleanupFailure` proves the main process stops the listener and returns controlled exit `1` for an unsafe cleanup |
| V13 | C | SELF_TEST_PASS: `TestGRPCServerStopCancelsIdleStreamAndReleasesAdmission` proves connector/agent termination cleanup; `TestCleanupFailureTriggersControlledRestartAndRejectsFollowUp` proves an unsafe native cleanup notifies main, releases admission, rejects a follow-up with `Unavailable`, and uses the bounded controlled-exit `1` path without concurrent native free |
| V14 | L | SELF_TEST_PASS: `go test -race ./...`; max concurrent streams is bounded and cancellation releases its admission slot |
| V15 | L | SOURCE_VALIDATED: `max_concurrent_streams <= 1024`; oversized admission is `ResourceExhausted` |
| V16 | A | SELF_TEST_PASS: `TestProcessMapsEngineTimeoutToDeadlineExceededAndAllowsFollowUp` and idle-timeout controls prove a valid stream after timeout cleanup |
| V17 | U | SELF_TEST_PASS: tagged native Common-Runtime mutex and shutdown-context tests prove bounded cleanup/no canceled-context destroy; live Envoy FD audit NOT_EXECUTED |

The engine operation timeout and server-side stream-idle timeout are separate.
Activity is one complete `ProcessingRequest`; a valid message and its response
reset the idle timer. Regularly active long-lived streams are therefore not
expired merely because the engine operation timeout exists. Admission is
bounded by gRPC `MaxConcurrentStreams` and the service limit.

### Traefik `forwardAuth`

| Vector | Class | Local evidence |
|---|---|---|
| V1 | E | SOURCE_VALIDATED: common authorization service fails closed on engine unavailability |
| V2 | E | SOURCE_VALIDATED: worker/authorization failure is not an allow |
| V3 | E | SOURCE_VALIDATED: bounded worker timeout; live Traefik forwardAuth run NOT_EXECUTED |
| V4 | I | SOURCE_VALIDATED: invalid auth response is rejected |
| V5 | I | SOURCE_VALIDATED: incomplete auth response is rejected |
| V6 | P | SOURCE_VALIDATED: peer-local authorization connection closes |
| V7 | P | NOT_EXECUTED: live upstream-close run |
| V8 | P | NOT_APPLICABLE: forwardAuth has no SPOE HELLO |
| V9 | P | SOURCE_VALIDATED: per-write `MSG_NOSIGNAL`; live reset NOT_EXECUTED |
| V10 | P | SOURCE_VALIDATED: incomplete authorization request is denied |
| V11 | P | NOT_APPLICABLE: forwardAuth does not inspect upstream response body |
| V12 | C | SOURCE_VALIDATED: bounded authorization worker shutdown |
| V13 | C | SOURCE_VALIDATED: worker exit cannot become an allow |
| V14 | L | SOURCE_VALIDATED: bounded worker admission; live parallel run NOT_EXECUTED |
| V15 | L | SOURCE_VALIDATED: bounded header/body handling |
| V16 | A | SOURCE_VALIDATED: normal authorization control remains unchanged |
| V17 | U | SOURCE_VALIDATED: worker sockets are closed; live Traefik FD audit NOT_EXECUTED |

### Traefik Native UDS

| Vector | Class | Local evidence |
|---|---|---|
| V1 | E | SELF_TEST_PASS: engine service startup/configuration checks are bounded |
| V2 | E | SELF_TEST_PASS: engine failure is returned as a protocol error |
| V3 | E | SELF_TEST_PASS: a silent UDS peer reaches the configured transaction timeout, closes only that FD, makes the transaction terminal, and a new Allow transaction succeeds |
| V4 | I | SELF_TEST_PASS: a validly framed but invalid RESULT opcode is rejected, discarded, and followed by a fresh Allow transaction |
| V5 | I | SELF_TEST_PASS: a truncated RESULT frame is rejected, discarded, and followed by a fresh Allow transaction |
| V6 | P | SELF_TEST_PASS: request-context cancellation interrupts blocked UDS reads and writes, closes only that connection, and a fresh Allow transaction succeeds; it does not attribute an HTTP client reset |
| V7 | P | NOT_EXECUTED: live Traefik upstream-close run |
| V8 | P | SELF_TEST_PASS: framed protocol validation rejects incomplete input |
| V9 | P | SELF_TEST_PASS: UDS reset and 64 non-reading peer RESULT writes do not kill the service |
| V10 | P | SOURCE_VALIDATED: incomplete request frame is rejected |
| V11 | P | SELF_TEST_PASS: incomplete/oversized response is rejected |
| V12 | C | SOURCE_VALIDATED: active sockets are shut down during service stop |
| V13 | C | SOURCE_VALIDATED: bounded worker wait uses controlled restart on stuck engine |
| V14 | L | SELF_TEST_PASS: 64 non-reading peers fill the worker bound; an additional peer is not served before the write deadline |
| V15 | L | SELF_TEST_PASS: response and frame limits are enforced |
| V16 | A | SELF_TEST_PASS: a fresh Allow transaction succeeds after timeout, cancel, invalid result, incomplete result, reset, and the 31.0-second non-reading-peer deadline |
| V17 | U | SELF_TEST_PASS: cancel read/write, timeout, invalid/incomplete result, reset, write-deadline, and ownership-replacement paths leave no owned UDS or process; repeated Close after cancel is safe |

The Native UDS shutdown path bounds the worker wait. If an uninterruptible
engine call remains after active sockets are shut down, the service removes its
owned socket and exits through the documented controlled-restart path; it does
not free state still reachable by a worker.

The peer-output write deadline is a separate 30-second monotonic deadline,
not an engine-operation or receive timeout. `poll(POLLOUT)` plus nonblocking
`MSG_NOSIGNAL | MSG_DONTWAIT` closes only a non-reading peer at expiry. The
current native service test filled all 64 workers, observed no early follow-up
service, then observed a fresh request at 31.0 seconds and complete socket and
process cleanup; the same case passed under ASan/UBSan.

The Go Native UDS client has a distinct per-exchange engine timeout and
request-context cancellation path. It applies the earlier deadline to the
socket, aborts a blocked read or write on cancellation, closes and discards the
failed transaction connection, and never reuses a partial frame. Component
tests prove timeout, cancel-read, cancel-write, invalid/truncated RESULT,
idempotent Close, cleanup, and fresh Allow follow-ups. They do not claim a live
Traefik client-cancel event, a post-commit retroactive HTTP status, or a host
FD audit.

### lighttpd Stock

| Vector | Class | Local evidence |
|---|---|---|
| V1 | E | SELF_TEST_PASS: current Stock host started and recorded the ABI-correct `native-lighttpd-plugin` connector event |
| V2 | E | NOT_EXECUTED: in-transaction engine failure |
| V3 | E | NOT_EXECUTED: live timeout run |
| V4 | I | NOT_EXECUTED: invalid engine result |
| V5 | I | NOT_EXECUTED: incomplete engine result |
| V6 | P | SELF_TEST_PASS (bounded fallback only): direct client-cancel propagation and a Stock connector event were not observed or claimed; a configured 2-second gateway/proxy backend read-timeout contained the request, logged `read timeout on socket`, and a same-host `200` follow-up succeeded |
| V7 | P | SELF_TEST_PASS: raw truncated upstream response closed and the bounded harness completed its cleanup; this is host/transport evidence, not a claim of a typed Stock connector event |
| V8 | P | NOT_APPLICABLE: Stock module has no agent handshake |
| V9 | P | NOT_EXECUTED: live reset run |
| V10 | I | NOT_EXECUTED: premature request-body end |
| V11 | P | SELF_TEST_PASS: raw truncated upstream response closed and the bounded harness completed its cleanup; this is host/transport evidence, not a claim of a typed Stock connector event |
| V12 | C | NOT_EXECUTED: live Stock shutdown acceptance |
| V13 | C | NOT_EXECUTED: live module-termination acceptance |
| V14 | L | NOT_EXECUTED: parallelism acceptance; a separate bounded eight-request HTTP/1.1 run passed but does not fill this vector |
| V15 | L | NOT_EXECUTED: maximum size/resource-limit acceptance |
| V16 | A | SELF_TEST_PASS: same-host follow-up after the bounded fault paths returned `200`, and the identity control still returned `200 -> 403 -> 200` |
| V17 | U | SELF_TEST_PASS: pidfd/session/port/UDS cleanup receipts passed for the first and replacement host; this does not promote the unexecuted V12--V15 vectors |

The Stock raw-event identifier is selected from the same compile-time ABI
boundary as the streaming hooks: unpatched headers emit
`native-lighttpd-plugin`; the patched streaming-hook ABI emits
`patched-native-lighttpd`. The focused identity run validates only provenance,
P1 Allow/Block/follow-up behavior, and PID/listener cleanup; it does not fill
the remaining Stock body, timeout, peer, shutdown, or parallelism vectors.
A current bounded lifecycle run under
`lighttpd-stock-lifecycle-v6-v10-20260825T100000Z` exercised the Stock host and
replacement host. For V6, the client-close probe did not observe direct
client-cancel propagation or a typed connector event; the 2-second gateway/
proxy backend read-timeout was the explicit containment fallback, emitted the
host `read timeout on socket` marker, and was followed by a same-host `200`
control. The raw V7/V11 upstream-truncation fixture completed, eight bounded
parallel HTTP/1.1 requests returned `200`, and host termination produced client
EOF followed by restart controls `200 -> 403 -> 200`. These are bounded
host/transport observations; they do not promote V12--V15 or full 17-vector
acceptance. The pidfd/session/port/UDS receipts passed for both the first and
replacement host. The older five-second timeout receipts remain retained as
historical FND-PARENT-0311 evidence and are not silently rewritten.

### lighttpd Patched

| Vector | Class | Local evidence |
|---|---|---|
| V1 | E | SELF_TEST_PASS: patched host runtime smoke started, returned baseline `200`, and recorded the connector event |
| V2 | E | NOT_EXECUTED: in-transaction engine failure |
| V3 | E | NOT_EXECUTED: live patched-host timeout run |
| V4 | I | NOT_EXECUTED: invalid engine result |
| V5 | I | NOT_EXECUTED: incomplete engine result |
| V6 | P | SELF_TEST_PASS: 27/64 benign and P2-marker TCP RST cases leave the host alive and a fresh follow-up returns `200` |
| V7 | P | NOT_EXECUTED: controlled upstream receipt recorded 5/64 bytes followed by a five-second frontend timeout, not EOF/defined error or immediate cleanup before host stop; FND-PARENT-0311 |
| V8 | P | NOT_APPLICABLE: patched module has no agent handshake |
| V9 | P | SELF_TEST_PASS: TCP RST during request processing is contained; normal and ASan/UBSan hosts have no abort/sanitizer diagnostic |
| V10 | I | SELF_TEST_PASS: premature request-body TCP RST emits no synthetic P2 abort; independent follow-up returns `200` |
| V11 | P | NOT_EXECUTED: partial response receipt does not prove that the frontend stream completed or released transaction-local state before host stop; FND-PARENT-0311 |
| V12 | C | NOT_EXECUTED: live patched-host shutdown |
| V13 | C | NOT_EXECUTED: live module termination |
| V14 | L | NOT_EXECUTED: parallel host run |
| V15 | L | SELF_TEST_PASS: request-body 33/64 bytes exceeds the configured 32-byte limit and returns `413`; 32 bytes remains `200` |
| V16 | A | SELF_TEST_PASS: baseline/32-byte Allow `200`, ordinary P2 marker `403`, same-wording ordinary `403`/`451`, and follow-up controls pass; V7/V11 post-fault control remains NOT_EXECUTED |
| V17 | U | SELF_TEST_PASS: normal and ASan/UBSan runs retain event evidence and remove PID/listener after RST, success, and limit paths; V7/V11 immediate cleanup remains NOT_EXECUTED |

The patched-host resume callback advances `resp_fn_step` by
`sizeof(*plfd)`, matching the record pointer stride. The Common Runtime maps
only a raw disruptive request-body intervention with original `403`, no
redirect, and exact engine log `Request body limit is marked to reject the request`
to `413`; ordinary `403` and `451` rules retain their status. This proof is
current patched-lighttpd host evidence, not a complete cross-connector Common
Runtime consumer matrix.

The narrow patched V7/V11 fixture retained only a subsequent legitimate Block
event in its JSONL. It did not observe frontend EOF/defined failure, a separate
connector `peer_error` event, or immediate stream/FD/transaction cleanup
before the controlled host stop. Its partial response, later controls, and
post-stop cleanup are not V7/V11 promotion evidence; FND-PARENT-0311 tracks
the required raw upstream/frontend closure harness.

## Configuration-documentation boundary

The generated files under `examples/*/configuration-reference*.md` were not
edited. Their generator and its CI checks are outside this task's scope.
`connectors/haproxy` source/direct documentation is canonical for the SPOP
worker default and bounds, and the Envoy `ext_proc` service JSON/direct
documentation is canonical for stream-idle and concurrent-stream settings until
the generator can be changed in a separately authorized CI task. This is a
documented evidence boundary, not an assertion that generated references are
current.

## Residual risks and required next evidence

The local source and focused self-tests cover the implemented safety controls,
including the SPOP peer-isolation runtime test, Traefik UDS runtime test, and
Envoy `go test -race ./...`. Full live host runs for all ten routes, complete
TLS/HTTP/2/HTTP/3 matrices, and process/FD leak audits remain
`BLOCKED_ENVIRONMENT` or `NOT EXECUTED` where shown above. In particular,
uninterruptible native engine calls can require the documented controlled
restart; they must not be described as graceful in-process cancellation until a
host-specific test proves it.

Before closing a finding, rerun its original reproducer and its positive
follow-up control against the selected host, retain event/process/port/UDS
evidence, and then update the corresponding finding record.
