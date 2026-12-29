# Traefik Rust components

**Language:** English | [Deutsch](README.de.md)

Current scope, 2026-12-29: HAProxy SPOP/SPOA is retired at the user's request.
Nine profiles remain; complete migration acceptance is 0/9. Ten-profile counts
in dated checkpoints below describe their historical scope.

The crate contains the MSE1 engine service and Rust protocol clients, private
MTP1 binding and an actual asynchronous forwardAuth controller/CLI with one
native owner. The retained C/Go
connector remains the parity reference. Middleware replacement, multicore
process workers and complete host/parity acceptance remain required.

With `native-engine`, `provenance::Provenance` implements Core's `TrustedBinding`.
Create the actual Runtime and CompanionRegistry, bind a distinct unused private
socket, and pass the binding to `http_authorization_service::Service::new`.
The outer owner must regularly call `poll()` alongside authorization and MRC1
work, expire the registry, stop admission and drain before engine teardown.
Native handles retain their existing non-Send/non-Sync boundary. No background
thread or scheduling guarantee is supplied by this binding.

Each poll performs at most one nonblocking operation for each of 128 sessions
and accepts at most one new peer. Partial input cannot block another session.
Reservation lifetime is five seconds; each frame transfer has an absolute
one-second deadline. Admission verifies Linux SO_PEERCRED UID/GID before input.
The socket requires a canonical owned 0700 parent, protected ancestors and an
unused path shorter than 108 bytes; its mode is 0600. Stop/drop removes only the
original socket inode and closes the binding's sessions.

MTP1 v1 uses a 12-byte header and a bounded 391-byte reservation payload:
three validated 1..128-byte identifiers and a false reuse assertion. A reservation
returns a random 64-character capability. HTTP selects it through exactly one
`X-Msconnector-Trusted-Reservation` header. Claim and reply completion require a
live idle private session and occur once. Core removes that selector before P1;
authoritative metadata comes from the private reservation. Tokens, incoming
buffers and outgoing frames are wiped on release; frame Debug is redacted.
Standard constant-time comparison uses the already selected subtle 2.6.1.

After completion, one private query returns the attested authorization status.
A successful response handle is confirmed through the actual owner-thread
registry before output; terminal results carry 64 zero bytes. This confirmation
extends a pending preclaim once. It does not change existing MRC1 authentication
or prove physical HTTP delivery. Early/second queries, EOF and expiry close the
reservation. The owner still controls the corresponding native lease lifetime.

With the explicit libModSecurity SDK selected, run `cargo test -p
modsecurity-connector-traefik --locked` and strict all-target Clippy. Real socket
tests cover one-time use, independent partial input, query/read deadlines,
capacity, expiry and shutdown. A real Runtime test covers private-header removal,
P1/P2 denials, original-handle confirmation/P3/P4 and unwritten-reply revocation.
These are component tests. Framework814fd954 adds the explicit
`traefik-rust-mtp1-peer` lane using the unchanged actual Go observer against
this binding, loopback HTTP authorization, private MRC1 and the original native
Runtime. Published-pair runs389/390 against Parent6014ebb4 passed on Stable and
Rust1.90: four authorizations, two MRC1 sessions, sixteen Common event checks and
four normal cleanups. P1/P2 denials and committed Safe-P4 agree with actual rules
and thirteen inspected bytes. Source/projection/artifact identities and the
explicit SDK loader are checked through teardown; resolved packages match the
Parent lock. See the [versioned Framework guide](https://github.com/Easton97-Jens/ModSecurity-test-Framework/blob/213fa8bfc3e8c04bd0bdb286f85e6fb63a13a453/connector_native_tests/README.md).

The Go outer writer uses an httptest recorder. Actual Traefik-host/physical-client
late actions, direct retained C interoperability, full controller parity,
multicore worker scheduling and all-profile acceptance remain open. The small Go
compatibility-test bridge is a retained reference and must retire at final full
Rust acceptance. Parent gitlink/pins are unchanged; Framework integration uses
the dedicated submodule-update workflow.

## Asynchronous product service

With the explicit SDK selected, build `cargo build -p
modsecurity-connector-traefik --bin traefik_forwardauth_service --locked`.
The executable keeps the existing operator commands:

```sh
"$CARGO_TARGET_DIR/debug/traefik_forwardauth_service" --check-config --config "$CONFIG"
"$CARGO_TARGET_DIR/debug/traefik_forwardauth_service" --serve --config "$CONFIG" \
  --listen 127.0.0.1:9192 --max-connections 8 --connection-timeout-ms 5000
```

Set `MSCONNECTOR_TRAEFIK_FORWARDAUTH_COMPANION_SOCKET` to the MRC1 private path;
its default is `/run/modsecurity/traefik-forwardauth-companion.sock`. Optional
`MSCONNECTOR_TRAEFIK_PROVENANCE_SOCKET` enables the existing private MTP1 binding.
Both endpoints require distinct unused paths and owned 0700 parents/protected
ancestors. Parent directories must already exist. The controller checks/binds
MRC1 before readiness; the retained handoff starts it lazily. This startup-contract
difference remains a parity item. No C/reference build entrypoint is replaced.

`--max-connections` accepts1..64 (default8); the HTTP read deadline starts at
acceptance, including queue time. `--connection-timeout-ms` accepts1..600000
(default5000), with a fresh bounded reply-write budget. `--max-requests` counts
accepted sockets; zero/default is unlimited. At a finite quota, admission stops
and bounded draining covers two HTTP budgets plus the configured companion TTL.
SIGTERM/SIGINT instead applies the shorter connection-timeout grace, also during
quota draining. Remaining local futures are dropped before registry/engine
shutdown. Observer result writes and private reservations drain before normal exit.

HTTP, MRC1v3, MTP1 and registry expiry run on one native owner with bounded scoped
future pools. Actual Tokio waits yield; HTTP yields between chunks even when
data is ready. Native handles never become Send/Sync. Native callbacks retain
their existing non-preemptive budgets; signals cannot interrupt one. This is I/O
concurrency, with no CPU/multicore worker claim. The classic retained observer
route acknowledges late rules as log-only and refuses unsupported Strict mode.
The separate MSE1 executable remains available.

Framework's explicit `traefik-rust-forwardauth-service-peer` mode (`--service`)
runs this actual executable with the unchanged Go peer. Live executable/SDK maps,
four authorizations, two MRC1 sessions, thirteen frame/results, sixteen Common
events and four normal native cleanups are required. Separate actual processes
check one-slot/one-request admission with a408 timeout and SIGTERM after a real
MTP1/MRC1 claim: the original native transaction records local connector failure
and cleanup once, without inventing client/upstream disconnects. Stable/MSRV,
fixed artifact/source/lock bindings and complete endpoint/process cleanup remain
separate checks. Outer Go output is still httptest; true Traefik/WASM/physical
late-action, full protocol/fault/fuzz/mutation/load and multicore acceptance remain open.

## Shared Runtime MSE1 service

The separate `traefik_engine_service` now uses Core's actual `Runtime` and
`RuntimeTransaction` for configuration, body policies, P1-P5, commit/outcome,
events and native cleanup. Its adapter retains MSE1 v1 command/RESULT framing
and the canonical `traefik-native-uds` profile with
`native-traefik-middleware` integration mode.

```sh
"$CARGO_TARGET_DIR/debug/traefik_engine_service" --check-config --config "$CONFIG"
"$CARGO_TARGET_DIR/debug/traefik_engine_service" --serve --config "$CONFIG" \
  --socket "$PRIVATE/engine.sock" --max-workers 64 --max-connections 5 \
  --run-id operator-run
```

Use the [operator configuration](../../connectors/traefik/config/traefik-engine-service.conf)
with an actual absolute `rules_file`. The socket needs an existing canonical
owned 0700 parent and protected ancestors; it is created as 0600 and accepts
same-UID peers. `--max-workers` bounds active local I/O sessions, default 64,
maximum 256. Saturated peers are closed before starting a transaction and do
not consume `--max-connections`. That option counts the total accepted session
quota, rather than simultaneous sessions. Omission means unlimited; explicit
values must be positive. At the quota, the listener closes and active sessions
drain; SIGTERM/SIGINT remains active during draining and cancels local futures
before Runtime teardown. Only the original socket inode is removed.

The service retains a 30-second absolute frame read/native/write budget and
a 300-second session lifetime. Native calls are synchronous on one owner thread;
these limits and signal handling do not interrupt a native callback. CPU/process
workers and hard native isolation remain required migration work. MSE1 payloads
are bounded at 64 KiB and body chunks at 32 KiB. Complete and partially received
payload buffers and the session's copied transaction ID are wiped on release
using the already locked zeroize 1.9.2; only a direct dependency edge was added.

`--run-id` is an optional validated operator identity. It enters Core through
the trusted-run-ID API, never through BEGIN metadata or an HTTP header. It also
prints `traefik_engine_runtime_config=` with actual Runtime scalar values. The
receipt explicitly leaves full configuration, rule loading and Include-closure
attestation false. With no arguments the legacy `TRAEFIK_ENGINE_SOCKET`,
`TRAEFIK_ENGINE_RULES_FILE` and optional `TRAEFIK_ENGINE_PHASE4_MODE` entry
remains available, with streaming body modes and default phase4 `safe`.

The original ten executable/SDK tests cover Allow, P1-P4 rules, Safe/Strict acknowledgements,
body-none EOS, a configured Core header budget and committed native body Reject.
A separate actual Runtime test verifies local owner-abandonment classification
and exactly one cleanup, without invented client/upstream disconnects. The
unchanged Framework protocol script also checks terminal failures, peer reset,
release of 64 nonreading peers on deadline and replaced-socket preservation.
The existing Go client passes 18 native Reject/ProcessPartial cases. A bounded
comparison with the unchanged C service and SDK 3.0.19 agrees on 25 original native
transactions, 119 events, wire results and observed Runtime scalars. Only generated
transaction IDs, timestamps and independently verified event hashes are normalized.

Wire OUTCOME acknowledges the test/client's reported action; these checks do
not prove an actual Traefik HTTP writer or physical late connection abort.
Full host/CLI/configuration/fault/load parity and Go middleware replacement
remain open. A committed native body-limit rejection returns a terminal Runtime
failure because MSE1v1 has no body-limit bit; it cannot become a Safe log-only
continuation. No retained C/Go implementation or build entrypoint is removed.

## MSE1 Rust clients

`engine_request::RequestClient<T>` accepts an existing `Read + Write` transport.
Its owner establishes peer identity and read/write deadlines. The client sends
validated `RequestHead` metadata, chunks of at most 32768 bytes and explicit
request EOS. Allow, LogOnly, Deny and Redirect remain distinct decisions. After
an allowed EOS, or an intervention requiring the caller's action, `handoff()`
transfers the original connection and transaction to
`engine_response::ResponseClient::new`. It opens no second connection and
creates no replacement native context.

The response client sends `ResponseHead` through `begin_response`, then bounded
`append_chunk` calls and `end_response`. `ResponseDecision` is the same decision
type as the request client. `commit(headers_sent, body_started)` reports actual
origin-response writes monotonically: body implies headers, and neither flag
can be reversed. An intervention pauses response processing until the caller
reports its actual `HostOutcome` using `acknowledge_outcome`. Denied and
Redirected carry the applied status. Late LogOnly and Http1ConnectionAborted
retain the original visible response status; acceptance still depends on the
service's configured Safe/Strict policy. MSE1 v1 has no acknowledgement for an
HTTP/2 stream reset.

`finish(self)` consumes the owner and validates FINISH followed by DESTROY. It
requires a completed response or an acknowledged intervention, checks the
original transaction ID through FINISH and an empty ID after DESTROY. Failed
transport, protocol or remote exchanges prevent further commands. Dropping an
incomplete client only drops its transport; it sends no automatic commitment,
outcome or successful finalization.

For the recognized request-body None mode, an allowed request still sends
explicit EOS. A phase-2 intervention already returned by BEGIN can instead
use `acknowledge_request_eos()` on the response owner while preserving the
pending decision. Response-body None has no capability bit in MSE1 v1: callers
using that configuration send response EOS without offering chunks. With the
engine disabled, only a successful connection-phase request EOS is accepted,
and only after the matching connection-phase BEGIN.

These synchronous clients provide the protocol layer for the Rust migration.
The transport and HTTP writer remain caller-owned; the clients do not select a
Wasm API or prove a physical client connection abort. The buffered guest below
has separately bound Allow and buffered-action host evidence below. It applies
precommit interventions; Go middleware replacement, streaming/late-action
parity and complete profile acceptance remain open.

## Buffered WASI handoff guest

The standalone [`wasm-mse1-handoff`](wasm-mse1-handoff/Cargo.toml) package
connects the Rust clients to http-wasm-guest 1.2.0 callbacks. It uses this crate
with `default-features = false`; native Runtime and SDK work stay in the
separate MSE1 service. The explicit `package.workspace` in this crate identifies
the existing root workspace when imported by that separate guest workspace.

Build with an installed `wasm32-wasip1` standard library and an external target
directory:

```sh
cargo build --manifest-path modsecurity-connectors/traefik/wasm-mse1-handoff/Cargo.toml \
  --target wasm32-wasip1 --bin modsecurity-traefik-wasm-mse1 --locked
```

The module is `wasm32-wasip1/debug/modsecurity-traefik-wasm-mse1.wasm` beneath
the selected target directory. Its closed configuration requires the native
socket and actual trusted listener endpoint:

```json
{"unixPath":"/run/modsecurity/traefik-engine.sock","listenerAddress":"127.0.0.1","listenerPort":8080}
```

The SDK supplies method, URI, protocol and client address. Listener identity
comes from this configuration. Request and response buffering are required.
The request callback stores the original session in its context; the response
callback consumes it through response EOS and FINISH/DESTROY. Each exchange
renews a finite 500 ms I/O budget after origin idle time, preserving the
original native lifetime.

The adapter preserves Allow/LogOnly bytes and applies native P1/P2 Deny or
Redirect before calling the backend. P3/P4 interventions replace the buffered
origin response before host release. It clears origin headers, sets the exact
native status and redirect Location, and replaces the body with `request rejected\n`.
Only after those actual SDK calls return does the original MSE1 owner send
OUTCOME and validate FINISH/DESTROY. Request-body None keeps its explicit wire
EOS when a P2 decision already came from BEGIN. No original-response COMMIT is
sent. SDK completion does not prove later HTTP delivery to the client.

Operational failures before a completed host action return a fixed 502 and drop
the original owner. If a later MSE1 acknowledgement/finalization fails after the
SDK mutation completed, the staged intervention stays intact and the owner is
dropped; native normal cleanup and client delivery are not fabricated. A second
SDK body write would append and cannot undo the first mutation. Callers without
a host writer still reject interventions without OUTCOME or finalization. The guest
retains at most 64 KiB of each body and 48 KiB/128 copied headers; SDK temporary
allocations and the host's buffered origin response are additional memory.
These are not total guest or host heap limits.

Both actual Rust 1.100.1 and 1.90.0 pass 26 portable adapter/session tests and
fresh WASI builds. The tests cover all eight P1-P4 Deny/Redirect combinations,
host-callback-before-OUTCOME ordering, failure without false finalization,
NoBody P2 EOS and LogOnly continuation. These remain component results; actual
SDK callbacks and HTTP client results require the separately bound host lane. The existing
Stable/MSRV CI matrix also checks this standalone package after native checks.

### Historical Allow-only host checkpoint

Separate actual Traefik 3.8.3 runs with guest SDK 1.2.0 and native SDK 3.0.19
pass three HTTP executions per compiler: six original native transactions,
30 original events and six normal cleanups in total. The unchanged original
`v3_request_headers_names_pass_no_match.yaml` runs four times, normally and
with measured origin gaps of 750.285129 ms / 750.217218 ms. Two additional
P1-only TX-marker runs check its presence and value 47 in P3/P4. All six
responses pass the expected status 200 and exact 24-byte body checks.

The native markers and ordered events support original transaction/state
continuity through the callbacks. One FD, connection and BEGIN remain an
inference from frozen source plus these runs; no direct syscall, peer-PID or
VM-identity measurement was made. This is the historical buffered Allow-path host
checkpoint, without COMMIT/HostOutcome or physical deny/redirect/late-action
qualification of the new code. Streaming and first-byte semantics remain open.
The SDK still requires BufferRequest and BufferResponse; this bounded guest is
not a complete replacement for the streaming Go middleware.

The runs bind Parent d11f3a92 / Framework 0c3e6f07 in a development combination;
the recorded Framework revision remains unchanged. They do not qualify a clean
standard pair or a verified PR. The SDK's system-PCRE dependency remains outside
same-prefix production qualification. The retained-copy limits above are not
total heap limits. Go middleware replacement and full profile acceptance
remain open; full migration acceptance is still 0/10.

### Qualified buffered action host runs, 2026-12-28

Actual Traefik 3.8.3 / http-wasm-guest 1.2.0 / native SDK 3.0.19 runs pass at
Parent `90690b9b2b40c1e8f1623506081e7c8ecf4af65a` / Framework
`d8fcacc189195f6019a91b274e0b33f9c64038b1`. Each physical compiler, Rust
1.100.1 and 1.90.0, completes 11 HTTP executions, 11 original native
transactions, 51 original Common events and 11 normal cleanups: totals
22/22/102/22. These are eleven scenarios executed twice, with eight actions per
compiler. Six unique original YAML definitions account for fourteen executions;
eight executions use separate state/Redirect markers. Original rules, IDs,
requests, audit requirements and expectations remain unchanged.

The actual clients receive Deny status 403 in P1-P4, original P1 Redirect
status 302 with `https://no-crs.invalid/redirect`, and synthetic P2/P3/P4
Redirect status 307 with exact Locations
`https://example.test/mse1/p2?q=%2f#fragment`,
`https://example.test/mse1/p3?q=%2f#fragment` and
`https://example.test/mse1/p4?q=%2f#fragment`. Every action returns exactly
17 bytes, `request rejected\n`; Allow preserves the expected 24-byte body.
P1/P2 actions dispatch zero origin requests; P3/P4 dispatch one and preserve
the original request assertions.

The native `engine_decision` and separate `phase1_intervention` through
`phase4_intervention` host reports pass independently. OUTCOME reports the
completed SDK response mutation; actual client status, Location, body bytes
and origin dispatch are separate observations. No original-response COMMIT
is sent. In the P2 action receipts `body_bytes_inspected` is zero despite
nonzero `body_bytes_seen`; rule matches and actual responses pass, but these
counters do not establish an exact inspected-byte count.

Four Cargo artifact records have `fresh=false`: one newly compiled native
service and one WASM guest per compiler, built in independent new targets.
All 44 engine/host process groups exit unforced with code zero; fixture threads
and owned sockets are gone. Independent read-only result review passes. The
[existing Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.md)
retains producer identities and the separate earlier schema/parser FAILs.

Connection/BEGIN cardinality and cross-callback ownership remain source-plus-run
inferences, without direct FD/syscall, peer-PID or VM-identity observation.
The runtime binding records the selected development Framework combination;
later Reader heads do not acquire a new host qualification. BufferRequest and
BufferResponse remain required. Retained-copy bounds are not total heap bounds;
streaming, first-byte behavior, late actions, complete Go replacement and full
profile acceptance remain open. Full migration acceptance remains 0/10.
