# lighttpd Rust host ABI — draft

**Language:** English | [Deutsch](README.de.md)

This directory contains the draft Rust implementation of the selected lighttpd
ABI-2 host hooks. It is a standalone Cargo workspace named
`lighttpd-rust-host-abi-aggregate`, with `staticlib` and `rlib` outputs and Rust
1.90 as its declared minimum. It is not a member of the root Cargo workspace.
The normal Parent host builder and a matching Framework Rust-host consumer
remain to be integrated. Source availability does not establish a successful
build, final host link or hosted-runtime acceptance.

The [Parent lighttpd connector](../README.md) supplies the separate
`native-patched` plugin. Its nine native owner tests and its final module link
are separate acceptance work; they are not tests of this aggregate package.

## SDK and generator contract

The native implementation requires Linux x86-64, identical Cargo `HOST` and
`TARGET`, and a configured lighttpd **1.4.85** SDK. The SDK must preserve the
external release C implementation bytes while supplying the selected ABI-2
declarations in `http_chunk.h`, `plugin.h`, `plugins.h` and `request.h`.
Unmodified stock headers do not provide this ABI. Generated `config.h` must
report `PACKAGE_VERSION` as `1.4.85`.

| Input | Meaning |
| --- | --- |
| `LIGHTTPD_HOST_SOURCE` | Selected SDK source directory containing `src/` and the real ABI-2 headers. |
| `LIGHTTPD_HOST_BUILD` | Matching configured SDK build directory containing generated `config.h`. |
| `LIGHTTPD_HOST_CLANG_ARGS` | File containing the selected additional C ABI arguments, separated by NUL bytes. |
| `LIGHTTPD_HOST_LIBCLANG_FILE` | Exact shared libclang file expected by the layout probe. |
| `LIBCLANG_PATH` | Directory selecting that same shared libclang library for bindgen and clang-sys. |

`bindgen` is pinned to **0.73.2** and `clang-sys` to **1.9.1** with runtime
library loading. Both generation paths must load the selected real libclang.
`BINDGEN_EXTRA_CLANG_ARGS` is refused; additional ABI arguments belong in the
explicit argument file. `build.rs` generates `lighttpd.rs`,
`layout_assertions.rs` and `c-layouts.json` in Cargo's `OUT_DIR`, using actual
SDK declarations and 21 selected type layouts. Handwritten ABI fixtures are
not build inputs.

## Reproduce the declaration-only SDK source

The offline [source projector](tools/project_sdk.py) reads the existing Parent
lighttpd version contract and verifies the selected release archive SHA-256.
It applies [declarations-only.patch](bindgen/declarations-only.patch) to exactly
`src/http_chunk.h`, `src/plugin.h`, `src/plugins.h` and `src/request.h`.
Every other release file and its bytes are retained. The output must be a
fresh absolute directory outside the checkout; its parent must already exist.

With the existing archive under your external build root:

```sh
python3 modsecurity-connectors/lighttpd/host-abi/tools/project_sdk.py \
  --archive "$BUILD_ROOT/lighttpd-1.4.85.tar.xz" \
  --output "$BUILD_ROOT/lighttpd-abi2-source"
```

The command writes a JSON source receipt to stdout. Save it outside the
projected source tree. It records both complete release/projected file hash
maps and the four changed headers; it asserts neither configuration nor build
or runtime execution. There is no network access or compiler invocation.
Eleven unchanged Framework behavior tests pass after their initial RED;
standard cases and selectors are unaffected. The actual CLI also projects all
340 files from the selected official archive; every output hash matches the
configured SDK used by the passed native-library build. A complete host
producer must still configure the source and supply matching SDK inputs.

## Features and external providers

`native-abi2` is enabled by default and enables genuine SDK bindings, layout
assertions and native providers. Without it, the crate exposes its pure Rust
logic; those tests do not qualify native SDK integration. Enable `host-splice`
exactly when the selected SDK defines `HAVE_SPLICE`, including an empty CMake
macro definition. The existing const assertion compares the selected feature
with the SDK-derived flag and rejects a mismatch during compilation.

[providers.json](providers.json) records 33 Rust exports and 23 Rust replacement
seams. The six separate original helper delegates are
`h1_check_expect_100`, `h1_chunked`, `h1_read_body_unknown`,
`gw_connection_close`, `gw_authorizer_ok` and `gw_recv_response_error`.
Their `__ltt_c_` aliases must resolve to unchanged external C implementations
in fresh objects. Other original delegate references also remain real link
requirements. No C implementation shim is supplied by this directory.

The host build still needs exact definition/call-edge proofs for all selected
seams, verified delegate aliases, the real Rust archive and final link closure.
Builtins and dynamic modules must share the same SDK declarations and plugin
ABI/version identity. Compilation or generated layouts alone do not prove
that the final host calls the Rust implementation.

## Observed build result

The product-code snapshot passed normal offline Cargo builds with **Rust
1.100.1** against the configured ABI-2 SDK: **33/33 pure** and **36/36 native**
tests passed, with no failed, ignored or filtered cases. These are **36 unique
owned definitions**, with 33 shared across both feature selections. All 21
actual SDK type layouts produced compiled Rust const assertions; bindgen
emitted no additional runtime layout tests. The real static archive defines
all 33 required Rust exports once. The existing file-range test first caught a
negative remaining length beyond EOF; its unchanged assertions now pass.

The committed component lockfile is Cargo-generated from the Parent lock's
existing package identities; it introduces no third-party package upgrade.
Rust 1.90 remains the declared minimum and still needs its separate observed
run. The corrected product snapshot also passes all-target Clippy with
`-D warnings`, rerunning all 33 pure and 36 native tests against the same SDK.
Normal Parent-host integration, final provider linkage and hosted-runtime
acceptance remain separate checks.

## Remaining acceptance work

- Complete normal Parent SDK/object/link production and the separately typed
  Framework Rust-host review consumer.
- Preserve the passed 33-test pure and 36-test native results and actual 21-type
  layout proof and passed strict-lint result. Complete the Rust 1.90 check and retain the
  observed SDK/feature-mismatch rejection. Compile/link failures remain failures.
- Complete the Parent plugin's nine native owner tests and real provider/module
  linkage against this same SDK.
- Execute the original cases and real host phase/lifecycle/cleanup checks on
  the required toolchains. Host and full-profile acceptance remain open.

The lighttpd-derived source attribution is retained in
[LICENSE.lighttpd](LICENSE.lighttpd); the package declares
`Apache-2.0 AND BSD-3-Clause`.
