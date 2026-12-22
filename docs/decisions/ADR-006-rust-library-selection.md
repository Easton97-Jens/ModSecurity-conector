# ADR-006: Rust libraries selected for concrete requirements

**Language:** English | [Deutsch](ADR-006-rust-library-selection.de.md)

## ID

ADR-006

## Status

accepted

## Date

2026-12-22

## Context

This accepts the selection rule; candidate evaluation and project-wide QA remain incomplete.

The migration needs safe shared Runtime, native host bindings, transport and
verification. A crate is selected for an actual call site and verified contract,
not because its name appears in a candidate list. Workspace MSRV is Rust 1.90.

The previous ADR claimed unused thiserror/num_enum integrations, rejected host
bindings because they did not themselves produce a cdylib, and treated a
transitive dependency as sufficient for a future direct import. Those conclusions
did not establish suitability and are superseded here. Host choices belong in
ADR-005 and require fresh evidence before dependency or profile replacement.

## Decision

Keep existing dependencies when they serve implemented code. Declare a direct
dependency in each crate that imports it; presence in Cargo.lock alone is not a
reason to accept or reject a library. Remove unused declarations. Do not claim
that third-party dependencies inherit Core's forbid(unsafe_code) restriction.

| Library / mechanism | Implemented need and decision |
| --- | --- |
| zeroize 1.9.2 | Safe zeroing wrappers erase companion handles, random-byte buffers, canonical IDs and temporary FFI CString copies on drop. modsecurity-rs declares it directly with std for CString. This does not erase arbitrary copies, engine allocations or CPU registers. |
| httparse 1.10.1 | Direct Core dependency for borrowed HTTP authorization headers. Already locked transitively; no new resolved package. A strict CRLF wrapper and separate C-compatible request-line parser preserve the service contract. URI/Host/version bytes remain unmodified. |
| subtle 2.6.1, default features disabled | New direct Core dependency for ConstantTimeEq over two validated fixed-size companion handles. The dependency has no transitive packages with this feature selection. This is not a timing proof for the complete registry/transport. |
| rustix / existing os module | Existing safe Linux OS interface, including OS random bytes for opaque handles. No second random-source implementation is introduced. |
| std ownership / Drop / Mutex / atomics | Live transaction leases, bounded registry metadata, cleanup and native owner reservation. Keep native callbacks outside the registry mutex. |
| thiserror / num_enum | Unused declarations removed. Existing typed error codes and conversions remain; no source-chain or derive migration is claimed. Reconsider when an implemented requirement benefits. |
| bytes / http / Tokio / Hyper family / tonic / envoy-types | Used by existing service crates. Their presence does not establish host acceptance or a completed shared Runtime integration. |

The pinned [subtle API](https://docs.rs/subtle/2.6.1/subtle/trait.ConstantTimeEq.html)
defines the comparison operation; fixed equal input lengths are enforced by the
handle type. The [zeroize documentation](https://docs.rs/zeroize/1.9.2/zeroize/)
describes its zeroing contract and limitations. Local cached manifests identify
subtle as BSD-3-Clause and zeroize as Apache-2.0 OR MIT; both compile with MSRV
1.90. A successful build is not an advisory or dependency audit.

The [pinned httparse header API](https://docs.rs/httparse/1.10.1/httparse/fn.parse_headers.html)
is used without its more restrictive request-line parser. Its MIT OR Apache-2.0
license is compatible; the implemented path passes Rust 1.90 checks and 290 C
parser/metadata comparison cases. Performance and complete candidate evaluation
remain open.

## Native NGINX dependency selection

Actual imports use official `ngx` 0.5.1 (Apache-2.0, declared MSRV 1.81),
`nginx-sys` at official commit `1070e741708843c0b1c8fa740df7abf4e0c89e3f`
(Apache-2.0, declared MSRV 1.85) and that revision's `nginx-src`
1.30.0+1.30.4 (Apache-2.0 AND BSD-2-Clause, declared MSRV 1.85). The Git source
is pinned because its bindgen 0.73.2 generator fixes the observed canonical
NGINX 1.31.8 bitfield layout; no handwritten offsets are substituted. The
published ngx API stays unchanged.

`self_cell` 1.3.0 binds the owning Runtime reference to a borrowing request
transaction without a lifetime transmute or leaked engine. Its metadata offers
Apache-2.0 OR GPL-2.0-only; the Apache-2.0 option is selected. It declares no
Cargo MSRV; workspace MSRV must be demonstrated by the actual build/tests.
Existing zeroize wipes bounded file-read scratch buffers. Native host execution
uses the NGINX event loop rather than adding an async runtime.

The lockfile adds 60 resolved packages, including build-time bindgen/clang and
vendored-source download/build dependencies. New package manifests and declared
MSRVs were inspected; existing libc 0.2.191 was retained. `cargo-audit` with a
fresh database and denied warnings passed (215). This does not certify
unpublished flaws, all licenses, performance or all host-version ABIs. The
paired NGINX crate guide and Change Record retain actual runtime boundaries.
Additional NGINX configuration/parser/discovery crates remain candidates for
management tooling; the native module currently delegates configuration grammar
and validation to the actual host.

## Alternatives

Automatic adoption adds dependencies without proving need. Blanket rejection by old MSRV, transitive presence or artifact type is also unsupported. Select against a concrete contract and verify it.

## Remaining evaluation

Do not treat the following as rejected or adopted without a concrete assessment:

- Runtime: bitflags, scopeguard, smallvec, memchr, nom, winnow and additional
  bytes/http use; security: secrecy, getrandom, tempfile, cap-std, ipnet.
- Transport: socket2, tokio-util, http-body, http-body-util, tower,
  rustls and any additional rustix/Hyper use. TLS suitability depends on the
  actual listener/peer contract, not a blanket claim that hosts handle all TLS.
- FFI: bindgen, cbindgen, libloading, static_assertions, trybuild. Generated
  declarations are allowed; generated or handwritten FFI still needs an ABI,
  pointer, unwind and lifetime review. Other ModSecurity wrappers are comparison
  references only; engine access continues exclusively through modsecurity-rs.
- Configuration/framework: serde, serde_json, toml, schemars, jsonschema, clap,
  tracing, tracing-subscriber, metrics and metrics-exporter-prometheus. A manual
  writer/parser is not automatically safer, faster or byte-compatible.
- Parallelism: Rayon, crossbeam/channel, parking_lot, dashmap, arc-swap and loom
  require the ownership and measurement work in ADR-007.

For every candidate record version/revision, maintenance evidence, license,
MSRV, dependency cost, advisories, needed features and measured resource impact.
No complete evaluation of this catalogue is claimed.

## Test and evidence impact

cargo-mutants 27.1.0 is installed task-locally and runs against the new response
and registry code. A completed run must report caught, missed, unviable and
timeout counts; neither installation nor a clean baseline is a mutation PASS.

cargo-audit 0.23.0 is installed task-locally. The current lockfile passed with
warnings denied and a freshly fetched RustSec database (no known vulnerabilities
or warnings). This does not certify local code or unpublished flaws.

Framework uses task-local cargo-nextest 0.9.154 with complete inventory-bound
unique test terminals and separately inventoried rustdoc tests. Exact known
compile-fail/should-panic Pretty annotations map back to listed source identities;
unknown, missing and duplicate results remain errors. cargo-deny, cargo-geiger,
cargo-llvm-cov, cargo-fuzz, proptest, arbitrary, insta, loom, trybuild, criterion
and testcontainers remain to be assessed/applied where they add required evidence. Existing CI scanners
remain enabled. No unimplemented CI job or historical test count is claimed as
current validation by this ADR.

## Consequences

Dependencies follow actual implementation and an explicit review. Core remains
safe Rust; the external engine and necessary host FFI remain separate boundaries.
Paired architecture/connector documentation and the local migration progress
record must distinguish implementation, build, Runtime and host evidence.

## Security impact

New dependencies require supply-chain/license review. OS randomness, fixed-size comparison and erasure serve bounded capability handling; they do not certify the full transport or native FFI.

## Affected documentation

Paired architecture/connector documentation, migration progress and [the current Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.md).

Apache directly uses bindgen 0.73.2 for selected APXS/APR headers and
self_cell 1.3.0 for request/Runtime ownership. Both are already resolved;
Cargo.lock adds only existing direct dependency references to the Apache entry.
zeroize 1.9.2 erases bounded spool scratch. No second APR pool owner or handwritten
structure offsets are introduced. A separate official-registry audit covers
managed package availability; newer releases do not prove MSRV/ABI/release
compatibility.
