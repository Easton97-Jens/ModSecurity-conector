# ADR-007: Ordered transactions and bounded parallel processing

**Language:** English | [Deutsch](ADR-007-parallel-processing.de.md)

## ID

ADR-007

## Status

accepted

## Date

2026-12-22

## Context

This accepts the target architecture; multi-core worker implementation remains incomplete.

Independent transactions should use multiple CPU cores while each transaction
retains strictly ordered P1–P5 processing. Native host event loops and worker
models must remain authoritative. External services need bounded admission,
queues, workers, memory and lifetimes.

The earlier text conflated a target SharedEngine design with implemented
Send/Sync guarantees and described the RwLock as serializing every call.
It also claimed an unimplemented configurable worker pool and rejected Rayon
on an unmeasured assertion that rule evaluation was not CPU-bound.

## Current implementation

- `modsecurity-rs` Engine, RuleSet and Transaction are `!Send`/`!Sync`.
  Engine/rule creation, mutation and cleanup take the process-wide write lock;
  transaction calls take its read side. Independent transaction calls are not
  inherently serialized by that read lock.
- Default external services keep native handles on an owner thread. Tokio
  handles asynchronous networking; this alone does not provide parallel native
  engine evaluation on multiple CPU cores.
- The native bridge retains a process-ownership reservation until native engine
  cleanup completes. This is separate from transaction synchronization and does
  not certify unrelated code using the low-level FFI directly.
- `LoadedEngine` no longer has unchecked Send/Sync assertions. Compile-fail
  doctests preserve its thread affinity. NativeOps shares an Rc-owned instance
  only on the owning thread and holds the process reservation through final
  engine cleanup; distinct rulesets remain separately owned.
- Native NGINX uses the host's forked workers and event loop. Rc/self_cell bind
  each request to its Runtime, and weak references support reload generations.
  Two actual workers, parallel H1 requests and replacement/drain are exercised
  by the bounded host lane; broad load/MPM/all-profile qualification remains open.
- Core Runtime methods require exclusive mutable transaction access and enforce
  phase transitions. Companion sessions own live transactions. Registry locks
  protect admission/ownership metadata; native callbacks and cleanup run outside
  the mutex. Pending and active reservations share a bounded total budget.

## Direct Envoy process-pool pilot, 2026-12-24

Direct `engvoyext_proc` now has an explicit process-pool mode. Each child runs
the same executable, initializes its own original native Runtime through
modsecurity-rs and keeps all phases of a stream on that owner. The frontend
contains channels and admission metadata, and does not initialize a native
Runtime. A mapped SDK in the frontend alone is not evidence of child execution.
The existing RwLock, process-owner reservation and native `!Send`/`!Sync`
contracts remain intact. Host-managed NGINX/Apache workers remain authoritative.

| Operator option | Implemented behavior |
| --- | --- |
| `ENGVOYEXT_PROC_ENGINE_WORKERS` | Unset preserves the existing single owner. Explicit `auto` detects available CPUs with a one-worker fallback; an exact count is within 1..=128 and the active-stream budget. |
| `ENGVOYEXT_PROC_ENGINE_SOCKET_DIR` | Required unused absolute directory, created mode0700 under protected canonical ancestors. Existing paths are refused. Each mode0600 child socket checks exact kernel PID/UID/GID on both sides. |
| `ENGVOYEXT_PROC_WORKER_BUFFER_BYTES` | Aggregate explicit relay wire-frame reservations; default eight maximum messages per active stream. Each admitted stream reserves eight maximum messages. Worker shares never round the total up. This counter does not measure native heaps, gRPC transport buffers or protocol allocation overhead. |
| `ENGVOYEXT_PROC_WORKER_SHUTDOWN_MS` | Grace per frontend/relay/child drain stage, default 10000, range 1..=300000. Deadline failure triggers bounded abnormal termination/reap and a failed service exit. |
| `ENGVOYEXT_PROC_WORKER_STALL_MS` | Native-owner health deadline, default 30000, range 1..=300000. A payload-free bounded owner mailbox supplies health acknowledgement. A stuck isolated owner exits abnormally; no native P5 is synthesized. |

The supervisor admits no stream before verified child readiness, assigns one
sticky generation, preserves ordered protobuf messages, bounds active streams
and refuses exhausted capacity before forwarding. Frontend metadata cannot
select the child's private health operation. Parent stdin EOF requests child
drain and also covers parent death. Startup failure closes/reaps children already
created. An unexpected or unresponsive child stops pool admission and ends the
service; automatic restart and reload are not implemented by this pilot.

Relay tasks are owned with tokio-util TaskTracker/CancellationToken and
cancelled/awaited before child shutdown, including when a client stops reading
responses. A short common registration gate closes admission and the tracker
atomically; no await, payload decoding or native callback runs under it. The
bounded response queue retains its byte reservation until release. A missing
explicit terminal acknowledgement becomes a gRPC error. A separate test checks
this failure path and queued ownership. A live P1 stream after frontend grace
expiry now cancels with actual native cleanup and clean healthy-child exits;
the expired frontend drain still reports failure. Children retain the service
UID/GID; this lifetime/hang isolation is not a privilege sandbox.

Each Core event destination becomes
`<event_path>.worker-<slot>-<pid>` so independent owners retain independent
predecessor chains. The base event file and operator configuration are not
rewritten. Ordinary private-file/path checks still apply. Cross-worker audit
destinations, collections and complete native memory accounting need their own
acceptance; relay reservations do not certify them.

The shared native-engine module supplies validated counts, conservative
transaction/byte shares, non-cloneable sticky leases, separate owned byte
reservations and generation/health/drain metadata. No native handle, payload,
callback or process launcher runs under its metadata mutex. Dropping such a
lease is not evidence of native P5. Reserved bytes may outlive that lease and
prevent premature generation reuse.

Seven actual-SDK service/process tests pass on Stable 1.100.1 and actual Rust 1.90:
two distinct native child PIDs on one frontend HTTP/2 connection, sticky live
transactions/P1-P4 and cleanup, real P1/P2 denials, active/relay-budget refusal,
foreign-process/private-health-spoof refusal, normal drain, failed/suspended
child termination and invalid startup/path/options. Eight shared metadata tests
and an event-partition configuration test also pass. A suspended idle child
produces no invented transaction/cleanup. These are native service tests, not
an actual Envoy host benchmark or proof of simultaneous native CPU execution.
Complete workspace results are recorded in the existing Change Record.

At this pilot checkpoint, composite/ext_authz pool mode refused startup pending
companion/token affinity. The dated continuations below update that scope.
Other external services, native-host MPM coverage,
1/2/4/CPU-count performance, p50/p95/p99, long-duration memory, reload, broad
fault/fuzz/mutation and full original-profile acceptance remain open. No
project-wide multicore or production acceptance is claimed.

## Isolated composite owner, 2026-12-28

At the 2026-12-28 checkpoint, explicit composite gRPC accepted exactly one
process worker. Both public entry points use the shared bootstrap and forward authorization and the
response-only ext_proc observer to that same authenticated child. Its existing
Runtime and CompanionRegistry retain the original native transaction. The
frontend contains RPC admission and transport state; native handles and Core
admission stay with the child owner through handoff, claim and cleanup/expiry.

An authorization RPC finishing does not release a pending native transaction.
Separate global RPC/wire reservations precede protobuf decoding and follow
public/private bodies, tracked relay work and outbound data ownership. These counters
are not measurements of decoded protobuf object heaps, native memory or total
RSS. Public gRPC connections have a finite age from the configured stream
maximum lifetime plus worker shutdown grace, including when a peer stops reading.

Composite reserves eight wire slots of `max_message + 5 + 32 KiB + 1 MiB`
each, including conservative framing/codec and existing HTTP/2 send-buffer
allowances. This differs from the direct pilot's eight maximum-message slots.
Emitted data frames retain their reservation even beyond body EOS.

At that checkpoint, composite counts above one were rejected, including `auto`
when its normal resolution exceeded one. The dated continuation below supersedes
that startup restriction. There is no silent singleton fallback. HTTP authorization
with a pool is still rejected before listener/native startup; existing HTTP mode
without a pool remains available. HTTP pool routing, automatic replacement/reload
and full host/profile acceptance remain required work.

### Funded composite gRPC pools, 2026-12-29

Current code supports funded explicit multiworker pools while retaining
`ENGVOYEXT_PROC_ENGINE_WORKERS=1` and the existing owner path when
`ENGVOYEXT_PROC_ENGINE_WORKERS` is unset. `auto` uses its actual CPU/active-stream
resolution and must fund that exact count; an above-one result is not forbidden
unconditionally, but has no runtime qualification in the explicit N=2 evidence.
The [connector README](../../modsecurity-connectors/engvoyext_proc/README.md)
contains the existing configuration/CLI example and wire accounting.

P/T are clamped to the global active budget; conservative Pi/Ti/Ai/Bi shares sum
to the corresponding global limits. Missing positive companion shares or a worker
byte share below one bounded RPC are refused before startup. The frontend keeps
channels and routing/IO state, and the original native owner/one-claim registry,
TTL and cleanup remain in each child. Successful authorization adds canonical
decimal-string `pool_slot`/`pool_generation` in `envoy.filters.http.ext_authz` beside
unchanged `lease` and numeric Protobuf `version` value `1`. Generation comes from
`mark_ready` for the actual slot. No token-owner search, retry or broadcast occurs.

The first observer frame is read after tracked registration/global IO reservation
within the original/idle deadline, then forwarded once to the selected child
without renewing lifetime. Native TX permits are separate from global/worker
wire permits retained by existing bodies/frames; neither proves native heap/RSS.
No await is held under the short registration mutex.

The source-v3 snapshot
`ec1e0982bb5618f1eecb3ceda6a8c4c096073167f888c85f91bf91798d651a59`
has three passing Stable 1.100.1/SDK 3.0.19 pool tests: 8 original TX, 39 FNV events,
8 normal P5 and six child identities. Together with 36 selected regressions
(18 library/10 singleton/8 direct), 39 distinct selected Stable tests pass;
Clippy `-D warnings` passes. Physical Rust 1.90.0 passes those same 39 selected
cases on source-v3: compile 108.490 s (0 fresh/101 rebuilt), followed by Clippy
`-D warnings` in 80.626 s without a diagnostic. Stable39 plus MSRV39 means 78
executions of 39 definitions, including three SDK pool cases per compiler
separately from the 36 regression definitions. Coverage is **NOT_RUN**.
Historical Envoy 1.40.2 host results keep their
original source/artefacts; these tests add no proxy-host/full-profile or measured
multicore acceptance. The existing Change Record retains the original RED/FAILs
and exact receipts. No unpublished feature commit is implied.

## Decision

Preserve the RwLock and explicit ownership. Do not remove protection to obtain
throughput. Before sharing engine state across worker threads, provide a reviewed
FFI abstraction with frozen rules, explicit lifetime/teardown guarantees and no
unchecked Send/Sync assertions. Keep each transaction on one owner, with its
phases sequential. Do not force Tokio into a native host module.

For external services, implement a configurable bounded engine-worker pool,
bounded queues, backpressure, overload refusal and deterministic cancellation,
drain and shutdown. Choose defaults from available CPU/memory and measured
behavior; no unimplemented environment option is advertised by this ADR.

Use Tokio for suitable asynchronous I/O. Use Rayon when an identified independent
CPU stage benefits from it. Decisions about crossbeam, parking_lot, dashmap,
arc-swap or other synchronization libraries require a concrete use case and
measurement; no claim that one lock dominates performance has been established.

## Alternatives

Unbounded task/thread creation, parallel phases of one transaction, leaked
`'static` engines, removal of synchronization and unchecked thread traits are
rejected. Merely adding a dependency or documenting a pool does not implement it.

## Consequences

The current code is not yet a completed project-wide multi-core architecture.
Native MPM/worker compatibility, audit behavior, collections, body parsers,
reload generations and teardown under load remain required validation.

## Security impact

Keep one managed native engine alive through all dependent rules/transactions.
Expiry, cancellation and ownership release must not race with active callbacks.
Unknown capability or exhausted capacity must not become an Allow. Payload-free
diagnostics and explicit observed host outcomes remain separate from rule intent.

## Test and evidence impact

Current targeted tests exercise ordered Runtime phases, single-claim leases,
pending/total limits, expiry before/after an operation, cancellation and shutdown.
Native tests exercise real P1–P4 decisions and companion reuse. These do not prove
multi-core throughput or all host integrations. Loom, measured lock contention,
worker-count benchmarks, p50/p95/p99, overload and long-duration memory tests
remain open requirements, not existing PASS results.

## Affected documentation

The local migration plan/progress record and paired architecture/connector
documentation track the current implementation and remaining validation.

Apache update: the native candidate uses Prefork's separate processes with
thread-affine Rc/self_cell state. Two actual unprivileged workers, parallel H1
requests, replacement/drain and cleanup have been observed. Worker/Event remain
explicit startup rejections. This bounded package is not threaded-MPM, load or
project-wide multicore acceptance.

Directory/Location policies reuse the same owner-thread engine through prepared
fragments. Each effective request owns its merged ruleset through APR cleanup;
the weak scope registry prunes expired entries and no dynamic ruleset cache is
retained. Only event descriptors/mutexes are shared by Arc. Native engine,
ruleset and transaction handles retain their existing non-Send/non-Sync boundary.
