# Common design

**Language:** English | [Deutsch](design.de.md)

Status: current-boundary reference for the Rust port

## Authority and scope

This note summarizes the ownership boundary of the connector-neutral layer.
That layer was the Common C library in `common/`. It is now being ported to
the Rust crate [`modsecurity-core`](../../modsecurity-core). The binding
product source is the [Repository concept](../../docs/repository-concept.md),
and the current architectural source is
[Architecture](../../docs/architecture.md). This note does not create a
runtime, production-readiness, or capability-promotion claim.

The [shared transaction and phase contract](transaction-phase-contract.md)
is the authority for source-derived P1--P4 meaning, bounded state, decision
policy, and all ten logical connector identities. It binds the Rust port in
the same way it bound the C implementation.

## What `common/` still contains

C files whose port to `modsecurity-core` is complete have been removed (last
complete C revision `f6804b6f`). `common/` keeps only the units that are not
fully ported yet, as templates for the port:

- runtime core, `runtime/msconnector_runtime.c`: partly ported to
  `modsecurity_core::runtime::connector_runtime`;
- MRC1 response-companion transport,
  `runtime/response_companion_transport.c`: not ported yet;
- HTTP authorization service, `runtime/http_authorization_service.c`: not
  ported yet.

These files no longer build, because most of the C library they compiled
against has been removed. A template is removed when its port is complete.

## Host-neutral contract

`common/` is connector-neutral, and so is `modsecurity-core`. The
connector-neutral layer provides contracts and implementations for neutral
lifecycle support, configuration, limits, decisions, events,
logging/redaction, and engine-facing helpers. It must not include or depend on
host SDK types, host hooks, host filters, host object lifetimes, host
configuration registration, or client-visible host actions. `modsecurity-core`
also stays independent of the libModSecurity binding: it drives the engine
through the `Ops` trait.

Host-specific mapping, callback registration, host-owned allocation, commit
semantics, intervention materialization, build glue, and installation belong
to the host connectors: the Rust crates under `modsecurity-connectors/`, with
the former connectors in `connectors/<name>/` as their templates. The `Ops`
implementation over `modsecurity-rs` also belongs there. A core type or
helper is not evidence that every host implements a lifecycle phase or an
intervention.

## Ownership, data, and intervention boundary

The host adapter owns requests, responses, buffers, and host objects. The core
accepts validated bounded views or copies only for the corresponding call and
must not retain a connector-owned full response body across callbacks. It owns
only its documented neutral runtime, rules, copied configuration, and
transaction metadata; connectors retain host cleanup and exactly-once lifecycle
responsibilities.

The core can represent a requested decision and payload-safe metadata. The
host adapter determines whether and how that decision becomes an actual
client-visible action, especially after response commitment.

## Selected product routes

The selected product routes below identify ownership only. A route name,
source contract, build, or documentation check is not runtime evidence. They
are the routes of the template connectors; the Rust connectors take them over.

| Connector | Selected product route | Compatibility material |
| --- | --- | --- |
| Apache | `native-httpd-module` | No selected compatibility route |
| NGINX | `native-nginx-http-module` | No selected compatibility route |
| HAProxy | `native-htx-filter` | `spoe-spop-agent` is `compatibility_only` |
| Envoy | `ext_proc` | `ext_authz` is `compatibility_only` |
| Traefik | `native-traefik-middleware` | `forwardAuth` is `compatibility_only` |
| lighttpd | `patched-native-lighttpd` | canonical Stock logical route is `stock-lighttpd-sidecar`; native `stock-lighttpd` is an explicit P1/P3 `compatibility_only` translation |

`compatibility_only` is a promotion/evidence designation, not an exemption from
the shared transaction contract. Where an enabled compatibility route can
carry traffic, it uses its listed contract profile: raw SPOP carries direct
P1/P2 and requires the native-HTX response companion for P3/P4; `ext_authz` is `compatibility_only`
and requires its response companion for P3/P4;
`forwardAuth` is `compatibility_only` and requires its response companion for
P3/P4. The selected Stock lighttpd route is the traffic-owning
`stock-lighttpd-sidecar`: a private literal-loopback HTTP/1.1 sidecar owns one
bounded exchange and maps P1--P4 directly. The unchanged native Stock module
route remains an explicit P1/P3-only compatibility translation, never a silent
fallback. Because one sidecar worker owns the complete exchange, it needs no
cross-process correlation or TTL registry; the separate Patched route remains
its own logical solution.
The selected product route remains the only route with the separate
runtime-evidence claim.

## Test and evidence boundary

The Parent repository owns product contracts, connector seams, build wiring,
and host-specific artifact production. `modules/ModSecurity-test-Framework/`
owns reusable cases, runners, normalizers, schemas, and report generation.
Do not place a second reusable case catalog or normalizer in `common/` or in
`modsecurity-core`.

[Testing and evidence](../../docs/testing-and-evidence.md) defines what each
test layer can establish. Source, documentation, and contract checks protect
their stated boundary only; they do not replace selected host traffic or
canonical run-scoped evidence.

## Historical material

The complete C library, earlier draft design, and open-connector smoke
material remain available through Git history. They are not a current route,
build, runtime, or evidence guide.

## Related references

- [Repository concept](../../docs/repository-concept.md)
- [Architecture](../../docs/architecture.md)
- [ADR-003](../../docs/decisions/ADR-003-shared-p1-p4-lifecycle-semantics.md)
- [Testing and evidence](../../docs/testing-and-evidence.md)
- [`modsecurity-core`](../../modsecurity-core)
