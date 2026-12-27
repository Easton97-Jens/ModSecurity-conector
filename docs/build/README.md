# Build documentation

**Language:** English | [Deutsch](README.de.md)

This page explains how to build and check the Rust workspace against
libModSecurity. A build or test result proves only its own layer; it is not
runtime evidence for a host connector. Retained C/Go build guides are reference
inputs; the current Rust targets and selected release contracts govern this build.

## Prerequisites

| Input | Version | Notes |
| --- | --- | --- |
| Rust toolchain | 1.90 (MSRV) or newer, with `rustfmt` and `clippy` | `rustup` picks up [`rust-toolchain.toml`](../../rust-toolchain.toml) automatically |
| C toolchain and `pkg-config` | any current | Needed to link against libModSecurity |
| libModSecurity | selected v3.0.19; minimum API v3.0.18 | The [`test-rust` workflow](../../.github/workflows/test-rust.yml) pins the tested release; `modsecurity-rs` refuses older headers |

The [version pin reference](../reference/version-pins.md) lists where each pin
lives.

## Building the selected libModSecurity v3.0.19

The `test-rust` workflow builds the release tarball as follows; a local build
follows the same steps. Choose a prefix outside the checkout.

~~~sh
sudo apt-get install --no-install-recommends build-essential pkg-config \
  libpcre2-dev libyajl-dev libxml2-dev libcurl4-openssl-dev \
  libmaxminddb-dev libfuzzy-dev libclang-dev libssl-dev zlib1g-dev apache2-dev
version=3.0.19
sha256=4e8f62b55980e8fc922750878105be7720a8f3286faafa57a2bf8c3f5a68dc81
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

The merge working-tree lock and generated view now select Python 3.15.3.
Check their exact committed provenance, the interpreter, and the Framework
job inventory before using a Python result as current evidence.

## Troubleshooting

| Message | Cause and fix |
| --- | --- |
| `libModSecurity headers not found` | Set `MODSECURITY_INCLUDE_DIR` and `MODSECURITY_LIB_DIR` to the selected v3.0.19 prefix, or make `modsecurity.pc` visible through `PKG_CONFIG_PATH` |
| `declares MODSECURITY_VERSION_NUM …; modsecurity-rs requires libModSecurity >= 3.0.18` | The headers are below the API minimum; use the selected v3.0.19 release for this workflow |
| `MODSECURITY_LIB_DIR=… does not contain libmodsecurity.so` | Point the variable at the `lib` directory of the prefix |
| Test binary fails with `libmodsecurity.so.3: cannot open shared object file` | Add the `lib` directory to `LD_LIBRARY_PATH` |
| `OUTPUT_ROOT must be outside the checkout` | Choose an output directory outside the repository |
| `SKIPPED: clippy is not installed` | Install clippy (`rustup component add clippy`) or accept the skip locally; CI uses `CLIPPY=require` |
