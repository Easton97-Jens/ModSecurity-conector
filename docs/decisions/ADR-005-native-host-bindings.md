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
| HAProxy HTX | native in-host filter | staticlib in HAProxy build | HTX filter registration, header map, frontend status. **No crate available** — requires project-owned C-ABI FFI bindings against HAProxy internal HTX API (analogous to `modsecurity-rs` for libModSecurity). |
| HAProxy SPOP/SPOE | external agent service | Rust binary | SPOP/SPOE frame codec over Unix socket (compat profile). Uses `spop` crate for SPOP 2.0 frame encoding/decoding. |
| HAProxy dynamic module (Lua) | external dynamic module via haproxy-api + mlua | Rust shared library loaded via HAProxy Lua API | Uses `haproxy-api` crate. **Caution:** last update July 2025, maintenance status should be re-verified before production use. |
| HAProxy SPOA hub plugin | external dynamic module via haproxy-spoa-hub-plugin-api | Rust shared library loaded via haproxy-spoa-hub | Uses `haproxy-spoa-hub-plugin-api` crate. `abi_stable` for FFI boundary — `unsafe` at FFI boundary, must be audited. |
| HAProxy PROXY protocol | external service/sidecar | Rust binary | Uses `proxy-header` crate for PROXY v1/v2 header parsing. Client IP/Port extraction before libModSecurity evaluation. |
| Envoy ext_proc | external gRPC service | Rust binary (tonic) | ext_proc gRPC, one transaction per stream. Uses `envoy-types` 0.8 for wire types. |
| Envoy ext_authz | external gRPC service | Rust binary (tonic) | ext_authz gRPC, Allow/Deny per request. Uses `envoy-types` 0.8 wire types. |
| Envoy native HTTP filter | native in-host module | Rust dynamic module via official Envoy Dynamic Modules SDK | Envoy filter chain registration, decode/encode headers/body. **Official SDK only** — lives as Git dependency in `envoyproxy/envoy` (`source/extensions/dynamic_modules/sdk/rust`), pinned to Envoy revision. No crates.io package (`envoy-dynamic-modules-rust-sdk` is third-party and was rejected). |
| Traefik native UDS | WASM middleware + external engine service | Rust → WASM (http-wasm) + Rust binary | Traefik WASM plugin, MSE1 frame codec over UDS, peer-cred check |
| Traefik forwardAuth | external HTTP service | Rust binary | HTTP forwardAuth endpoint |
| lighttpd patched | native in-host module | `cdylib` + C-ABI exports | lighttpd plugin handler, request/response mapping |
| lighttpd stock | external sidecar | Rust binary | HTTP/1.1 sidecar proxy to lighttpd origin |

## HAProxy Crate Evaluation

A project-wide evaluation of 11 HAProxy-related Rust crates was performed (ADR-005 evaluation). The following crates were selected:

| Use Case | Crate | Version | License | Purpose |
|---|---|---|---|---|
| PROXY Protocol v1/v2 | `proxy-header` | 0.1.3 | MIT | PROXY header parsing for client IP/Port extraction |
| SPOP/SPOE Agent Protocol | `spop` | 0.15.0 | BSD-3-Clause | SPOP 2.0 frame encoding/decoding for SPOA agent |
| HAProxy Lua API | `haproxy-api` | 0.9.0 | MIT | Dynamic Rust module via HAProxy Lua API (maintenance: last update July 2025, re-verify before production) |
| SPOA Hub Plugin API | `haproxy-spoa-hub-plugin-api` | 0.8.0 | Apache-2.0 | Dynamically loadable ModSecurity plugin for haproxy-spoa-hub |

### Crates explicitly rejected

| Crate | Reason |
|---|---|
| `ha_proxy_protocol` | BSL-1.0 license (not OSI Open Source, not Apache-2.0 compatible), MSRV 1.91 > Workspace MSRV 1.88 |
| `haprox-rs` | Multi-license incl. EUPL-1.2 (copyleft), yanked versions |
| `haproxy-config` | No update since April 2023 (abandoned), no HAProxy 2.4+ conditional block support |
| `haproxy-stats` | No update since April 2022 (abandoned) |
| `haproxy-stats-socket` | No update since April 2022 (abandoned), depends on `haproxy-stats` |
| `libev-haproxy` | New (Dec 2026), only 4 downloads, introduces `libev` C dependency not in project stack |

### Native HTX integration

**No crate available.** The HAProxy HTX API is an internal C API. A native HTX filter in Rust requires project-owned C-ABI FFI bindings against HAProxy internal HTX API (HTX blocks, header maps, frontend status). This is analogous to what `modsecurity-rs` does for libModSecurity and must be developed as a thin, audited FFI layer per connector crate.

### New transitive dependencies (security-relevant)

| Crate | Via | Security review required |
|---|---|---|
| `mlua` | `haproxy-api` | Yes — Lua C-API FFI boundary |
| `abi_stable` | `haproxy-spoa-hub-plugin-api` | Yes — critical for shared library FFI boundary |

Both are currently not in `Cargo.lock`. Per ADR-006 ("No additional crates without proven need"), the need is proven (Use Cases 2 and 4), but both require a supply-chain/license review before inclusion.

## Envoy Crate Evaluation

A project-wide evaluation of Envoy-related Rust crates was performed (ADR-005 evaluation). The following crates were considered:

| Crate | Version | License | MSRV | Compatible with Apache-2.0? | Recommendation |
|---|---|---|---|---|---|
| `envoy-types` | 0.8.0 | Apache-2.0 | 1.88 | Yes | **Already in use** — wire types for ext_proc and ext_authz gRPC |
| `envoy_extproc_sdk` | 0.4.0 | Apache-2.0 | 1.90 | Yes | Rejected — third-party SDK (not envoyproxy-official), MSRV 1.90 > Workspace MSRV 1.88, ext_proc-only |
| `ext-proc-http-bridge` | 0.1.2 | MIT/Apache-2.0 | 1.89 | Yes | Rejected — MSRV 1.89 > Workspace MSRV 1.88, uses envoy-types 0.7.7 (incompatible with 0.8) |
| `envoy-dynamic-modules-rust-sdk` | 0.1.1 | Apache-2.0 | n/a | Yes | Rejected — third-party, not official envoyproxy SDK |
| `envoy-grpc-ext-proc` | 0.1.3 | MIT | n/a | Yes | Rejected — unclear maintenance, protobuf stubs only |
| `envoy_http` | 0.2.2 | MIT/Apache-2.0 | n/a | Yes | Rejected — generic web framework, nothing to do with Envoy proxy |
| `chio-envoy-ext-authz` | 0.1.2 | Apache-2.0 | 1.95 | Yes | Rejected — MSRV 1.95 > Workspace MSRV 1.88, binds to Chio kernel |
| Official Envoy Rust SDK | Git dep | Apache-2.0 | n/a | Yes | **Accepted** — lives in `envoyproxy/envoy` repo (`source/extensions/dynamic_modules/sdk/rust`), pinned to Envoy revision, used as Git dependency |

### Native Envoy Dynamic Module integration

**No crates.io package available.** The official Envoy Rust SDK lives only as a Git dependency in the `envoyproxy/envoy` repository (`source/extensions/dynamic_modules/sdk/rust`), pinned to a specific Envoy revision, as documented in the official dynamic-mod-rust sandbox example. It must be added as a Git dependency in `Cargo.toml`, not as a crates.io package.

Third-party crates (`envoy-dynamic-modules-rust-sdk`, `envoy-grpc-ext-proc`) were rejected because they are not the official envoyproxy SDK and introduce unvetted dependencies.

### New transitive dependencies (security-relevant)

| Crate | Via | Security review required |
|---|---|---|
| Official Envoy Rust SDK | Git dep | Yes — native Envoy Dynamic Modules SDK, ABI boundary |
| `envoy-types` | Already in workspace | No — already reviewed and in use |

### Summary of rejected Envoy crates

| Crate | Reason |
|---|---|
| `envoy_extproc_sdk` | MSRV 1.90 > Workspace MSRV 1.88; third-party (not envoyproxy-official); ext_proc-only |
| `ext-proc-http-bridge` | MSRV 1.89 > Workspace MSRV 1.88; uses envoy-types 0.7.7 (incompatible with workspace 0.8) |
| `envoy-dynamic-modules-rust-sdk` | Third-party crate; not official envoyproxy SDK; last update Aug 2024 |
| `envoy-grpc-ext-proc` | Unclear maintenance; protobuf stubs only |
| `envoy_http` | Generic web framework, nothing to do with Envoy proxy |
| `chio-envoy-ext-authz` | MSRV 1.95 > Workspace MSRV 1.88; binds to Chio kernel |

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
