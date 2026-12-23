# modsecurity-connectors

**Language:** English | [Deutsch](README.de.md)

The Rust migration covers ten host profiles. The root `Cargo.toml` lists
the connector crates as workspace members. The table records the current
Rust adapter work and the dependencies for host integration.

Host runs mentioned below are historical results from the 2026-12-20 handoff,
not fresh acceptance of subsequent changes. Native Apache/NGINX module exports
remain scaffolds; a compiled `cdylib` does not prove a loadable host module.
The separate `ext_authz` crate is an experimental prototype and does not
replace the composite service or establish production readiness.

| Crate | Host profile | Current state |
| --- | --- | --- |
| `engvoyext_proc` | Envoy ext_proc (gRPC) | Native gRPC tests and bounded actual Envoy TLS/H1 tests pass. Full host/protocol parity remains pending. |
| `engvoyext_proc` | Envoy ext_authz (gRPC composite) | P1/P2 authorization followed by response-only ext_proc on the same Rust transaction. Fresh Envoy host acceptance and separate HTTP/MRC1 service adoption remain open. |
| `apache` | Apache httpd module | Native Prefork hooks/filters and scoped merging implemented; bounded H1 evidence. Complete host/MPM/configuration parity remains open. |
| `haproxy` | HAProxy HTX | Native direct Core engine and separate response-companion callbacks. Bounded actual-host lanes pass; complete profile acceptance remains required. |
| `haproxy` | HAProxy SPOE/SPOP | Shared Runtime and original-context MRC1, plus the optional native HTTP/1 observer. Actual host fixtures cover 45 HTTP/45 native contexts/220 original events; complete profile acceptance remains required. The request-only diagnostic stays separate. |
| `lighttpd` | lighttpd patched | Opt-in actual ABI-2 Rust plugin, shared native Core ownership and request/response/body/abort/reset callbacks. Bounded H1 lane passes; full profile acceptance remains required. |
| `lighttpd` | lighttpd stock/sidecar | Shared Runtime/CLI, private request spool, progressive HTTP/1.1 responses, observed writes and receipts. Complete lighttpd host/differential/load/multicore acceptance remains pending. |
| `nginx` | NGINX HTTP module | Native registration, hooks and filters implemented; bounded H1 evidence. Complete protocol/host parity remains open. |
| `traefik` | Traefik native UDS | Shared Runtime MSE1 CLI and native component checks pass; existing Go middleware remains. Full Traefik host acceptance is pending. |
| `traefik` | Traefik forwardAuth | Actual async controller/CLI, private MTP1/MRC1 and bounded Go interoperability pass. Full startup/host parity remains open. |

Core enforces `#![forbid(unsafe_code)]` and uses `zeroize` for memory clearing.
`NativeOps` also forbids unsafe code. `LoadedEngine` remains non-Send/non-Sync,
with compile-fail tests protecting owner affinity. libModSecurity FFI and native
host pointer operations remain separate review boundaries. There is no workspace-wide
claim that every connector is unsafe-free or fully integrated.

## Shared Runtime

`NativeOps` implements `RuntimeOps` as well as `Ops`. The generic Core Runtime
provides P1–P4 processing, streaming/EOS, response commitment, observed host
actions, cancellation, timeout, logging, finalization and snapshots. Its live
companion registry keeps the original transaction across request/response
handoff, with separate pending/total limits, one-use capabilities, preclaim,
TTL and shutdown. Engine callbacks and cleanup run outside the registry mutex.
MRC1 server connections and a private listener now drive those live leases,
with peer checks, bounded frames/deadlines, connection admission and inode-aware
cleanup. The shared request-authorization pipeline uses real P1/P2 and retains
reply ownership until a complete write, with revocation on failure. Its bounded
HTTP parser preserves URI/Host/version bytes; a loopback TCP adapter/listener
uses actual endpoints, absolute I/O deadlines and bounded admission. The Traefik
forwardAuth controller/CLI, MSE1 service, Envoy ext_proc native owner and stock
lighttpd sidecar use this Runtime. Remaining adapter adoption, bounded multicore workers and complete
host acceptance remain open.
Historical host reports do not certify these local changes.

## Envoy ext_proc

`engvoyext_proc` uses the official Envoy protos through `envoy-types` 0.8 and
`tonic` 0.14. Select exactly one nonempty `ENGVOYEXT_PROC_RUNTIME_CONFIG`
(shared Runtime configuration) or `ENGVOYEXT_PROC_RULES_FILE` (legacy rules-only
entry). The actual Core Runtime/RuntimeTransaction and native rules stay on a
dedicated owner thread, with one transaction per admitted processing stream.
The legacy entry keeps streaming bodies, `phase4_mode=off` and `x-request-id`.
See the [Envoy service guide](engvoyext_proc/README.md) for configuration,
operator provenance, limits and qualification boundaries.

- Header values are read from `raw_value`, the field Envoy fills; `value` is
  a fallback for other senders.
- The native service processes request headers and body (P1–P2), then response
  headers and body (P3–P4). Before response headers pass, a disruptive decision
  becomes an `ImmediateResponse` using the Common block-status table.
- The transaction id is sent as dynamic metadata (`msconnector` /
  `transaction.id`) on the continue path and on the block path. Envoy applies
  it only when `metadata_options.receiving_namespaces.untyped` lists
  `msconnector`.
- Request bodies may be streaming or buffered; response bodies must stream.
  Match Envoy's processing mode to the actual Runtime configuration. The
  [Envoy streaming template](../connectors/envoy/config/envoy-ext-proc-streaming.yaml.in)
  supplies `STREAMED` modes and required request attributes. The native flow
  requires ordered phases and declared EOS or trailers; pending native append
  decisions do not invent EOS. Observed messages get no reply. Late rules
  produce RPC Continue in Off/Safe and gRPC `ABORTED` in Strict. Native response
  Reject remains terminal even in Safe. These RPC outcomes do not prove an
  actual downstream HTTP write, reset or host action; full Envoy-host and
  physical late enforcement acceptance remain open.
- `ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS` sets the aggregate limit across gRPC
  connections (default 64, capped at 128). At capacity, the service rejects a
  new stream with `RESOURCE_EXHAUSTED` before creating stream state. A completed
  or cancelled stream frees its slot.
- `ENGVOYEXT_PROC_STREAM_IDLE_TIMEOUT_MS` (default `30000`) bounds each wait
  for Envoy. `ENGVOYEXT_PROC_STREAM_MAX_LIFETIME_MS` (default `300000`) sets the
  deadline from admission. The earlier deadline ends the RPC with
  `DEADLINE_EXCEEDED` and frees its slot. All three settings take positive
  integers.
- The binary listens on `ENGVOYEXT_PROC_LISTEN` (default `127.0.0.1:9903`,
  plaintext, unauthenticated), accepts messages up to
  `ENGVOYEXT_PROC_MAX_MESSAGE_BYTES` (default 4 MiB), uses TCP and HTTP/2
  keepalive, and shuts down gracefully on SIGTERM and SIGINT.

The legacy connector implementations in `../connectors/` are the behavioral
reference for their Rust replacements. The migration covers all ten logical
profiles, including the native host modules and separate services. Remove a
legacy implementation after its Rust replacement has demonstrated equivalent
behavior in the matching host profile.

For the Envoy gRPC composite configuration, set `ENGVOYEXT_PROC_COMPOSITE=1`
on the loopback service. Point both filters at that listener using the
[composite template](../connectors/envoy/config/envoy-ext-authz-composite.yaml.in).
Envoy receives the one-use lease in untyped filter metadata, and the same
native transaction handles the response. A terminal authorization reply
uses a separate metadata marker and retains no response lease.
The existing one-use association is preserved; canonical Core ext_authz
registry/lease ownership and the separate HTTP service remain migration work.

## Traefik native UDS

```sh
TRAEFIK_ENGINE_SOCKET=/absolute/path/to/private/engine.sock \
TRAEFIK_ENGINE_RULES_FILE=/absolute/path/to/modsecurity.conf \
TRAEFIK_ENGINE_PHASE4_MODE=safe \
  "$CARGO_TARGET_DIR/debug/traefik_engine_service"
```

Use the [local plugin configuration](../connectors/traefik/config/traefik-native-middleware-dynamic.yaml)
with the same socket path and phase-4 mode. Traefik and the engine must run
under the same user. The canonical socket directory must be owned by that
user with mode `0700` and protected ancestors. The engine validates peer
credentials and removes only its own socket on shutdown. The service also
supports the explicit configuration/serve CLI and shared Runtime events;
see the [MSE1 commands and bounded evidence](traefik/README.md#shared-runtime-mse1-service).
Safe/Strict wire acknowledgements are tested. Full Traefik host/physical late
handling and complete configuration/CLI/fault/load parity remain open.

## Build and test

`modsecurity-rs` has an API minimum of **libModSecurity v3.0.18** and its build
refuses older versions. The current pinned GitHub SDK is **v3.0.19**. Point the
build at that release:

```sh
MODSECURITY_INCLUDE_DIR=<prefix>/include MODSECURITY_LIB_DIR=<prefix>/lib \
OUTPUT_ROOT=<absolute path outside the checkout> make test-rust
```

`make test-rust` runs `ci/tools/run-rust-tests.sh`: the rustfmt check, the
workspace tests with the libModSecurity backend, `cargo doc` with warnings
denied, clippy when it is installed (otherwise reported as skipped;
`CLIPPY=require` makes it mandatory) and the mock-backend tests. The mock half
includes the FFI and HAProxy demonstration, plus expected rejection of mixed
or missing backends. `MODE=engine` or `MODE=mock` runs one half. Cargo writes
its build output below `OUTPUT_ROOT`. Direct Cargo use works as well:

```sh
CARGO_TARGET_DIR=<external build root> cargo test --workspace --locked
```

To build every target and start the Envoy ext_proc service with the SDK
configured as above:

```sh
export MODSECURITY_INCLUDE_DIR=/absolute/path/to/sdk/include
export MODSECURITY_LIB_DIR=/absolute/path/to/sdk/lib
export CARGO_TARGET_DIR=/absolute/path/to/external-build
cargo build --locked --workspace --all-targets
ENGVOYEXT_PROC_RULES_FILE=/absolute/path/to/modsecurity.conf \
  "$CARGO_TARGET_DIR/debug/engvoyext_proc"
```

Set `CARGO_TARGET_DIR` to an external directory. The workspace also builds
`haproxy_modsecurity_spoa`, `haproxy_spop_request`, `lighttpd_stock_sidecar`, `traefik_engine_service` and
`traefik_forwardauth_service`. These binaries share the native engine bridge.
Apache and NGINX also provide native Rust module artifacts with bounded host
evidence; complete profile acceptance remains open.

## Stock lighttpd sidecar

```sh
LIGHTTPD_STOCK_LISTEN=127.0.0.1:8081 \
LIGHTTPD_STOCK_UPSTREAM=127.0.0.1:8082 \
LIGHTTPD_STOCK_RUNTIME_CONFIG=/private/lighttpd/runtime.conf \
  "$CARGO_TARGET_DIR/debug/lighttpd_stock_sidecar"
```

Select exactly one nonempty `LIGHTTPD_STOCK_RUNTIME_CONFIG` or retained
`LIGHTTPD_STOCK_RULES_FILE`. The actual Core Runtime owns native P1-P5,
configuration, identity and cleanup. The sidecar accepts HTTP/1.1 on loopback
and connects to one configured loopback origin. A pinned private 0700 spool
reserves request disk before inspection/replay; responses stream in 2 KiB blocks
with observed write commitment and P4 at EOS. Off/Safe late rules continue;
Strict/native Reject can stop framing after payload already arrived. CLI and
optional final-snapshot receipts are supported. HTTP upgrades and trailers are
unsupported. Complete host/differential/fault/load/multicore acceptance remains open.
The [stock sidecar guide](lighttpd/README.md) describes settings, executable
tests and precise acceptance boundaries. Earlier reverse-proxy sidecar tests
are separate from the current native Apache/NGINX module evidence.

## HAProxy shared Runtime SPOP/MRC1 service

`haproxy_modsecurity_spoa --config PATH --listen 127.0.0.1:PORT
--companion-socket PATH` runs canonical `haproxy-spoe-spop` P1/P2 and retains
that same native context through private MRC1 P3/P4/cleanup. Its ACK owns an
unclaimed handle through complete socket writes without claiming physical HTTP
output. The unchanged profile refuses Strict at startup; Off/Safe and native
body-limit protocol outcomes remain distinct. See the [HAProxy guide](haproxy/README.md)
for exact complete-sample, credential, CLI, quota/deadline and acceptance bounds.
The optional `native-htx` feature supplies real HTTP/1 response callbacks; see the
guide for its exact host build and limits. Pure HTX engine handling, full operational
compatibility and complete host/load acceptance remain required.

## HAProxy request-only SPOE service

```sh
HAPROXY_SPOP_REQUEST_LISTEN=127.0.0.1:18190 \
HAPROXY_SPOP_REQUEST_RULES_FILE=/absolute/path/to/modsecurity.conf \
  "$CARGO_TARGET_DIR/debug/haproxy_spop_request"
```

Configure SPOP 2.0 on loopback with the `check-request` message and a
complete fixed-length request sample, as in the
[request-only Framework fixture](../modules/ModSecurity-test-Framework/connector_suite/adapters/haproxy/harness/i12_spop_host.py).
The frontend must initialize the transaction as blocked and enforce the ACK
status and blocked variables, including when the agent fails. Use a frame
limit compatible with HAProxy's buffer size. The host test checked allow and
rule-based denies in P1 and P2. This diagnostic stays request-only; the separate
shared-Runtime service and native observer provide the companion route above.

The build adapter honors the Framework contract variables
`MODSECURITY_INCLUDE_DIR` and `MODSECURITY_LIB_DIR`, then tries
`pkg-config`, then the system directories. With `MODSECURITY_LIB_DIR` set it
also records that directory as the runtime library path, so the binaries load
the library they were linked against. Without the SDK, test the wrapper with
the mock backend:

```sh
cargo test -p modsecurity-rs -p modsecurity-connector-haproxy --no-default-features --features mock --locked
```

`engine` and `mock` are mutually exclusive. Do not combine them through
`--all-features`; build/test each backend separately. Final Linux artifacts
receive SDK runtime paths through Cargo metadata and their own build scripts
([ADR-004](../docs/decisions/ADR-004-rpath-and-zeroize.md)).
