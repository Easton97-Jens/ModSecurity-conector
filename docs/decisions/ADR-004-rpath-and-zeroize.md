# ADR-004: rpath (R6) and zeroize for memory security

**Language:** English | [Deutsch](ADR-004-rpath-and-zeroize.de.md)

## ID

ADR-004

## Status

accepted

## Date

2026-12-21

## Context

Two open decisions from the Rust migration plan (RUST_MIGRATION_PLAN.local.md)
remained unresolved:

1. **R6 (rpath for dependent binaries):** `modsecurity-rs/build.rs` records
   `MODSECURITY_LIB_DIR` as a runtime search path (`-Wl,-rpath`) so connector
   binaries load the libModSecurity they were linked against instead of an
   older system copy (e.g. the system-installed 3.0.14). The open question was
   whether dependent binaries (the connector binaries that link `modsecurity-rs`
   and `modsecurity-core`) also need their own rpath, or whether the rpath set
   by `modsecurity-rs`'s build script propagates to them.

2. **zeroize for `memory.rs`:** `modsecurity-core/src/memory.rs` implements
   `secure_zero` with `core::ptr::write_volatile` inside an `unsafe` block, to
   prevent the compiler from eliding the zeroing of secrets. The open question
   was whether to replace this with the `zeroize` crate, and whether that
   conflicts with the "no `unsafe` in project-owned Rust" rule (Decision 7).

## Decision

**R6:** The rpath set by `modsecurity-rs/build.rs` via
`cargo:rustc-link-arg=-Wl,-rpath,{dir}` applies to the final binary/executable
that links `modsecurity-rs` (directly or through `modsecurity-core`).
Consequently:

- Connector binaries (`engvoyext_proc`, `lighttpd_stock_sidecar`,
  `haproxy_spop_request`, `traefik_engine_service`, …) inherit the rpath from
  `modsecurity-rs` and do **not** need a separate rpath directive.
- Crates that produce only libraries (Apache, NGINX, HAProxy, lighttpd native,
  Traefik native middleware) do not link a final executable and therefore do
  not need rpath at all.
- The rpath points at `MODSECURITY_LIB_DIR` (the Framework-provisioned
  libModSecurity SDK prefix `lib/`). No additional rpath entries are added for
  dependent binaries.

**zeroize:** `secure_zero` in `memory.rs` uses the [`zeroize`] crate
(v1.9.2) instead of a hand-rolled `write_volatile` loop. The project-owned
`unsafe` block has been removed; `zeroize::Zeroize::zeroize` is the standard
safe Rust abstraction for secure memory zeroing and is implemented with
`write_volatile` internally. `memory.rs` now compiles under `#![forbid(unsafe_code)]`
without exceptions.

Reasons:
- The `zeroize` crate provides `Zeroize::zeroize` for `[u8]`, eliminating the
  need for project-owned `unsafe` in `memory.rs`.
- `zeroize` is audited and widely used for secret memory handling; it offers
  the same security property as the previous `write_volatile` loop.
- A compiler fence (`SeqCst`) is retained after the zeroing to prevent
  reordering of later code before the zeroing stores.

## Alternatives

- **Hand-rolled `write_volatile` loop:** Rejected. Requires project-owned
  `unsafe`, which contradicts the goal of zero project-owned `unsafe` in
  `modsecurity-core`.
- **zeroize crate:** Accepted. Same `write_volatile` primitive internally, but
  through a safe, audited public API.
- **Remove `secure_zero` entirely:** Rejected. The C `msconnector_secure_zero`
  exists to prevent secret leakage through compiler optimizations; removing it
  would weaken the memory-sanitization contract of the ported code.

## Consequences

- Positive: Connector binaries load the correct libModSecurity (3.0.18) from
  the SDK prefix, not the older system copy. No redundant rpath entries.
- Positive: `secure_zero` remains a single auditable `unsafe` function with
  tests proving every byte is cleared.
- Negative: `memory.rs` contains `unsafe` and is excluded from the
  `#![forbid(unsafe_code)]` guarantee; this is documented as a deliberate,
  bounded exception.
- Negative: Dependent binaries must be built with the same `MODSECURITY_LIB_DIR`
  value that `modsecurity-rs` used, otherwise the rpath points at a missing
  directory.

## Security impact

- `secure_zero` prevents compiler elision of secret memory clearing, which is
  a real risk for authentication tokens, rule IDs and audit data held in
  `MemoryBudget`-tracked buffers.
- The rpath guarantees the process loads the audited libModSecurity 3.0.18,
  avoiding a silent downgrade to the system's 3.0.14 with different security
  properties (e.g. phase-4 semantics, body-limit defaults).
- Residual risk: if `MODSECURITY_LIB_DIR` is misconfigured, the build fails
  loudly (version gate) rather than silently linking an older library.

## Test and evidence impact

- `memory.rs` tests (`secure_zero_clears_every_byte`, `free_saturates_at_zero`,
  `alloc_never_overflows`) cover the zeroing and budget accounting.
- The build test (`cargo build --workspace --all-targets --locked`) with
  `MODSECURITY_LIB_DIR` set verifies the rpath is emitted and the binary links
  against the SDK prefix.
- No runtime evidence claim is made beyond the build/link layer.

## Affected documentation

- `RUST_MIGRATION_PLAN.local.md` — record R6 as resolved (no separate rpath for
  dependent binaries).
- `RUST_MIGRATION_PROGRESS.md` — record zeroize as resolved (keep `unsafe`
  `write_volatile`).
- `modsecurity-core/src/memory.rs` — document the `unsafe` exception rationale.
- `modsecurity-rs/build.rs` — document rpath propagation to dependent binaries.

---

*Entscheidung wird im RUST_MIGRATION_PLAN.local.md und
RUST_MIGRATION_PROGRESS.md als aufgelöst vermerkt.*
