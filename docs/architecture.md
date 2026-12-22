# Architecture

**Language:** English | [Deutsch](architecture.de.md)

## Overview

A connector sits between a host (proxy or web server) and libModSecurity. It
maps host request and response data to the engine, runs the engine phases in
order, and turns the engine's intervention into a host action. The repository
implements this in Rust as three layers:

| Layer | Crate | Responsibility |
| --- | --- | --- |
| Engine binding | `modsecurity-rs` | Safe FFI to libModSecurity ≥ 3.0.18: engine, rule set and transaction handles with RAII, a lock that orders process-wide engine state, and a pure-Rust mock backend for tests |
| Connector-neutral core | `modsecurity-core` | Common contracts, JSONL events, MRC1 client/server and private listener, generic Runtime with live companion sessions, request authorization, bounded HTTP parsing/TCP connections and loopback admission. CLI/controller, workers and service/host adoption remain open |
| Host connectors | `modsecurity-connectors/*` | Rust services and partial native host adapters. NGINX now has actual module registration and filters with bounded H1 host evidence; Apache remains a scaffold. The C/Go connectors in `connectors/` remain behavioral references; legacy build paths still need migration |

## Connector-neutral core

`modsecurity-core` contains no host-specific code and does not link
libModSecurity. Its main areas:

- configuration: directive vocabulary, configuration parser and merging, origin
  and path policies, limits;
- mapping contracts: request/response views, header and body limits, mapper
  contracts;
- decisions: intervention handling, decision kinds and actions, block statuses;
- events: event model, JSON serialization, redaction, integrity hash, JSONL writer;
- transaction contract: the shared P1–P4 lifecycle state machine
  ([ADR-003](decisions/ADR-003-shared-p1-p4-lifecycle-semantics.md)), the
  correlation registry and the legacy phase state;
- engine wrapper (`modsecurity_engine`): drives a transaction through the
  phases over the `Ops` trait;
- runtime (`runtime`): MRC1 protocol/client/server and the generic connector runtime,
  including configuration, ordered phases, response commit state, observed host
  actions, cancellation, finalization and a bounded live companion registry.
- authorization pipeline: streams P1/P2 through that Runtime, strips a claimed
  private binding token before native P1, and transfers only allowed live
  transactions to the companion. An unwritten/failed reply revokes its unclaimed
  capability. A byte-preserving HTTP head parser and deadline-bounded TCP adapter
  use the same Runtime. Loopback admission retains reservations through socket
  processing; controller/CLI and bounded worker integration remain open.
- metadata: URI, hostname and HTTP-version bytes reach the native engine unchanged.
  Event query redaction precedes JSON escaping. Temporary FFI C strings are wiped.

## Engine binding

`Ops` is the engine-operation trait of the engine wrapper: create rules, create
and process a transaction, read the intervention, log. Host connectors talk to
libModSecurity through the shared `native-engine` bridge and `modsecurity-rs`.
`NativeOps` implements both `Ops` and `RuntimeOps`; the same generic Runtime
is tested with scripted callbacks and with the real library. Existing adapters
still need to adopt all Runtime operations; a tested callback API does not
establish complete host integration.

A `Transaction` borrows its `Engine`, so rules cannot be replaced or the engine
cleaned up while a transaction is alive. Upstream libModSecurity supports one
engine and one rule set shared by many threads, each with its own transactions.
Current external services keep native handles on an owner thread. A proven,
bounded multi-core worker architecture remains required; no throughput or
Send/Sync claim follows from the upstream example alone.

## Behavior preservation

Every ported item names its C origin in its documentation. Differences from the
C implementation are deliberate and documented in the module documentation; the
crate-wide rule is that input which C would silently truncate at a NUL byte is
rejected. Ports were compared with the C implementation of revision `f6804b6f`
by differential tests (see [Testing and evidence](testing-and-evidence.md)).
The 2026-12-22 Runtime comparison retained that exact C revision and compared
five real-engine cases: Allow and P1–P4 Deny, including decisions, statuses,
rule IDs, body counters and cleanup. It does not qualify every host profile.

## Security boundaries

- Native code: `modsecurity-rs` owns the libModSecurity FFI. Core enforces
  `#![forbid(unsafe_code)]` and uses `zeroize` for memory clearing. The native
  bridge also forbids unsafe code; unchecked `LoadedEngine` Send/Sync assertions
  are removed. Official NGINX bindings isolate the necessary host ABI boundary;
  per-worker Rc/self_cell ownership retains transactions through pool cleanup.
  See the [native NGINX guide](../modsecurity-connectors/nginx/README.md) for
  exact build/directive semantics and the remaining acceptance scope.
- Input: parsers check bounds and fail closed. Input that C would silently
  truncate at a NUL byte is rejected.
- Sensitive data: log messages and body snippets pass `log_sanitize` and
  `redaction` before they reach an event.
- Companion ownership: opaque single-claim handles, pending/total admission
  limits and TTL protect live transactions. Registry locks cover ownership
  metadata; native callbacks and cleanup run outside them. Session drop releases
  its reservation after native cleanup completes. MRC1 connections verify peer
  credentials and bound complete-frame I/O; the private listener bounds admitted
  connections and preserves replaced paths during cleanup. These APIs create no
  worker threads. Service/host adoption and complete host acceptance remain open.
- Outputs: builds and tests write outside the checkout (`OUTPUT_ROOT`).

## Repository boundaries

The Parent repository (this checkout) owns the Rust workspace, its CI and its
documentation. The test framework is the pinned submodule
`modules/ModSecurity-test-Framework`, a separate repository with its own
delivery; MRTS inside it is read-only for Parent work.
