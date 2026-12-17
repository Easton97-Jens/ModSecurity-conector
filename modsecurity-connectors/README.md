# modsecurity-connectors

**Language:** English | [Deutsch](README.de.md)

Status: Rust migration in progress; one connector skeleton, no production
replacement yet.

Each host profile becomes its own crate below this directory. The root
`Cargo.toml` lists every connector crate as a workspace member; this
directory itself is not a crate.

| Crate | Host profile | Current state |
| --- | --- | --- |
| `engvoyext_proc` | Envoy ext_proc (gRPC) | Skeleton. Uses the official Envoy protos through `envoy-types` 0.8 and `tonic` 0.14. The request-header phase passes through a `RequestInspector` seam; the default inspector resolves the transaction id with the ported Common logic and returns `Continue`. Other phases return protocol-correct continue responses. No libmodsecurity inspection yet. |

The remaining nine host profiles (Apache, NGINX, HAProxy HTX, HAProxy
SPOE/SPOP, Envoy ext_authz, Traefik native UDS, Traefik forwardAuth,
lighttpd patched, lighttpd stock/sidecar) have no Rust crate yet.

The existing C, Go and Python connectors in `../connectors/` remain the
product implementation. They are removed only after a Rust connector reaches
evidenced parity and the removal is explicitly approved.

## Build and test

```sh
OUTPUT_ROOT=<absolute path outside the checkout> make test-rust
```

`make test-rust` runs `ci/tools/run-rust-tests.sh`: the rustfmt check, the
workspace tests with the libmodsecurity backend, clippy when it is installed
(otherwise reported as skipped; `CLIPPY=require` makes it mandatory) and the
mock-backend tests. `MODE=engine` or `MODE=mock` runs one half. Cargo writes
its build output below `OUTPUT_ROOT`. Direct Cargo use works as well:

```sh
CARGO_TARGET_DIR=<external build root> cargo test --workspace
```

`modsecurity-rs` links the installed libmodsecurity by default. The build
adapter honors the Framework contract variables `MODSECURITY_INCLUDE_DIR` and
`MODSECURITY_LIB_DIR`, then tries `pkg-config`, then the system library
directories. Without the SDK, test the wrapper with the mock backend:

```sh
cargo test -p modsecurity-rs --no-default-features --features mock
```
