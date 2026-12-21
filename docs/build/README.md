# Build documentation

**Language:** English | [Deutsch](README.de.md)

This page explains how to build and check the Rust workspace against
libModSecurity. A build or test result proves only its own layer; it is not
runtime evidence for a host connector. The build guides of the former C/Go
connectors were removed with them; they remain in the Git history (last
complete C revision `f6804b6f`).

## Prerequisites

| Input | Version | Notes |
| --- | --- | --- |
| Rust toolchain | 1.88 (MSRV) or newer, with `rustfmt` and `clippy` | `rustup` picks up [`rust-toolchain.toml`](../../rust-toolchain.toml) automatically |
| C toolchain and `pkg-config` | any current | Needed to link against libModSecurity |
| libModSecurity | v3.0.18 or newer | The `modsecurity-rs` build script refuses older headers |

The [version pin reference](../reference/version-pins.md) lists where each pin
lives.

## Building libModSecurity v3.0.18

The `test-rust` workflow builds the release tarball as follows; a local build
follows the same steps. Choose a prefix outside the checkout.

~~~sh
sudo apt-get install --no-install-recommends build-essential pkg-config \
  libpcre2-dev libyajl-dev libxml2-dev libcurl4-openssl-dev \
  libmaxminddb-dev libfuzzy-dev
version=3.0.18
sha256=971e764a456c5b8da431026cfc7bd879d972e25d446e199920722433bdf3f920
root=/srv/modsecurity-work/libmodsecurity
mkdir -p "$root/src"
curl --fail --location --proto '=https' --tlsv1.2 \
  --output "$root/modsecurity-v$version.tar.gz" \
  "https://github.com/owasp-modsecurity/ModSecurity/releases/download/v$version/modsecurity-v$version.tar.gz"
printf '%s  %s\n' "$sha256" "$root/modsecurity-v$version.tar.gz" | sha256sum --check --strict
tar -xzf "$root/modsecurity-v$version.tar.gz" -C "$root/src"
cd "$root/src/modsecurity-v$version"
./configure --prefix="$root/prefix" --disable-doxygen-doc --disable-examples --without-lua
make -j"$(nproc)"
make install
~~~

Always verify the checksum before unpacking. `/srv/modsecurity-work` is an
example path, not a repository default.

## Building and testing the workspace

Point the build at the libModSecurity prefix and run the repository target:

~~~sh
export MODSECURITY_INCLUDE_DIR="$root/prefix/include"
export MODSECURITY_LIB_DIR="$root/prefix/lib"
export LD_LIBRARY_PATH="$root/prefix/lib"
make test-rust OUTPUT_ROOT=/srv/modsecurity-work/out
~~~

`make test-rust` runs, in this order: the rustfmt check, `cargo test --workspace`
with the libModSecurity backend, `cargo doc` with warnings denied, clippy with
warnings denied, and the `modsecurity-rs` tests with the pure-Rust mock
backend. `MODE=engine` or `MODE=mock` runs one half; `CLIPPY=require` fails when
clippy is missing. All variables are described in the
[variable reference](../reference/variables.md).

Cargo can also be called directly; keep its output outside the checkout:

~~~sh
export CARGO_TARGET_DIR=/srv/modsecurity-work/out/rust-target
cargo build --workspace --all-targets --locked
cargo test --workspace --locked
cargo test -p modsecurity-rs --no-default-features --features mock --locked
~~~

The last command needs no libModSecurity: it tests the binding with its mock
backend.

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | The target completed its checks |
| `1` | A check failed, or an input such as `OUTPUT_ROOT` is invalid |
| `77` | `BLOCKED`: a prerequisite is missing, for example `cargo`, `rustfmt`, or clippy with `CLIPPY=require` |

## Python for CI tooling

The Parent's Python tools (version updaters, workflow-pin and submodule tools)
run with the exact interpreter in [`.python-version`](../../.python-version),
a generated view of `python_version` in
[`ci/tooling/project-versions.lock.json`](../../ci/tooling/project-versions.lock.json).
Python-executing workflow jobs install it with `actions/setup-python` and
`python-version-file: .python-version`; the version literal is not repeated in
workflow YAML. The `update-python-version` workflow proposes a new stable patch
release. Locally, `make python-env` provisions a matching `.venv`; see
[CI security tooling](../security/ci-security-tooling.md) for the tool locks.

The pinned Framework checks this contract against a closed job inventory that
still lists the removed C/Go workflows. Updating that inventory is Framework
work.

## Troubleshooting

| Message | Cause and fix |
| --- | --- |
| `libModSecurity headers not found` | Set `MODSECURITY_INCLUDE_DIR` and `MODSECURITY_LIB_DIR` to the prefix of a v3.0.18 build, or make `modsecurity.pc` visible through `PKG_CONFIG_PATH` |
| `declares MODSECURITY_VERSION_NUM …; modsecurity-rs requires libModSecurity >= 3.0.18` | The headers belong to an older release; build v3.0.18 |
| `MODSECURITY_LIB_DIR=… does not contain libmodsecurity.so` | Point the variable at the `lib` directory of the prefix |
| Test binary fails with `libmodsecurity.so.3: cannot open shared object file` | Add the `lib` directory to `LD_LIBRARY_PATH` |
| `OUTPUT_ROOT must be outside the checkout` | Choose an output directory outside the repository |
| `SKIPPED: clippy is not installed` | Install clippy (`rustup component add clippy`) or accept the skip locally; CI uses `CLIPPY=require` |
