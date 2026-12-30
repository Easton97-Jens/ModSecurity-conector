# Shared Rust core

**Language:** English | [Deutsch](README.de.md)

The crate owns connector-neutral types, validation and the shared Runtime.
RuntimeOps supplies the actual engine adapter. The HTTP authorization components
require an explicitly selected P1/P2 route with companion P3/P4 and a bounded
registry. Profiles and trusted provenance are selected by the adapter.

The optional `phase_release::PhaseRelease` gate records final P1/P2/P3
allow verdicts in order. `new()` or `Default` starts at P1. Only
`record(phase, 1)` advances; other verdicts, duplicates, out-of-order input and
P4 records latch a terminal stop. `check(Phase::RequestBody)` becomes
`ReleaseStatus::Ready` after P2, and `check(Phase::ResponseHeaders)` after P3.
Other query boundaries return `ReleaseStatus::Stop` without changing the state;
in particular a P4 query does not latch a stop. `stop()` is idempotent.
`ReleaseStatus` retains Stop=-1, Wait=0 and Ready=1 without exposing a C ABI.

```rust
use modsecurity_core::{
    phase::Phase,
    phase_release::{PhaseRelease, ReleaseStatus},
};

let mut gate = PhaseRelease::new();
assert!(gate.record(Phase::RequestHeaders, 1));
assert_eq!(gate.check(Phase::RequestBody), ReleaseStatus::Wait);
assert!(gate.record(Phase::RequestBody, 1));
assert_eq!(gate.check(Phase::RequestBody), ReleaseStatus::Ready);
assert!(gate.record(Phase::ResponseHeaders, 1));
assert_eq!(gate.check(Phase::ResponseHeaders), ReleaseStatus::Ready);
```

The gate receives no body bytes and does not determine native finality. The
host still owns buffering, limits, framing, timeouts, transport and transaction
lifetime, and must record `1` only for an actual final non-disruptive result.
Safe references and private state replace nullable raw gate pointers. Construct
a fresh gate for another transaction. The matching C reference header/test
are retired after qualification of this Rust contract.

## Event protocol bytes

`event::Protocol::requested_protocol` borrows `Option<&[u8]>`, preserving the
original protocol bytes through event validation and JSON escaping. Text callers
can pass `Some(protocol.as_bytes())`. Invalid UTF-8 bytes use the existing
bytewise JSON escapes. The original NUL rejection and 32-byte destination bound
still apply; event hashing retains the field's position and C-string terminator.

## Controller failures at companion handoff

`CompanionRegistry::handoff` records an actual refusal cause before consuming
and cleaning its transaction; accepted handoff still requires completed P1/P2.
Admission counters and native ownership remain registry-owned. The original
host transaction ID and Core-generated canonical context ID are separate.

`revoke_handle_with_error` and `shutdown_with_error` accept only Connector,
Protocol, EngineTimeout, EngineUnavailable or InvalidEngineResponse. Invalid
causes leave pending state untouched; they cannot invent an HTTP-peer cancel or
native body limit. Revoke affects only an unclaimed context. Shutdown closes
admission and waits for active observers to relinquish their leases. Native
cleanup runs outside the registry lock and retains total capacity until free.
Prior native/technical failure is preserved. The old `revoke_handle` timeout
behavior and old `shutdown` API remain available unchanged.

## Incremental authorization input

`Service::begin(&request_head, declared_length)` starts the actual Runtime
request without a body read. A P1 denial or failure is ready immediately;
`remaining()` is zero. Otherwise the owner can pause this authorization and run
another request, poll a private peer or expire registry entries between chunks.
The immutable original head stays borrowed until completion, including its
private selector; native P1 receives the same stripped headers as before.
Raw metadata, including non-UTF-8 URI bytes, is preserved without another copy.

`Authorization::append(&chunk)` accepts 1..=16 KiB, never more than the remaining
declared entity. Native limits and body policy still apply; the session adds no
body buffer. An invalid or failed append cleans native state immediately and
retains its first failure. Later appends cannot replace that result. Call
`finish()` when remaining reaches zero: it consumes the session, finishes P2
and completes the original private binding before returning the original native
transaction's response lease. In body mode none, Runtime finishes P2 during
request start; an empty entity is accepted and a declared entity is refused.

Premature `finish()` fails400. `abort(error)` retains read-error mapping
(timeout408, other failures400); dropping an unfinished session cleans its native
transaction without attesting an HTTP reply. A failed private completion revokes
the unpublished lease. Existing `authorize_stream` and `authorize_buffered`
delegate to this same path. The synchronous TCP adapter and the asynchronous
adapter below both use it. Keep native state on its owner and bound transport
queues/deadlines; interleaved I/O does not create another CPU worker.

## Authorization output ownership

`runtime::http_authorization_service` separates response data from the native
lease so I/O work can run independently while native state stays on its owner.

| Type | Responsibility |
| --- | --- |
| `Reply` | Authorization decision and ownership of an unpublished pending handle |
| `EncodedReply` | Bounded owned HTTP bytes, wiped on drop, with no native handle |
| `WriteReceipt` | Owner-side guard retaining the original reply through transport acknowledgement |

Call `Reply::prepare()` on the Runtime owner. It consumes the reply and returns
the receipt plus encoded bytes. Only the bytes may move to an I/O worker. They
contain private capability fields and must never be logged. The same validated
status, redirect, marker and size rules apply as to the synchronous writer; a
complete response remains below 2048 bytes. Debug is deliberately absent.

The I/O adapter must enforce an absolute write deadline and acknowledge success
only after the whole authorization response has been written to its socket.
Keep the receipt on the registry owner until then and call `written()` exactly
once. Queueing, encoding or a partial write supplies no such acknowledgement.
Drop the receipt on failure, cancellation or abandonment. Serialization failure
also drops the consumed reply. Both cases revoke an unclaimed pending handle.
An observer that already claimed the original transaction retains sole ownership
through release/TTL; a failed write cannot reclaim it from that observer.

`Reply::write_with()` uses this same prepare/write/acknowledge path for the
existing synchronous adapter. Native auto-traits remain unchanged: Runtime,
registry, transactions and native receipts retain their actual thread affinity.
No unchecked Send/Sync is introduced. This acknowledgement concerns the private
authorization response; eventual upstream/end-client delivery is a separate fact.

## Asynchronous owner I/O

`runtime::async_io::AsyncStream` supplies executor-neutral reads/writes with
absolute monotonic deadlines. `AsyncFrameStream` adds actual kernel peer UID/GID.
Neither imposes Send on a native future or adds a new dependency. Adapters must
yield while waiting and acknowledge only complete writes.

HTTP `tcp::Connection::into_async` converts the original checked socket without
refreshing its accepted read deadline or replacing its kernel endpoints.
`AcceptedConnection::serve_async` retains admission through I/O/native cleanup.
The future borrows its owned head, wiped on drop, across body awaits and uses the same parser,
mapper and Authorization pipeline, yields between chunks, and retains its write
receipt until the whole HTTP reply succeeds. Drop/cancellation cleans that state.

MRC1 `Connection::new_async` checks the same explicit peer/limits. Its consuming
`serve_next_async(self)` returns the connection after a whole frame/result.
Cancelling the future drops its connection, wiped partial frame and original
native lease. A caller cannot reuse partially consumed input. Sync and async
paths share frame validation, native sequencing and result encoding; wire v3
does not change. The [Traefik guide](../modsecurity-connectors/traefik/README.md)
describes the actual Tokio adapter, bounded local controller and CLI.

`profile_registry` exposes nine canonical setup identities, with IDs
`1,2,3,5,6,7,8,9,10`; value `4` stays reserved for the retired transport.
The separate `lighttpd-stock-native-translation` route is resolved only by
`find_route("lighttpd", "stock-lighttpd")`, shares the stock profile ID and
declares direct P1/P3. It is not a tenth canonical profile or a canonical-name
alias. Unknown/mixed routes have no fallback. Route contracts do not establish
host qualification; full migration acceptance remains open at `0/9`.

## Validation and remaining work

The phase-release increment passes an actual full Core all-target build,
561 unfiltered library tests (including 14 new phase-release tests), and
all-target Clippy with `-D warnings` on physical Rust `1.100.1`. The earlier
standalone gate/Phase checks pass 16 tests each on `1.100.1` and `1.90.0`;
those are separate results. Full Core MSRV and host acceptance on this source
remain `NOT_RUN`. The current [migration record](../reports/audits/change-records/CR-20261230-rust-profile-completion.md)
retains the exact scope and artifacts; a passed Core check is not a complete
connector/profile acceptance.

The native integration test transfers only encoded data and a real TCP socket
to an I/O thread. The owner exercises abandoned and failed writes, acknowledged
writes followed by original-transaction P3/P4, and receipt release after an
observer already claimed the transaction. Existing Core/native/HTTP checks retain their recorded compatibility scope;
exact commands/results live in the paired
[Change Record](../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.md).

Six Core cases cover interleaved bodies, input bounds, incomplete/failed/dropped
input, native append/EOS errors, body-none policy and completion against each
original private head. The real-engine case interleaves a P2 denial with an
allowed request that continues through its own P3/P4 and checks four cleanup
receipts using owner-controlled fixture provenance. Event hash links are shared
by the destination; sequence counters belong to each transaction.

Additional tests cover exact fragmented deadlines, sync/async MRC1 result parity,
connection reuse and cancellation during partial CLAIM/result/next-frame input.
A real SDK test pauses HTTP and MRC1 input while another request completes its
original P1-P5/Safe-P4 lifecycle on the same owner. Framework separately runs the
actual product CLI with the Rust MTP1 component/service peer, admission timeout
and signal cleanup. That Rust fixture replaced the old Go test peer; productive
Go middleware and actual Traefik host acceptance remain separate work.
Full multicore/process workers, reload, host/parity/protocol/fault/fuzz/mutation/
load acceptance remain required. See the [handoff](../docs/AI-HANDOFF.md).
