# Rust HAProxy HTX filters

**Language:** English | [Deutsch](README.de.md)

This crate retains HTX head mapping, the native direct `haproxy-htx` engine and
the native response-companion interface. The SPOP/SPOA transport is retired:
`haproxy_spop_request` and `haproxy_modsecurity_spoa` are removed, with no alias
or fallback handler. Current migration scope has nine profiles; retirement is
not a successful SPOP qualification. Complete HTX acceptance remains unfinished.

## Build the direct HTX filter

Use the explicit external SDK and target directories from the
[workspace guide](../README.md). Select `MODSECURITY_INCLUDE_DIR` and
`MODSECURITY_LIB_DIR` for the reviewed libModSecurity3.0.19 SDK; the native bridge
requires at least3.0.18. With a pristine selected HAProxy archive/source and the
existing external `BUILD_ROOT`, Rust/Clang tools and Cargo cache:

```sh
python3 modsecurity-connectors/haproxy/tools/build-native.py \
  --source "$HAPROXY_SOURCE" --archive "$HAPROXY_ARCHIVE" \
  --build-root "$BUILD_ROOT/haproxy-rust"
```

The current overlay selects HAProxy3.2.28. The unchanged helper verifies archive,
original members and materialized source, copies no project C filter and patches
no upstream source. Selected SDK license/header notices remain. Output must be
fresh, external and below `BUILD_ROOT`; native Make paths permit ASCII letters,
digits and `/._-`. Custom ABI/compiler/Make/target overrides remain refused.
The direct build selects `native-htx,native-engine`, an explicit SDK runpath and
source/lock/compiler/artifact provenance. `--direct-engine` remains a compatibility
alias; the same direct engine is selected without that option. There is no
observer-only WAF build fallback. Build acceptance alone is not HTTP proof.

## Direct HTX configuration

The checked-in [direct HTX example](examples/direct-htx.cfg) uses the Framework's
local evaluation rules fixture and loopback endpoints. Run it from the Parent
checkout; replace the fixture and endpoints for a deployment. A configuration
check does not provide HTTP/runtime acceptance.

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

## Retained response-companion interface

The response-companion client remains in the native source and C API. The builder
always includes the direct native engine; an explicit companion configuration
still requires an original Core context and opaque handle from a compatible private
MRC1 producer. This crate no longer supplies the retired request-side service.
It is not a standalone request-inspection path. Its C API, peer/ownership guards
and host callbacks remain. A frontend that already has a valid original context
may select the existing interface:

```haproxy
filter modsecurity-htx response-companion-socket /private/haproxy/response.sock response-companion-uid 1000 response-companion-gid 1000 response-companion-timeout-ms 2000 phase4-mode safe
```

Use the actual producer UID/GID, the existing owner-controlled0700 socket parent
and matching kernel credentials. A missing original handle/producer is not a
fallback to another transport. No replacement producer or new combined-host
qualification is claimed by this retirement.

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

## Verification and remaining acceptance

The HTX mapper/native component tests and both asynchronous direct-engine SDK
tests remain. Their shared `NATIVE_SDK_TEST_OWNER.lock().await` guard still
serializes actual native owners. Tokio and the futures-aware mutex are retained;
these tests are not replaced with mocks. After retirement, physical Rust1.100.1
passes all3 default library tests (including both actual SDK tests), all3 mock
library tests and strict all-target Clippy offline/locked. Core547/547 and the
nine-profile registry checks pass. Componentf677 additionally passes all13 native-HTX/engine feature tests, strict
feature Clippy and a fresh HAProxy3.2.28 direct-SDK build without the optional
--direct-engine flag. Fresh HTTP-host/MSRV results and qualification of Main
with its additional Envoy test change remain pending. The default library build still does not
register a native filter.

Full direct/companion host, protocol/version, configuration/worker, reload/load
and multicore/hard-hang acceptance remain separate work. The original source-bound
observations below remain historical; they do not qualify this changed crate.

## Historical combined-transport observation

This earlier combined request-side/response-companion result belongs to its
recorded producer source. The transport retirement neither reruns it nor turns
its retired transport into direct-HTX evidence.

The source-bound actual HTTP/1 lane checks 45 requests/45 original native
contexts/220 independently verified Common events. It covers P1/P2 deny, P3
deny/redirect, P1 TX variables surviving P3/P4, HEAD/204/304, separate and
coalesced 100 replies, client first bytes before upstream EOS, Off/Safe/native
Reject, four parallel requests per ordinary mode, active-owner SIGTERM, a real
IPC deadline with recovery, client reset and premature upstream close. Failures
retain the original typed cause and one cleanup without invented EOS/outcomes.
Processes, origin/relay threads and private sockets are removed. These bounded
fixtures do not qualify the full protocol/version/error/load matrix.

## Historical direct-HTX original cases

The dated result retains its exact producer identities, counts and former
scope/acceptance statements. Its former ten-profile denominator and SPOP gap are
historical; current scope retains nine profiles and HTX only.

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
