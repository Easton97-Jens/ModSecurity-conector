# ADR-005: Native host bindings for connector profiles

**Language:** English | [Deutsch](ADR-005-native-host-bindings.de.md)

## ID

ADR-005

## Status

accepted

## Date

2026-12-21

## Context

The Rust migration replaces all project-owned C/C++/Go code (except the
external libModSecurity engine) with Rust. For each of the ten logical host
profiles, the migration must decide whether the Rust connector runs as:

1. **A native in-host module** (loaded by the host via C-ABI, e.g. Apache
   module, NGINX module, HAProxy HTX filter, lighttpd patched module), or
2. **An external service/sidecar** (separate Rust binary communicating over
   UDS/TCP/gRPC with the host, e.g. lighttpd stock sidecar, Traefik engine
   service, HAProxy SPOP agent), or
3. **A hybrid** (native host entry point delegating to an external Rust
   service), or
4. **A WASM plugin** (Rust compiled to WASM, hosted by the host via a WASM
   runtime, e.g. Traefik native middleware via http-wasm).

The C reference implementations live in `connectors/<host>/src/` and provide
the host API surface, hooks/filters/middleware, host configuration, object
lifetimes, and host actions that the Rust replacement must match.

## Decision

Each logical profile is migrated independently, following its actual host
topology. Native in-host modules are preferred where they can reliably and
safely map all required functions:

| Profile | Approach | Rust artifact | Host integration |
|---|---|---|---|
| Apache | native in-host module (cdylib) | `cdylib` + C-ABI exports | Apache `module` struct, request/response hooks, cleanup, loaded via `LoadModule` |
| NGINX | native in-host module (cdylib) | `cdylib` + C-ABI exports | NGINX `ngx_module_t`, access/header/body filters, logging, loaded via `load_module` |
| HAProxy HTX | native in-host filter | staticlib in HAProxy build | HTX filter registration, header map, frontend status |
| HAProxy SPOP/SPOE | external agent service | Rust binary | SPOP/SPOE frame codec over Unix socket (compat profile) |
| Envoy ext_proc | external gRPC service | Rust binary (tonic) | ext_proc gRPC, one transaction per stream |
| Envoy ext_authz | external gRPC service | Rust binary (tonic) | ext_authz gRPC, Allow/Deny per request |
| Envoy native HTTP filter | native in-host module | Rust dynamic module via Envoy Dynamic Modules SDK | Envoy filter chain registration, decode/encode headers/body |
| Traefik native UDS | WASM middleware + external engine service | Rust → WASM (http-wasm) + Rust binary | Traefik WASM plugin, MSE1 frame codec over UDS, peer-cred check |
| Traefik forwardAuth | external HTTP service | Rust binary | HTTP forwardAuth endpoint |
| lighttpd patched | native in-host module | `cdylib` + C-ABI exports | lighttpd plugin handler, request/response mapping |
| lighttpd stock | external sidecar | Rust binary | HTTP/1.1 sidecar proxy to lighttpd origin |

Key rules:

- **Native modules preferred.** Where a host supports native modules (Apache,
  NGINX, HAProxy HTX, lighttpd patched, Envoy via Dynamic Modules SDK), the
  Rust connector is implemented as a native module. The host build must be
  verified with real Allow/Deny, P1–P4 phase coverage, audit verification, and
  regression tests.
- **No `unsafe` in project-owned connector crates.** Native host bindings that
  require `unsafe` (C-ABI `extern "C"` exports, raw pointer handling across the
  host boundary) live in a thin, audited FFI layer per connector crate and are
  documented as a bounded exception. The engine calls go through `modsecurity-rs`
  (which owns its own `unsafe`).
- **One engine owner per process and connector identity** for audit output,
  consistent with the `modsecurity-rs` process-wide `RwLock`.
- **C reference behavior is preserved.** Each Rust port is differentially
  tested against the C implementation before the C code is removed.
- **Sidecar and patched-native routes are separate products/evidence paths.**
  A sidecar passing HTTP/1.1 does not qualify a native H2/H3 connector.
- **Envoy ext_proc and ext_authz remain as production profiles** until the
  native Envoy HTTP filter is sufficiently qualified through the Dynamic
  Modules SDK.
- **Traefik Go adapter replacement.** The existing Go host adapter is replaced
  by a Rust WASM middleware + external Rust engine service only after
  successful verification (HTTP/UDS communication, Allow/Deny, P1–P4, audit).

## Alternatives

- **All connectors as external services:** Rejected. Apache, NGINX and lighttpd
  patched expect in-host modules via C-ABI; an external service cannot intercept
  request processing at the right hook points without host changes.
- **All connectors as native modules:** Rejected. HAProxy SPOP, Traefik
  forwardAuth and Envoy ext_proc/ext_authz are designed as external services;
  forcing them into the host build complicates deployment and versioning.
- **Traefik native middleware in Rust via WASM:** Accepted as the target path.
  Feasibility must be proven with a working WASM plugin before replacing the
  Go host adapter.

## Consequences

- Positive: Each profile keeps its actual host integration; no host changes are
  required to adopt the Rust connector.
- Positive: The C-ABI boundary is thin and audited per connector; the engine
  logic stays in safe Rust via `modsecurity-rs`.
- Negative: Each native module needs its own host-ABI bindings and build
  integration (Apache `apxs`, NGINX module build, HAProxy staticlib, lighttpd
  module build, Envoy Dynamic Modules SDK), increasing build-matrix complexity.
- Negative: `unsafe` remains at the FFI boundary per connector; this is a
  deliberate, documented exception, not a blanket permission.

## Security impact

- The C-ABI boundary is a trust boundary: host-provided pointers, buffer sizes
  and header values are validated before being passed to the Rust core.
- Peer-cred checks (UDS socket ownership) are retained for sidecar and UDS
  service profiles.
- One engine per process prevents cross-connector state leakage through
  libModSecurity's process-wide state (GeoIP, libxml2, curl teardown).
- Residual risk: FFI bugs at the host boundary (dangling pointers, buffer
  overflows in host-provided buffers) are not caught by Rust's type system;
  each binding needs negative tests for malformed host input.
- Envoy Dynamic Modules SDK: ABI compatibility and security restrictions for
  untrusted traffic must be reviewed before the native filter is promoted to
  production.

## Test and evidence impact

- Each profile needs: build check, config load check, unit/contract tests,
  host smoke test (Allow + Deny from outside), audit hit verification, P1–P4
  phase evidence (where the profile executes those phases), and differential
  comparison against the C reference.
- Sidecar and patched-native evidence are kept separate per profile.
- No profile is considered "replaced" until its Rust entry point is demonstrably
  wired into the host and the old C entry point is removed.
- Envoy native filter: additional ABI compatibility and security review
  required before production promotion.

## Affected documentation

- `RUST_MIGRATION_PLAN.local.md` — record per-profile approach and status.
- `RUST_MIGRATION_PROGRESS.md` — track per-profile adapter, runtime binding and
  host acceptance separately.
- Connector docs under `connectors/<host>/README.md` / `.de.md` — update with
  the Rust integration method.
- `docs/architecture.md` / `.de.md` — reflect the per-profile topology table.

---

*Dieser ADR wurde angenommen und leitet die Implementierung der nativen
Host-Bindings für alle Connector-Profile.*
