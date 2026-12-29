# Rust HAProxy SPOP agent and native HTX filters

**Language:** English | [Deutsch](README.de.md)

`haproxy_modsecurity_spoa` runs the existing shared Core Runtime on one native
owner. A complete SPOP request runs P1/P2; an allowed request publishes an opaque
`response_handle` for private MRC1-v3 P3/P4 on the same original native context.
All engine calls use the native bridge and modsecurity-rs. The optional
`native-htx` feature supplies a native HTTP/1 response-companion filter. Combined
with `native-engine`, it also supplies the separate direct `haproxy-htx` engine
path. Complete profile acceptance and full migration remain unfinished.

## Start and configuration

Build with the explicit external SDK and target directories described in the
[workspace guide](../README.md). The selected tested SDK is libModSecurity
3.0.19; the native bridge requires at least 3.0.18.

```ini
enabled=on
rules_file=/private/haproxy/modsecurity.conf
event_path=/private/haproxy/events.jsonl
request_body_mode=streaming
response_body_mode=streaming
phase4_mode=safe
response_companion_pending_limit=64
response_companion_total_limit=128
response_companion_ttl=30000
```

```sh
MSCONNECTOR_HAPROXY_SPOP_RUN_ID=operator_run-1 \
  "$CARGO_TARGET_DIR/debug/haproxy_modsecurity_spoa" \
  --config /private/haproxy/runtime.conf \
  --listen 127.0.0.1:18190 \
  --companion-socket /private/haproxy/response.sock
```

The private socket parent must already be an absolute, owner-controlled 0700
directory. Core checks ancestors, ownership and symlinks, creates a 0600 socket,
checks actual kernel peer UID/GID against the service's effective identity and
removes only its own socket inode. Binding succeeds before readiness or any
handle publication. Cross-identity peers require further operational work.

| Option | Meaning/default |
| --- | --- |
| `--config PATH` | Required shared Runtime configuration |
| `--listen ADDRESS` | Required literal `127.0.0.1`, nonzero port |
| `--companion-socket PATH` | Required absolute private MRC1 endpoint |
| `--max-connections N` | SPOP sockets including pending I/O/health checks; default 16, range 1..64 |
| `--io-timeout-ms N` | Whole SPOP read/write budget and signal grace; default 2000, range 1..300000 |
| `--max-sessions N` | Accepted TCP/SPOP sessions before draining, including health checks; default 0/unlimited |
| `--check-config` | Load/check the config and native rules, then exit; requires `--config` |

These are bounded single-owner options, not the retained C worker/default/CLI
contract. Runtime companion quotas retain their existing maximum 1024. Pending
claim time is at most five seconds or the configured shorter TTL; a claim starts
the configured whole-context TTL. MRC1 frame I/O uses positive
`late_intervention_timeout`, otherwise the SPOP I/O budget. Operator run IDs are
at most 80 ASCII letters/digits or `._-`; SPOP/HTTP fields cannot select them.
Static/expression transaction-ID overrides are refused: the validated HAProxy
unique ID is the original transaction/event ID. Core's separately generated
canonical context ID and opaque handle remain unchanged. HTTP headers retain
their original names/values; no synthetic request-ID header is inserted.

## Wire and ownership boundary

The service shares the existing SPOP 2.0 frame/HELLO/sample decoder. It advertises
no fragmentation or pipelining capability. Frames are at most 65536 bytes;
request IDs at most 63 bytes and targets at most 4095 bytes. Real sampled client
and server endpoints, HTTP version, headers, body field and exact `body_len` are
required. Binary and text header samples must agree if both are supplied.
Only complete HTTP/1.0, HTTP/1.1 and HTTP/2.0 samples enter native processing.
HTTP/2 needs an explicit Content-Length even for zero bytes; empty HTTP/1 may
omit it. Ambiguous lengths, Transfer-Encoding and incomplete samples receive
fail-closed admission ACKs, without invented native limits or EOS.

ACKs retain transaction-scoped `blocked`, `action`, `status`, `phase`, `rule_id`,
`redirect_url`, fixed public `error` and optional `response_handle` fields.
The original unclaimed context stays guarded through the complete ACK write.
Partial/error/deadline/cancel drops revoke it with the actual technical cause;
an observer that already claimed it retains ownership. Encoding, queueing or an
ACK write is no evidence that HAProxy emitted an HTTP status or stopped a client.
Only the trusted MRC1 peer can report an OUTCOME on that original context.

MRC1 requires P3 and COMMIT before body chunks/EOS. It retains the native
requested decision: an ordinary committed rule remains a Deny RESULT, while a
permitted Off/Safe continuation is acknowledged separately as a LogOnly OUTCOME.
The unchanged canonical profile declares no Strict postcommit action, so Strict
configuration fails before readiness. Native response Reject has its dedicated
successful EOS/body-limit flag and native 403; a LogOnly OUTCOME is refused even
under Safe. Invalid confirmation consumes the transport. No physical abort is
inferred from a RESULT or connection close.

SIGTERM/SIGINT stop SPOP admission and drain within the configured grace.
Dropped socket futures clean active contexts before typed pending shutdown.
Frames, copied endpoint text and handles are wiped on drop. Registry admission,
expiry and P5/free remain Core-owned, including the actual refusal cause before
consumed handoff cleanup. Native callbacks are synchronous and not hard-preempted.

## Native HTX response observer

Linux `native-htx` generates declarations from the exact selected HAProxy
headers and actual build flags. The current overlay contract selects 3.2.28.
The build helper verifies the archive digest, every original member and the
materialized source copy; it copies no project C filter and patches no source.
The selected SDK's license/header notices stay with its source tree.

With a pristine extracted archive, the task's existing external `BUILD_ROOT`,
Rust/Clang tools and external Cargo cache selected:

```sh
python3 modsecurity-connectors/haproxy/tools/build-native.py \
  --source "$HAPROXY_SOURCE" --archive "$HAPROXY_ARCHIVE" \
  --build-root "$BUILD_ROOT/haproxy-rust"
```

The output must be fresh, external and below `BUILD_ROOT`. Native Make paths
permit ASCII letters, digits and `/._-`; custom C ABI/compiler/Make/target
overrides fail. The helper builds `--no-default-features --features native-htx`,
statically links Rust and emits source/lock/compiler/artifact provenance. A build
review alone does not qualify HTTP behavior.

Place the native filter after the request-side SPOE filter on the frontend:

```haproxy
filter modsecurity-htx response-companion-socket /private/haproxy/response.sock response-companion-uid 1000 response-companion-gid 1000 response-companion-timeout-ms 2000 phase4-mode safe
```

Replace the example UID/GID with the service's actual effective identity. This
bounded role uses the same identity for HAProxy and the private service, the
private 0700 parent and real kernel credentials. The frontend must still send
the SPOP request check, enforce its deny decision and fail closed without a
complete ACK. The separately delivered on-demand Framework lane provides the
tested combined configuration in [Framework Draft PR #307](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/307).

The observer claims `txn.modsec.response_handle` using Core's existing MRC1
client. It creates no second engine/transaction or Tokio runtime inside HAProxy.
P3 reads the current HTX analysis position after informational replies; empty
payload callbacks invent neither bytes nor EOS. DATA is consumed once and actual
end/reset/reply/detach callbacks retain or cancel the original owner. Early
resets keep an unconsumed P3 handle; resets after P3 cancel without replay. Peer
ownership leaves the context before reentrant host operations; detach nulls its
pointer before freeing it.

Headers are conservatively sealed at the forwarding boundary before MRC1 body
processing; COMMIT alone proves no client write. Off/Safe late rules continue
with an explicit LogOnly outcome. Authenticated native Reject stops the owned
HTTP/1 stream and remaining queue even under Safe; confirmation follows the
actual host operation. This proves neither TCP RST nor multiplexed stream reset.
The backend Runtime owns phase-4 policy. The filter accepts Off/Safe and refuses
Strict, matching the unchanged profile's zero Strict capability. Client-only
builds refuse `rules-file`; mixed companion/direct options and unsupported
request protocol versions fail closed.

Native MRC1 calls wait synchronously within their budget on the HAProxy thread.
Four parallel fixture requests do not qualify CPU workers or blocking/hard-hang
isolation.

## Native direct HTX engine

With explicit `MODSECURITY_INCLUDE_DIR` and `MODSECURITY_LIB_DIR` selecting the
reviewed native SDK, add `--direct-engine` to the build helper above and use a
fresh build directory. This selects `native-htx,native-engine`, links the selected
SDK with an explicit runpath and records its protected library digest in the
build review. The default helper invocation remains the companion-only build.

The direct frontend uses these native options:

```haproxy
global
    nbthread 1
# In an HTTP frontend:
filter modsecurity-htx rules-file /private/haproxy/modsecurity.conf events-file /private/haproxy/events.jsonl phase4-mode safe
```

`rules-file` is required; `events-file` is optional and `phase4-mode` defaults to
`off`. Off/Safe are accepted. Strict is refused against the canonical profile's
unchanged zero capability. Duplicate file options, missing values, unknown
options and mixed companion/direct configuration are refused. The last explicit
valid phase-4 setting wins. The current direct owner requires actual
`global.nbthread=1`; this is an admission boundary pending the required multicore
implementation, not a replacement for it.

The generated selected-build ABI supplies request/response HTX views, real
frontend endpoints and `stream.uniq_id`. The event ID is
`haproxy-htx-<native-stream-id>`, independent of request headers. Optional trusted
`MSCONNECTOR_HAPROXY_HTX_RUN_ID` identifies operator-selected runs. P1 through
P4 use one original Core Runtime transaction through modsecurity-rs; P1 TX
variables remain available to P3/P4. Core retains policy, counters, original
events and P5/free ownership. Configuration and outstanding sessions retain
their own ruleset lifetimes while sharing one native process engine. Native
handles stay on their owner thread; the direct production path starts no Tokio
runtime.

DATA is offered once, and only real end callbacks finish request/response bodies.
Direct request inspection streams input: an application may receive request
bytes before P2 denies. This path does not promise request withholding. Headers
are conservatively sealed before response body forwarding; this alone proves no
client write. Off/Safe late continuation uses Core's existing policy; native
Reject remains terminal under Safe, including after commitment. Physical host
operations precede outcome acknowledgement. Unknown unfinished ownership records
a Connector error without inventing client cancellation or EOS. Native SDK
execution remains synchronous; deadlines, process workers and hard-hang
isolation still require their separate implementation and acceptance.

## Verification and remaining acceptance

Executable SDK tests use actual loopback TCP/private UDS and libModSecurity
3.0.19. They cover P1/P2/headers/identity, P3/P4 dependent on a P1 native TX
variable, Off/Safe/native limits, quota/expiry/recovery, partial frames, typed
cancel, signal cleanup and unsafe startup. Component tests exercise real kernel
credentials and deterministic partial ACK error/deadline/cancellation on the
production delivery future with the actual SDK. Original event links, one
cleanup and absence of invented HTTP-peer disconnects are checked. Independent
Common hash recomputation and real HAProxy HTTP action proof remain separate.

The retained `haproxy_spop_request` is explicitly a request-only diagnostic
compatibility entry. It does not activate this canonical companion profile.
Complete native direct HTX/actual-host/C-peer qualification, full operational
CLI/config/default/worker compatibility, all host/protocol/version/differential/
fault/fuzz/mutation/load/reload checks and multicore/hard-hang isolation remain
required. The default library build does not enable native filter registration.

The source-bound actual HTTP/1 lane checks 45 requests/45 original native
contexts/220 independently verified Common events. It covers P1/P2 deny, P3
deny/redirect, P1 TX variables surviving P3/P4, HEAD/204/304, separate and
coalesced 100 replies, client first bytes before upstream EOS, Off/Safe/native
Reject, four parallel requests per ordinary mode, active-owner SIGTERM, a real
IPC deadline with recovery, client reset and premature upstream close. Failures
retain the original typed cause and one cleanup without invented EOS/outcomes.
Processes, origin/relay threads and private sockets are removed. These bounded
fixtures do not qualify the full protocol/version/error/load matrix.

### Two original P1 cases on HAProxy 3.2.28 (2026-12-29)

The runtime producer pair is Parent
`cbc0a6c23f6420417ed8f365f8f37ba7cba81e3c` / Framework
`8d2c8b241aab4b48babb9c9ed51b935878fd9a55`. Both unchanged original P1
cases ran against freshly built stock HAProxy 3.2.28 with physical Rust 1.100.1
and 1.90.0, using the unchanged libModSecurity 3.0.19 SDK through modsecurity-rs.
Each compiler has a fresh host and Rust static library, the selected 3.2.28
ABI/header flags, a same-context preflight and an actual SDK identity probe;
ELF producer metadata confirms the selected compiler.

| Physical Rust | HTTP requests | Original native transactions | Common events | Normal P5 cleanups | Origin dispatches |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1.100.1 | 2 | 2 | 6 | 2 | 0 |
| 1.90.0 | 2 | 2 | 6 | 2 | 0 |
| Total | 4 | 4 | 12 | 4 | 0 |

The two definitions remain `deny_header_marker_403.yaml` and
`deny_with_alternative_status.yaml` in the Framework's
`tests/cases/no-crs-baseline/`. Original rules, inputs, expectations and YAML
bytes are unchanged. Rule 1100001 produces HTTP 403 with audit message
`no-crs phase-1 deny`; rule 1100002 produces HTTP 429 with
`no-crs phase-1 alternative status`. The existing baseline preamble and audit
macros are retained. The complete client bodies have identical SHA256 on both
compilers: 403 is 93 bytes with
`0d3e98ca727fc1201b436170af5a63f23348aaf146a3ac6234f6c4da283e8b34`;
429 is 117 bytes with
`ae138caf8767f7be2fe6f47f1663b0e2e28d903264707aa9b6f73bb7b223902c`.
Original-request identity combines unchanged source serialization with actual
method/URI/access, native transaction and rule observations. Only the required
default Host is supplied when absent; no correlation header is added. There is
no packet or syscall trace claim.

Independent read-only review passes at cutoff 2026-12-29T05:26:57.416879Z,
receipt SHA256
`daf365827c9a6d0824e3142f64f8e63aade35b417c87ece30e9dab8320e3f9e5`.
It reads and verifies the 67-file, 152027-byte runtime evidence manifest SHA256
`132cb99c6af1953477b475e1cef27157a2f888521c05dfeffc9fb74032d6599c`,
including all 12 original Common event hashes and normal cleanup. All recorded
host/controller/build PIDs and process groups, origin threads, four TCP
listeners and the current private UDS root are gone without forced host
termination. A separate earlier setup invocation retains Exit 2, zero hosts and
zero HTTP requests; its correction only supplied `CONNECTOR_TEST_OUTPUT_ROOT`.

This qualifies these two P1 definitions in four HTTP/1 executions with
`nbthread 1`. Buffered P2, Strict, multithreading, reload, SPOP, other host
versions, native heap bounds, production readiness and full-profile acceptance
remain open; coverage is unmeasured. The older 47-case Legacy observation on
3.2.26 is not a new 3.2.28 qualification. Full migration acceptance remains
0/10. Later documentation commits do not constitute new host qualifications.
