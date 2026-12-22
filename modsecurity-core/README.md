# Shared Rust core

**Language:** English | [Deutsch](README.de.md)

The crate owns connector-neutral types, validation and the shared Runtime.
RuntimeOps supplies the actual engine adapter. The HTTP authorization components
require an explicitly selected P1/P2 route with companion P3/P4 and a bounded
registry. Profiles and trusted provenance are selected by the adapter.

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

The current body-reader and TCP service API remain synchronous. Prepared output
alone implements no controller, CLI, incremental body scheduler or multicore
worker pool. Those remain required E4 work alongside full profile/host/parity/
protocol/fault/fuzz/mutation/load acceptance. See the [handoff](../docs/AI-HANDOFF.md).
