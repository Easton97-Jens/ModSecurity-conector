# Shared Rust core

**Language:** English | [Deutsch](README.de.md)

The crate owns connector-neutral types, validation and the shared Runtime.
RuntimeOps supplies the actual engine adapter. The HTTP authorization components
require an explicitly selected P1/P2 route with companion P3/P4 and a bounded
registry. Profiles and trusted provenance are selected by the adapter.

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
delegate to this same path. The current TCP adapter still drives it synchronously;
interleaving native sessions alone creates no network scheduler or extra CPU
worker. Keep native state on its owner and bound transport queues/deadlines.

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

## Validation and remaining work

The native integration test transfers only encoded data and a real TCP socket
to an I/O thread. The owner exercises abandoned and failed writes, acknowledged
writes followed by original-transaction P3/P4, and receipt release after an
observer already claimed the transaction. Existing Core/native/HTTP and retained
Go peer checks cover compatibility; exact commands/results live in the paired
[Change Record](../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.md).

Six Core cases cover interleaved bodies, input bounds, incomplete/failed/dropped
input, native append/EOS errors, body-none policy and completion against each
original private head. The real-engine case interleaves a P2 denial with an
allowed request that continues through its own P3/P4 and checks four cleanup
receipts using owner-controlled fixture provenance. Event hash links are shared
by the destination; sequence counters belong to each transaction.

The current body-reader and TCP service API remain synchronous. The incremental
session/output APIs alone implement no controller, CLI, network scheduler or
multicore worker pool. Those remain required E4 work alongside full profile/host/parity/
protocol/fault/fuzz/mutation/load acceptance. See the [handoff](../docs/AI-HANDOFF.md).
