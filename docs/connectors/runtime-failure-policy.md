# Connector runtime failure policy

**Language:** English | [Deutsch](runtime-failure-policy.de.md)

**Scope:** Apache, NGINX, HAProxy HTX, and lighttpd Patched.

This document is the shared semantic contract for failures, availability, and
cleanup. It separates the intended policy (`implemented policy`) from what was
actually exercised in this checkout (`local evidence`). A source check or a
connector self-test is not a claim that every selected host and protocol was
run.

## Decision rules

The default security decision is fail-closed. A peer-local protocol failure may
close only the affected peer, but it must not turn into an allow decision for a
transaction.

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
| E — engine failure | closed | Abort the current decision and terminate the transaction | Apache/NGINX/lighttpd: `500`; HAProxy: configured closed error (`500`/`503`) | `engine_error` plus connector error log | Current request is denied or fails visibly; operator gets an actionable error | Destroy engine transaction, release body/response buffers, close failed backend/agent stream | New request may start and is tested where `SELF_TEST_PASS` is shown |
| P — peer/protocol abort | closed for the affected transaction; peer-local close is allowed | Close/reset only the affected peer/stream; never continue with a partial decision | HTTP `400`/`502`/`503` as applicable. If HTTP headers are already committed, terminate the incomplete transfer with that committed status; do not invent a retroactive status rewrite. | Connector-owned peer: `peer_error` or `protocol_error`; host-owned upstream: transaction-bound host/proxy error record. A missing record is an evidence gap, never inferred. | One request/peer fails; other peers remain eligible | Cancel stream, close FD, discard partial frame/body, remove transaction state | A fresh peer/request is accepted; no global accept-loop block |
| I — invalid/incomplete engine result | closed | Treat the result as unusable and abort the current transaction | Same closed status as E; no partial allow | `invalid_engine_response` or `incomplete_engine_response` | Request is denied; malformed engine data is never trusted | Free parser/result buffers and destroy transaction exactly once | Follow-up request gets a fresh engine transaction |
| C — cancel/shutdown | closed for in-flight work | Propagate cancellation, close stream/connection, and stop accepting new work during shutdown | HTTP `499`/`503` or host-specific closed status | `cancelled` or `shutdown` | Current work ends; operator sees bounded shutdown or controlled restart | Idempotent cancellation, bounded worker wait, FD/UDS removal; controlled restart if an engine call remains stuck | After restart/new listener, a control request is accepted |
| L — limit/admission | closed | Reject only the over-limit request/stream before unbounded state allocation | HTTP `413`/`431`/`503`; protocol limit error | `limit_rejected` | Caller receives a bounded rejection; service remains available | Release admission slot and partial buffers | A request within limits succeeds |
| A — legitimate control | configured allow/block decision | Preserve the engine and rule decision; do not change security semantics during recovery | Normal configured status, including a deliberate block | `decision` | Positive control remains positive; block control remains blocked | Normal success cleanup | Must succeed after V1–V15 failures |
| U — cleanup assertion | n/a (inherited from preceding class) | Verify process, port, UDS, stream, and transaction state are gone or defined | No stale listener/stream; preceding status remains observable | `cleanup_complete` or `cleanup_error` | Operator can safely retry/reload; leaks are actionable defects | Double cleanup is harmless; missing cleanup is a finding | Next request is not prevented by stale state |

`SELF_TEST_PASS` means a local connector-owned runtime/self-test exercised the
described path and returned success. `SOURCE_VALIDATED` means focused source or
contract tests passed. `BLOCKED_ENVIRONMENT` means the repository did not have
the selected host/runtime prerequisite. `NOT_EXECUTED` means no claim is made.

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

## Residual risks and required next evidence

The local source and focused self-tests cover the implemented safety controls.
Full live host runs for all
listed routes, complete TLS/HTTP/2/HTTP/3 matrices, and process/FD leak audits remain
`BLOCKED_ENVIRONMENT` or `NOT EXECUTED` where shown above. In particular,
uninterruptible native engine calls can require the documented controlled
restart; they must not be described as graceful in-process cancellation until a
host-specific test proves it.

Before closing a finding, rerun its original reproducer and its positive
follow-up control against the selected host, retain event/process/port/UDS
evidence, and then update the corresponding finding record.
