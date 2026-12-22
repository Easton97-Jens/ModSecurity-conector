# ADR-004: SDK runtime paths (R6) and secure memory clearing

**Language:** English | [Deutsch](ADR-004-rpath-and-zeroize.de.md)

## ID

ADR-004

## Status

accepted; corrected against the implementation on 2026-12-22

## Date

2026-12-22

## Context

The FFI requires libModSecurity 3.0.18 or newer. An installed library with the
same SONAME can be older than the build SDK. Linking does not prove which
library a final executable loads.

The previous decision incorrectly stated that dependency `rustc-link-arg`
directives propagate to final connector artifacts. It also contradicted the
implementation of `memory.rs`, which already uses the safe `zeroize` API.

## Decision

- `modsecurity-rs` declares `links = "modsecurity"` and exports the selected
  SDK paths through `cargo::metadata=runtime_paths=...`. Explicit
  `MODSECURITY_LIB_DIR` and pkg-config `-L` selections use the same paths for
  linking and metadata. System-default discovery does not invent an SDK path.
- `native-engine` forwards those paths through
  `links = "msconnector_native_engine"`; its own test artifacts also receive
  Linux runtime-path arguments.
- Connector packages use
  `modsecurity-connectors/build-support/native-link.rs`. It reads
  `DEP_MSCONNECTOR_NATIVE_ENGINE_RUNTIME_PATHS`, or
  `DEP_MODSECURITY_RUNTIME_PATHS` for direct FFI consumers, and emits each
  final Linux artifact's link arguments. Executables, tests and `cdylib`
  artifacts need this treatment; library dependencies do not guarantee it.
- Verify final ELF `RUNPATH`/`RPATH`, `NEEDED`, loader resolution and actual
  engine identity separately. `NativeOps` refuses loaded versions before
  3.0.18. A runtime path neither qualifies a host ABI nor prevents loader
  environment overrides.
- `secure_zero(&mut [u8])` uses `zeroize::Zeroize` and the existing
  `compiler_fence(Ordering::SeqCst)`. Response capabilities use `Zeroizing`
  storage. Core enforces `#![forbid(unsafe_code)]`; its dependencies own their
  separately maintained implementation boundaries.

## Alternatives

Relying on dependency link arguments was rejected: new native Runtime tests
initially loaded the older system library and the identity check refused it.
Adding the missing final-artifact paths fixed that failure. A global
`LD_LIBRARY_PATH` does not replace the artifact contract. Removing memory
clearing or returning to hand-written volatile stores is unnecessary.

## Consequences

The selected SDK prefix must remain available at runtime. Packaging or
relocation needs its own loader-path contract and verification. Linux results
do not establish support on other platforms. External FFI/host modules retain
their separately reviewed unsafe boundaries.

## Security impact

Version refusal and memory clearing remain active. Runtime paths explicitly
bind final artifacts to the selected SDK directory under normal loader
resolution. Compilation and this ADR do not certify every dependency, host
integration or runtime behavior.

## Test and evidence impact

The local 2026-12-22 run checked the pinned SDK archive's SHA-256 and built
libModSecurity 3.0.18. All five service binaries had the SDK `RUNPATH` and
`NEEDED libmodsecurity.so.3`. Five new native Runtime cases passed after the
test-artifact path was corrected: Allow and P1–P4 rule decisions, including
finalization/cleanup. They also matched the retained C reference for the
compared decisions, statuses, rule IDs and payload-free counters. These are
library/runtime results, not native host acceptance.

## Affected documentation

The implementation owners are `modsecurity-rs/build.rs`, connector build
scripts and `memory.rs`. The local migration plan/progress record retains
exact commands, failures and scoped results.
