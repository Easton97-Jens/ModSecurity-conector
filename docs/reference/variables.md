# Variables

**Language:** English | [Deutsch](variables.de.md)

This page lists the variables that the current build, test and maintenance
entrypoints read. Set them in the environment or on the `make` command line,
for example `make test-rust OUTPUT_ROOT=/srv/work`. Variables of the former
C connectors were removed with them; they remain in the Git history (last
complete C revision `f6804b6f`).

## Rust workspace

Read by `make test-rust` (`ci/tools/run-rust-tests.sh`) and by the
`modsecurity-rs` build script.

| Variable | Meaning | Default and format |
| --- | --- | --- |
| `OUTPUT_ROOT` | Root for Cargo build output: `rust-target` and `rust-target-mock` below it | `RUNNER_TEMP`; must be an absolute, existing directory outside the checkout |
| `MODE` | Which half of the checks runs | `all` (default), `engine` or `mock` |
| `CLIPPY` | Whether clippy runs | `auto` (default: run when installed, otherwise report it as skipped), `require` (fail when missing) or `off` |
| `MODSECURITY_INCLUDE_DIR` | Directory with the libModSecurity headers | Unset: `pkg-config`, then the system directories. The headers must be v3.0.18 or newer |
| `MODSECURITY_LIB_DIR` | Directory with `libmodsecurity.so` | Unset: `pkg-config`, then the system directories |
| `PKG_CONFIG_PATH` | Search path for `modsecurity.pc` | Standard `pkg-config` behavior |
| `LD_LIBRARY_PATH` | Lets the test binaries find a libModSecurity outside the system directories at run time | Only needed for a non-system build, usually the same directory as `MODSECURITY_LIB_DIR` |
| `RUSTUP_TOOLCHAIN` | Overrides the toolchain from `rust-toolchain.toml` (MSRV 1.88) | CI sets `stable` for the stable job |

`run-rust-tests.sh` sets `CARGO_TARGET_DIR` itself from `OUTPUT_ROOT`.

## Python environment and security tools

Read by the root `Makefile`.

| Variable | Meaning | Default and format |
| --- | --- | --- |
| `PYTHON` | Interpreter for the Framework-delegated targets | Locally the managed `.venv/bin/python`; in CI the interpreter the workflow installs |
| `PYTHON_ENV_AUTO` | Provision the managed `.venv` on demand | `1` locally, `0` in CI |
| `PYTHON_ENV_ROOT` | Store for the managed Python environments | Absolute directory outside the checkout. Empty: the Parent environment is `.venv` in the checkout; `make python-env-framework` requires it |
| `PYTHON_BASE` | Base interpreter that creates the managed environment | `python3` |
| `SECURITY_TOOLS_AUTO` | Install the locked security tools before a delegated target | `1` locally, `0` in CI |
| `RUNNER_TEMP` | Run-private directory; the security tools go to `$RUNNER_TEMP/security-tools` | Set by GitHub Actions; set it explicitly for local runs |

## Framework delegation

Every target that the root `Makefile` does not define is delegated to the
pinned Framework (`connector_suite/connector.mk`).

| Variable | Meaning | Default and format |
| --- | --- | --- |
| `CONNECTOR_ROOT` | Parent checkout passed to the Framework | The directory of the root `Makefile` |
| `CONNECTOR_REVISION` | Parent revision passed to the Framework | `git rev-parse HEAD` |
| `FRAMEWORK_ROOT` | Framework checkout | `modules/ModSecurity-test-Framework` |
| `CONNECTOR_TEST_PROFILE` | Test profile passed to the Framework | `h1` |
| `CONNECTOR_TEST_OUTPUT_ROOT` | Output root passed to the Framework | `RUNNER_TEMP`, otherwise `TMP_ROOT` |

## Related references

- [Build guide](../build/README.md)
- [Testing and evidence](../testing-and-evidence.md)
- [Version pins](version-pins.md)
