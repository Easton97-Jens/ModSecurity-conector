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
| Connector-neutral core | `modsecurity-core` | Port of the Common C layer, with the C behavior as the porting contract. `common/` keeps the C units that are not fully ported yet (runtime core, MRC1 transport and client, HTTP authorization service, JSONL event writer) as templates |
| Host connectors | `modsecurity-connectors/*` | One crate per host integration: the Envoy ext_proc skeleton (`engvoyext_proc`) and scaffolds for Apache, NGINX, HAProxy, lighttpd and Traefik. The former C/Go connectors in `connectors/` are their templates; they no longer build |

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
- runtime (`runtime`): the parts of the former runtime that need no native
  binding, currently the MRC1 response-companion protocol and client.

## Engine binding

`Ops` is the engine-operation trait of the engine wrapper: create rules, create
and process a transaction, read the intervention, log. Host connectors talk to
libModSecurity directly: each connector crate implements `Ops` over
`modsecurity-rs`. `modsecurity-core` therefore stays engine-agnostic and is
tested with mock implementations of `Ops`.

A `Transaction` borrows its `Engine`, so rules cannot be replaced or the engine
cleaned up while a transaction is alive. Upstream libModSecurity supports one
engine and one rule set shared by many threads, each with its own transactions;
the connector crates follow that model.

## Behavior preservation

Every ported item names its C origin in its documentation. Differences from the
C implementation are deliberate and documented in the module documentation; the
crate-wide rule is that input which C would silently truncate at a NUL byte is
rejected. Ports were compared with the C implementation of revision `f6804b6f`
by differential tests (see [Testing and evidence](testing-and-evidence.md)).

## Security boundaries

- Native code: `modsecurity-rs` is the only crate that calls C. Its `unsafe`
  blocks wrap the libModSecurity calls behind safe types that own the native
  handles. `modsecurity-core` calls no C; its only `unsafe` block is the
  volatile write in `memory::secure_zero`, which clears buffers that held
  sensitive data. The scaffold crates contain no code.
- Input: parsers check bounds and fail closed. Input that C would silently
  truncate at a NUL byte is rejected.
- Sensitive data: log messages and body snippets pass `log_sanitize` and
  `redaction` before they reach an event.
- Open gaps: the symlink-safe opening of a private event file and the MRC1
  peer-credential check are not ported yet. The Rust code fails closed there:
  it offers no such open function, and `Client::open` refuses the connection.
- Outputs: builds and tests write outside the checkout (`OUTPUT_ROOT`).

## Repository boundaries

The Parent repository (this checkout) owns the Rust workspace, its CI and its
documentation. The test framework is the pinned submodule
`modules/ModSecurity-test-Framework`, a separate repository with its own
delivery; MRTS inside it is read-only for Parent work.
