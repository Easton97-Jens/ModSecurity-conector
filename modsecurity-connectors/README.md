# modsecurity-connectors

**Language:** English | [Deutsch](README.de.md)

Status: Rust migration in progress; one connector skeleton, no production
replacement yet.

Each host profile becomes its own crate below this directory. The root
`Cargo.toml` lists every connector crate as a workspace member; this
directory itself is not a crate.

| Crate | Host profile | Current state |
| --- | --- | --- |
| `engvoyext_proc` | Envoy ext_proc (gRPC) | Skeleton. No libModSecurity inspection yet. See below. |

`engvoyext_proc` uses the official Envoy protos through `envoy-types` 0.8 and
`tonic` 0.14:

- Header values are read from `raw_value`, the field Envoy fills; `value` is
  a fallback for other senders.
- The request-header phase passes through a `RequestInspector` seam. The
  default inspector resolves the transaction id with the ported Common logic
  and returns `Continue`; a blocking inspector produces an `ImmediateResponse`
  whose status is normalized with the Common block-status table (`0` becomes
  403, invalid or not-allowed codes become 500).
- The transaction id is sent as dynamic metadata (`msconnector` /
  `transaction.id`) on the continue path and on the block path. Envoy applies
  it only when `metadata_options.receiving_namespaces.untyped` lists
  `msconnector`.
- Body chunks get a continue answer. In `FULL_DUPLEX_STREAMED` mode, announced
  in `protocol_config` on the first message, each chunk goes back unchanged as
  a streamed body response, because Envoy no longer holds it.
- Messages with `observability_mode` and flow-control-only messages get no
  answer; a message without a known request case ends the stream with
  `UNIMPLEMENTED`.
- The binary listens on `ENGVOYEXT_PROC_LISTEN` (default `127.0.0.1:9903`,
  plaintext, unauthenticated), accepts messages up to
  `ENGVOYEXT_PROC_MAX_MESSAGE_BYTES` (default 4 MiB), uses TCP and HTTP/2
  keepalive, and shuts down gracefully on SIGTERM and SIGINT.

The remaining nine host profiles (Apache, NGINX, HAProxy HTX, HAProxy
SPOE/SPOP, Envoy ext_authz, Traefik native UDS, Traefik forwardAuth,
lighttpd patched, lighttpd stock/sidecar) have no Rust crate yet.

The existing C, Go and Python connectors in `../connectors/` remain the
product implementation. They are removed only after a Rust connector reaches
evidenced parity and the removal is explicitly approved.

## Build and test

`modsecurity-rs` is written against **libModSecurity v3.0.18** and its build
refuses older versions. Point the build at a v3.0.18 build:

```sh
MODSECURITY_INCLUDE_DIR=<prefix>/include MODSECURITY_LIB_DIR=<prefix>/lib \
OUTPUT_ROOT=<absolute path outside the checkout> make test-rust
```

`make test-rust` runs `ci/tools/run-rust-tests.sh`: the rustfmt check, the
workspace tests with the libModSecurity backend, clippy when it is installed
(otherwise reported as skipped; `CLIPPY=require` makes it mandatory) and the
mock-backend tests. `MODE=engine` or `MODE=mock` runs one half. Cargo writes
its build output below `OUTPUT_ROOT`. Direct Cargo use works as well:

```sh
CARGO_TARGET_DIR=<external build root> cargo test --workspace
```

The build adapter honors the Framework contract variables
`MODSECURITY_INCLUDE_DIR` and `MODSECURITY_LIB_DIR`, then tries
`pkg-config`, then the system directories. With `MODSECURITY_LIB_DIR` set it
also records that directory as the runtime library path, so the binaries load
the library they were linked against. Without the SDK, test the wrapper with
the mock backend:

```sh
cargo test -p modsecurity-rs --no-default-features --features mock
```
