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
- Current external services keep native handles on an owner thread. Tokio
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
