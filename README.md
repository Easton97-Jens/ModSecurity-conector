# ModSecurity Connector

**Language:** English | [Deutsch](README.de.md)

Rust rewrite of the ModSecurity connector. The connector feeds HTTP
transactions from a host (proxy or web server) to libModSecurity and turns the
engine's decision into an action the host can perform.

**Current state:** the Rust crates port the shared Common C layer with the C
behavior as the porting contract (last complete C revision: `f6804b6f`). C
files whose port is complete have been removed. [`common/`](common) keeps only
the units that are not fully ported yet, as templates: the runtime core, the
MRC1 response-companion transport and client, the HTTP authorization service
and the JSONL event writer. They no longer build. The former C/Go host
connectors stay in [`connectors/`](connectors) as the template for their Rust
rewrite; they no longer build. Each host has a Rust crate under
`modsecurity-connectors/`; no host connector is functional yet (the Envoy
ext_proc crate is a protocol skeleton without libModSecurity, the others are
scaffolds).

## Workspace

| Crate | Purpose |
| --- | --- |
| [`modsecurity-rs`](modsecurity-rs) | FFI binding to libModSecurity ≥ 3.0.18 (RAII handles, shared-state lock, pure-Rust mock backend) |
| [`modsecurity-core`](modsecurity-core) | Port of the Common layer: configuration parsing, request/response mapping contracts, decisions, events, the transaction contract, the engine wrapper (generic over the `Ops` trait) and the runtime parts that need no native binding (MRC1 response-companion client) |
| [`modsecurity-connectors/engvoyext_proc`](modsecurity-connectors/engvoyext_proc) | Envoy ext_proc gRPC service skeleton |
| `modsecurity-connectors/{apache,nginx,haproxy,lighttpd,traefik}` | Scaffolds of the remaining host connectors; their C/Go templates are in `connectors/<host>` |

Host connectors talk to libModSecurity directly: each connector crate
implements the engine operations (`Ops`) over `modsecurity-rs`, while
`modsecurity-core` stays engine-agnostic.

## Build and test

Requirements:

- Rust 1.90 (the channel in [`rust-toolchain.toml`](rust-toolchain.toml)) with
  rustfmt and clippy;
- the tested libModSecurity v3.0.19 (API minimum v3.0.18), selected with `MODSECURITY_INCLUDE_DIR` and
  `MODSECURITY_LIB_DIR` (otherwise pkg-config, then the system directories);
- an absolute `OUTPUT_ROOT` outside the checkout for the Cargo build output.

```sh
OUTPUT_ROOT=/var/tmp/modsecurity-connector \
MODSECURITY_INCLUDE_DIR=/opt/libmodsecurity/include \
MODSECURITY_LIB_DIR=/opt/libmodsecurity/lib \
LD_LIBRARY_PATH=/opt/libmodsecurity/lib \
make test-rust
```

`make test-rust` runs `cargo fmt --check`, the workspace tests against
libModSecurity, `cargo doc` with warnings denied, clippy (`CLIPPY=require`
makes it mandatory) and the mock backend tests.

The [`test-rust`](.github/workflows/test-rust.yml) workflow builds the pinned
libModSecurity release (SHA-256 verified) and runs the same checks with the
pinned toolchain and with stable Rust.

## Test framework

[`modules/ModSecurity-test-Framework`](modules/ModSecurity-test-Framework) is
the separately versioned test framework. Rust-specific adapter and guard tests
are developed in its paired branch. The ordinary Parent gitlink remains an
independent revision selection; Framework-based jobs need exact-head checks
against the selected pair. No full connector profile is accepted yet.

## Security and license

Report vulnerabilities as described in [SECURITY.md](SECURITY.md). The project
is licensed under Apache-2.0 ([LICENSE](LICENSE)); third-party notices are in
[licenses/](licenses/README.md).

## Documentation

Start at the [documentation index](docs/README.md) for the Rust architecture,
build and test commands, version sources, and the remaining migration work.
English and German companions are maintained together.
