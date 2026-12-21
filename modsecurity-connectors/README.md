# modsecurity-connectors

**Language:** English | [Deutsch](README.de.md)

The Rust migration covers ten host profiles. The root `Cargo.toml` lists
the connector crates as workspace members. The table records the current
Rust adapter work and the dependencies for host integration.

| Crate | Host profile | Current state |
| --- | --- | --- |
| `engvoyext_proc` | Envoy ext_proc (gRPC) | Runnable `STREAMED` profile with libModSecurity. Local Envoy 1.40.2 runs exercised P1–P4 over HTTP/1.1, HTTP/2 and HTTP/3. Full host parity pending. |
| `engvoyext_proc` | Envoy ext_authz (gRPC composite) | P1/P2 via authorization, then P3/P4 through a response-only ext_proc stream on the same Rust transaction. Local HTTP/1.1, HTTP/2 and HTTP/3 passed. The separate HTTP/MRC1 service remains open. |
| `apache` | Apache httpd module | Request and response head mapping. APR conversion and module callbacks pending. Stock httpd also passed the separate HTTP sidecar test. |
| `haproxy` | HAProxy HTX | Request and response head mapping. Native HTX callbacks pending. |
| `haproxy` | HAProxy SPOE/SPOP | The `haproxy_spop_request` binary enforces P1 and P2 in a request-only host profile. The production response-companion path is pending. |
| `lighttpd` | lighttpd patched | Native request head mapping. Patched module callbacks pending. |
| `lighttpd` | lighttpd stock/sidecar | The `lighttpd_stock_sidecar` binary applies P1–P4 in a bounded HTTP/1.1 profile with a stock lighttpd origin. |
| `nginx` | NGINX HTTP module | Response head mapping. Native request conversion and filters pending. Stock NGINX also passed the separate HTTP sidecar test. |
| `traefik` | Traefik native UDS | Runnable Rust MSE1 engine service. Traefik 3.7.17 with the existing local Go plugin passed HTTP/1.1, HTTP/2 and HTTP/3. |
| `traefik` | Traefik forwardAuth | Requires the shared HTTP authorization service and response-companion integration. |

Each connector crate and the `engvoyext_proc` binary forbid `unsafe` code.
The workspace still has existing `unsafe` in Core memory clearing and in the
libModSecurity FFI crate, including its mock. These are separate migration items.

## Envoy ext_proc

`engvoyext_proc` uses the official Envoy protos through `envoy-types` 0.8 and
`tonic` 0.14. The binary requires `ENGVOYEXT_PROC_RULES_FILE` and verifies the
loaded libModSecurity version before listening. The engine and the rules run
on a dedicated thread with one native transaction per processing stream.

- Header values are read from `raw_value`, the field Envoy fills; `value` is
  a fallback for other senders.
- The native service processes request headers and body (P1–P2), then response
  headers and body (P3–P4). Before response headers pass, a disruptive decision
  becomes an `ImmediateResponse` using the Common block-status table.
- The transaction id is sent as dynamic metadata (`msconnector` /
  `transaction.id`) on the continue path and on the block path. Envoy applies
  it only when `metadata_options.receiving_namespaces.untyped` lists
  `msconnector`.
- Use `STREAMED` body modes and the request attributes in the
  [Envoy streaming template](../connectors/envoy/config/envoy-ext-proc-streaming.yaml.in).
  The native flow requires ordered phases and an end-of-stream marker or
  trailers. Observed messages get no reply. Response-body interventions are
  evaluated and logged after the headers pass, with the legacy phase-4
  `off` policy. Other native body modes and late host enforcement still need
  verification.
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
credentials and removes only its own socket on shutdown. The host tests
used the safe policy. Strict late connection handling and full parity with
the legacy service's structured events and CLI still need verification.

## Build and test

`modsecurity-rs` is written against **libModSecurity v3.0.18** and its build
refuses older versions. Point the build at a v3.0.18 build:

```sh
MODSECURITY_INCLUDE_DIR=<prefix>/include MODSECURITY_LIB_DIR=<prefix>/lib \
OUTPUT_ROOT=<absolute path outside the checkout> make test-rust
```

`make test-rust` runs `ci/tools/run-rust-tests.sh`: the rustfmt check, the
workspace tests with the libModSecurity backend, `cargo doc` with warnings
denied, clippy when it is installed (otherwise reported as skipped;
`CLIPPY=require` makes it mandatory) and the mock-backend tests. `MODE=engine` or `MODE=mock` runs one half. Cargo writes
its build output below `OUTPUT_ROOT`. Direct Cargo use works as well:

```sh
CARGO_TARGET_DIR=<external build root> cargo test --workspace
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
`haproxy_spop_request`, `lighttpd_stock_sidecar` and `traefik_engine_service`.
All four binaries share the native engine bridge. Apache and NGINX currently
provide Rust libraries.

## Stock lighttpd sidecar

```sh
LIGHTTPD_STOCK_LISTEN=127.0.0.1:8081 \
LIGHTTPD_STOCK_UPSTREAM=127.0.0.1:8082 \
LIGHTTPD_STOCK_RULES_FILE=/absolute/path/to/modsecurity.conf \
  "$CARGO_TARGET_DIR/debug/lighttpd_stock_sidecar"
```

The sidecar takes HTTP/1.1 on loopback and connects to one configured
loopback origin. It buffers each body up to 1 MiB and evaluates P4 before
sending the response. HTTP upgrades and trailers are unsupported. The
legacy streaming, spool and late-intervention behavior still needs parity
work. The Apache and NGINX tests used their stock reverse proxies in front
of this sidecar. Native module loading, NGINX header synthesis and NGINX
protocol extraction remain separate work.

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
rule-based denies in P1 and P2. Companion responses and HTX callbacks have
their own porting work.

The build adapter honors the Framework contract variables
`MODSECURITY_INCLUDE_DIR` and `MODSECURITY_LIB_DIR`, then tries
`pkg-config`, then the system directories. With `MODSECURITY_LIB_DIR` set it
also records that directory as the runtime library path, so the binaries load
the library they were linked against. Without the SDK, test the wrapper with
the mock backend:

```sh
cargo test -p modsecurity-rs --no-default-features --features mock
```
