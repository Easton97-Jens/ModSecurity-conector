# ADR-005: Native host bindings and distinct service profiles

**Language:** English | [Deutsch](ADR-005-native-host-bindings.de.md)


## Scope amendment, 2026-12-29

HAProxy SPOP/SPOA was explicitly retired by the user. Nine profiles remain;
HAProxy HTX is retained. The SPOP topology, candidates and evidence described
below are historical and impose no current build, runtime or acceptance target.
Shared phase semantics and all other profile requirements remain applicable.

## ID

ADR-005

## Status

accepted

## Date

2026-12-22

## Context

This accepts the target topology; host implementation and complete evaluation remain pending.

Replace project-owned connector code with Rust while retaining external hosts
and libModSecurity. Native integration is preferred when the actual host API
can safely preserve the required request/response behavior. A compiled cdylib
does not establish module registration, filters, lifecycle or host acceptance.

Earlier dependency selections/rejections were not established by the current
manifests. In particular, a binding library need not itself be a cdylib; old
MSRV-1.88 comparisons are obsolete for workspace 1.90. License identifiers must
be checked accurately: [BSL-1.0 names the Boost Software License](https://spdx.org/licenses/BSL-1.0.html),
so the earlier blanket non-open-source conclusion from that identifier is
withdrawn. No package's complete license compatibility/audit is certified here.

## Decision

Keep the ten required profiles distinct. Additional Lua, hub or native Envoy
experiments do not replace them without demonstrated equivalence.

| Profile | Required target | Current boundary |
| --- | --- | --- |
| Apache | Native Rust cdylib; real module, hooks, input/output filters, APR ownership and MPM/reload support | Real descriptor/APR/filters and bounded Prefork H1 with Directory/Location fragments; threaded MPMs and .htaccess support remain open |
| NGINX | Native Rust dynamic module; configuration, access/header/body/log hooks, pools and worker lifecycle | Official ngx bindings, actual descriptor/filters, async body and pool/worker lifecycle; bounded H1 host evidence. Full version/protocol/error/differential acceptance open |
| HAProxy HTX | Native Rust filter against the matching HAProxy internal ABI/build | Generated-ABI companion/direct callbacks with one original Core owner; bounded HTTP/1 evidence, full operational/protocol/worker qualification still required |
| HAProxy SPOE/SPOP | External Rust SPOP agent plus native response observer | Shared Runtime and original-context MRC1; bounded actual HTTP/1 host/SDK and original-event proof, with complete operational/protocol/worker parity still required |
| Envoy ext_proc | External Rust gRPC processing service | Shared Runtime and canonical direct program; bounded actual TLS/H1/gRPC/SDK and unchanged original YAML cases pass on Stable/MSRV. Full protocol/error/worker acceptance remains open |
| Envoy ext_authz | Rust authorization plus mandatory response observer | Shared Runtime, gRPC and explicit private HTTP/UDS share original Core P1/P2-to-P3/P4 ownership; bounded actual host/SDK and original-case proof pass. Full acceptance remains open |
| Traefik native UDS | Rust replacement of the Go middleware plus external native engine | Shared Runtime MSE1 CLI/native component checks pass; Go middleware not replaced |
| Traefik forwardAuth | Rust HTTP authorization plus preserved response inspection | Actual Rust service/Go-peer and original native lifecycle evidence; full Traefik host/configuration/protocol/fault/load acceptance remains open |
| lighttpd patched | Native Rust plugin against the selected patched host | Real Rust hooks/Core P1-P5 against unchanged external patched 1.4.85 SDK; bounded H1/native/startup controls pass, full protocol/worker/version/operational acceptance remains open |
| lighttpd stock | External Rust sidecar for unmodified host | Shared Runtime/CLI, private request spool, progressive response/observed writes; bounded actual stock 1.4.85 H1/SDK proof. Loopback does not establish protected placement; complete host/differential/fault/load/multicore acceptance remains open |

All engine access remains through modsecurity-rs. Core stays safe Rust; necessary
host ABI operations need a thin reviewed FFI boundary with pointer/length checks,
explicit lifetimes and no unwinding across C. Do not introduce unchecked thread
traits or force Tokio into a native host event loop. See ADR-007.

## Primary-reference review

NGINX now selects ngx 0.5.1 and the official nginx-sys generator update pinned
in Cargo.toml; see its paired crate guide. Other observations support further
evaluation and do not certify every candidate or host/profile acceptance.

- [apache-rs](https://github.com/studersi/apache-rs) supplies Apache FFI and
  loadable module examples; rejecting it for not itself being a cdylib was
  incorrect. [apr-rs](https://github.com/jelmer/apr-rs) supplies APR pool/I/O
  abstractions. Review how wrappers borrow host-owned pools and avoid taking
  ownership of process-wide APR lifecycle before choosing them.
- [ngx-rust](https://github.com/nginx/ngx-rust) is the preferred NGINX binding
  reference. Its examples build dynamic modules, and its optional async support
  uses the NGINX event loop. Its vendored build is useful for CI, but deployed
  modules need the matching source/configuration/patches. The
  [nginx-acme build](https://github.com/nginx/nginx-acme#building) demonstrates
  Cargo and NGINX build integration. This is not a WAF filter implementation or
  an all-version ABI guarantee.
- [haproxy-api](https://github.com/khvzak/haproxy-api-rs) exposes the HAProxy Lua
  API, including filter examples. Its async path starts a Tokio runtime; evaluate
  that explicitly rather than enabling it in HTX by accident.
  [spop](https://github.com/nbari/spop) implements SPOP parsing; it is a candidate
  for comparison with the existing codec, not currently an adopted dependency.
  PROXY-protocol parsers supply connection metadata, not SPOE processing.
- The [SPOA hub GitLab page](https://gitlab.com/haproxy-haptic/haproxy-spoa-hub)
  identifies a read-only mirror and links to the active GitHub project. A hub
  plugin is loaded by the external hub, not directly by HAProxy. Keep Lua, HTX
  and hub experiments separate in tests and status.
- Envoy's [version-matched official Rust SDK](https://github.com/envoyproxy/envoy/tree/b2d89e0ae53916f28770771fbdd49c5c99c5c5a2/source/extensions/dynamic_modules/sdk/rust) passes unchanged default-library compiler checks on actual Rust 1.90/Stable; see [ADR-006](ADR-006-rust-library-selection.md). The [selected-version safety documentation](https://www.envoyproxy.io/docs/envoy/v1.40.2/intro/arch_overview/advanced/dynamic_modules) describes fully trusted modules sharing Envoy's process privileges. This migration keeps native experiments restricted to trusted controlled traffic; external gRPC production targets stay required. The additional official-example ABI/load investigation passes 16 HTTP/six startup refusals on both compilers with no native WAF transactions; further native WAF integration is optional work, not completed by this investigation.
- [Traefik's WASM example](https://github.com/traefik/plugindemowasm) and
  [http-wasm-guest](https://github.com/blndfsk/http-wasm-guest) establish a Rust
  guest route to evaluate. Verify actual host ABI, chunk/body behavior and
  available outbound HTTP/UDS support before selecting a replacement. A WASM
  guest cannot link the native engine, and guest I/O must not be assumed from
  the availability of host-side MSE1/UDS code.
- lighttpd needs matched plugin hooks/structures and lifecycle review. bindgen
  is a candidate for declarations; rustix/Hyper/http-body serve actual OS/proxy
  requirements, not automatic replacements for native hooks.

## Remaining candidate catalogue

Evaluate exact versions, license texts, MSRV, maintenance, dependencies,
advisories and needed API behavior before adoption or rejection (ADR-006):

- Apache: apache-rs, apr, apr-sys, bindgen, misc-conf.
- NGINX: ngx, nginx-sys, nginx-src, nginx-config, nginx-lint-parser,
  nginx-discovery, rsnx.
- HAProxy: haproxy-api, haproxy-config, haproxy-protocol,
  haproxy-spoa-hub-plugin-api, spop, libev-haproxy, haproxy-stats,
  haproxy-stats-socket, ha_proxy_protocol, haprox-rs, proxy-header,
  haproxy-brotli, haproxy-geoip2, mlua, ppp.
- Envoy: envoy_extproc_sdk, envoy_http, envoy-types, chio-envoy-ext-authz,
  ext-proc-http-bridge, envoy-dynamic-modules-rust-sdk, envoy-grpc-ext-proc,
  envoy-ext-proc-stubs, envoy-dummy-stats, evoxy-abi, xds-api, xfcc-parser,
  proxy-wasm, envoy-sdk and the official revision-matched SDK.
  Current-call-site decisions and official SDK compiler evidence are recorded in
  [ADR-006](ADR-006-rust-library-selection.md); additional official-example ABI/host investigation is now bounded and verified; it does not replace the required external services.
- Traefik: http-wasm-guest and actual host communication APIs.
- lighttpd: bindgen, rustix, hyper, hyper-util, pingora-proxy, http-body,
  http-body-util.

## Alternatives

One sidecar for all profiles would change native topology; native modules for all profiles would change external-service routes. Adding all candidates does not prove API behavior. Evaluate against the actual host contract.

## Consequences

Every profile needs the real host, configuration/start, Allow/Deny and supported
redirect/phase behavior, streaming/limits/late actions, audit correlation,
cancellation/timeouts, concurrency, reload/shutdown and cleanup. H1/H2/H3 are
separate dimensions. Preserve exact legacy references for differential tests;
do not retire C/Go from a build result alone. Library/socket tests do not supply
host acceptance. Full evaluation and all-profile acceptance remain open.

## Security impact

Preserve private IPC, bounded state and explicit native lifetimes. Review host pointers, unwinding, thread affinity and teardown before promotion. Experimental Envoy modules retain their documented trust boundary.

## Test and evidence impact

Apply the acceptance dimensions above to each real host/profile/artifact pair. Keep build, configuration, library, protocol and host evidence distinct.

## Affected documentation

Paired architecture/connector documentation, local migration records and [the current Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.md).

Apache update2026-12-22: apache-rs 0.0.4 was evaluated against its current
[build script](https://github.com/studersi/apache-rs/blob/master/build.rs): fixed
system include paths and bindgen 0.69.4 do not fit explicit external SDK
selection. Bindgen0.73.2 instead generates declarations directly from the
selected APXS headers. APR remains host-owned, with one cleanup owning each
Rust allocation; independent apr/apr-sys pool owners are not added. Bounded
Prefork H1 is observed, including Directory/Location inheritance and request-owned
merges of master-prepared rule fragments/event handles. Generated declarations
also cover Apache's explicit NOT_IN_HTACCESS context check. Threaded MPMs and
dynamic .htaccess policies remain rejected pending their own implementations.

## Traefik host API observation, 2026-12-24

The actual official Traefik 3.8.3 executable, release commit
`c2f95b0c01003af5c1807f2fe7d1ab75948b8de0`, loads a Rust
`http-wasm-guest 1.2.0` Preview1 guest on both Rust 1.90 and Stable 1.100.1.
Its WasmEdgeV2 socket imports support the observed Unix and loopback TCP
exchanges. Eight real host instances across both compilers pass 40 HTTP checks,
64 outbound callback attempts and 16 intended 502 peer-error controls. Kernel
Unix peer identity or connected TCP host FD, binary bytes, an absolute 500 ms
guest deadline, physical HTTP completion, fresh execution-context preflight and
normal host/fixture cleanup are independently checked.

The reusable Framework lane names this evidence `sdk_host_api_investigation`:
native engine exercised is false, with zero native transactions/events.
The Unix/TCP echo fixture does not establish MSE1 semantics or replace the Go
middleware. Native libModSecurity stays outside Wasm and must still be reached
through the Rust runtime and modsecurity-rs.

Traefik's selected `http-wasm-host-go 0.7.0` buffers the complete response before
the body-reading response callback. In the unbuffered probe the client receives
the first prefix before origin EOS, while the guest deliberately reads no
response body. The buffered variant reads the exact complete body and holds
that prefix until origin EOS. Neither observation establishes incremental
response-body inspection, physical-completion notification to the native
transaction or complete P3/P4/late-action parity. The final Rust middleware and
its response companion/lifecycle contract require implementation and matching
host acceptance before any Go reference is retired. See
[ADR-006](ADR-006-rust-library-selection.md#traefik-wasm-candidates-2026-12-24).
