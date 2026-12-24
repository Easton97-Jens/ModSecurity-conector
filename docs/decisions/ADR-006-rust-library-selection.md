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

## Envoy review, 2026-12-23

All fourteen names from the original migration request were rechecked against official crates.io metadata and checksum-verified release archives. Packaged manifests, available license texts, selected Rust API entry points/build scripts and repository maintenance metadata were inspected. The following decisions concern the implemented requirements; comparison candidates were not built or benchmarked and are not globally rejected. Only selected envoy-types has actual workspace/host evidence among these fourteen.

| Release | Decision for the current requirement | Declared MSRV | Declared license | Normal/build declarations |
| --- | --- | --- | --- | --- |
| [envoy_extproc_sdk 0.4.0](https://crates.io/crates/envoy_extproc_sdk/0.4.0) | Comparison only. Async RequestProcessor phase hooks and close are relevant, but adopting its state adapter adds envoy-types ^0.7.7 and 19 direct declarations beside the implemented owner/phase contract; no measured benefit or equivalent lifecycle proof. | 1.90 | Apache-2.0 | 19/0 |
| [envoy_http 0.2.2](https://crates.io/crates/envoy_http/0.2.2) | No current use: a Hyper web framework exposing Context/Endpoint/Router/Server, unrelated to the Envoy Proxy filter/service ABI. | unspecified | MIT OR Apache-2.0 | 11/0 |
| [envoy-types 0.8.0](https://crates.io/crates/envoy-types/0.8.0) | Retain selected 0.8.0. Actual ext_proc/ext_authz imports use its generated v3 messages/services with prost/tonic 0.14; the current workspace and bounded host routes pass on actual Rust 1.90 and Stable. | 1.88 | Apache-2.0 | 5/0 |
| [chio-envoy-ext-authz 0.1.2](https://crates.io/crates/chio-envoy-ext-authz/0.1.2) | Excluded from the current 1.90 contract by declared MSRV 1.93. Check translates to Chio ToolCallRequest/Verdict through EnvoyKernel; prost 0.13/tonic 0.12 and code generation add another model instead of the native transaction/response-owner contract. | 1.93 | Apache-2.0 | 9/2 |
| [ext-proc-http-bridge 0.1.2](https://crates.io/crates/ext-proc-http-bridge/0.1.2) | Comparison only. Handler/HandlerAction/LazyBody wrap HTTP requests/responses and immediate replies; upstream explicitly omits trailers. envoy-types ^0.7.7 duplicates selected 0.8.0. Any port needs proven owner, byte, limit, streaming and cancellation equivalence. | 1.89 | MIT OR Apache-2.0 | 13/0 |
| [envoy-dynamic-modules-rust-sdk 0.1.1](https://crates.io/crates/envoy-dynamic-modules-rust-sdk/0.1.1) | Use the official SDK below for the experiment. This historical package has different HttpFilter/HttpFilterInstance APIs, bindgen 0.65.1 and an archived upstream; it has no demonstrated Envoy 1.40.2 ABI/runtime match. | unspecified | Apache-2.0 | 2/1 |
| [envoy-grpc-ext-proc 0.1.2](https://crates.io/crates/envoy-grpc-ext-proc/0.1.2) | No additional type family: prost/tonic 0.14 ext_proc stubs with vendored-protoc/build generation duplicate the existing envoy-types service role; they do not supply native Core ownership. Archive: 1752 files / 5389821 uncompressed bytes. | unspecified | MIT | 4/2 |
| [envoy-ext-proc-stubs 0.1.1](https://crates.io/crates/envoy-ext-proc-stubs/0.1.1) | No additional older type family: prost 0.11/tonic 0.8 stubs and build-time protoc; no registry repository URL. Archive: 1383 files / 4294343 uncompressed bytes. Existing v3 types already serve the required routes. | unspecified | MIT | 3/2 |
| [envoy-dummy-stats 0.1.1](https://crates.io/crates/envoy-dummy-stats/0.1.1) | No filter role: executable generating synthetic Envoy histogram metrics via HTTP. Dummy output cannot establish actual WAF performance, multicore or load behavior. | unspecified | MIT OR Apache-2.0 | 8/0 |
| [evoxy-abi 1.0.0](https://crates.io/crates/evoxy-abi/1.0.0) | Excluded from 1.90 by declared MSRV 1.94. Pure FilterRequest/FilterResponse/MtlsIdentity wire model, not the official host ABI SDK; no direct dependencies. | 1.94 | Apache-2.0 | 0/0 |
| [xds-api 0.2.0](https://crates.io/crates/xds-api/0.2.0) | No current xDS-management call site: generated v3 configuration/client/server types on prost 0.13/tonic 0.12; duplicates needed selected 0.14 types without implementing a WAF filter or processor lifecycle. | 1.81 | Apache-2.0 | 5/0 |
| [xfcc-parser 0.2.0](https://crates.io/crates/xfcc-parser/0.2.0) | No current parsing call site. X-Forwarded-Client-Cert parser on nom 7.1.3/strum 0.25, not authentication or peer trust; the implemented transports use explicit trusted host/native connection metadata. | unspecified | BSD-3-Clause | 2/0 |
| [proxy-wasm 0.2.7](https://crates.io/crates/proxy-wasm/0.2.7) | Alternative guest ABI, not the native dlopen SDK. A WASM guest cannot directly load native libModSecurity; a remote-engine bridge requires separately proven hostcalls/body/ownership. Proxy-Wasm and Traefik HTTP-Wasm are distinct ABIs. | 1.71 | Apache-2.0 | 3/1 |
| [envoy-sdk 0.1.0](https://crates.io/crates/envoy-sdk/0.1.0) | No current native role: WebAssembly convenience layer over proxy-wasm-experimental 0.0.7. Its repository request returned 404; availability remains unverified rather than inferred deleted. | unspecified | Apache-2.0 | 4/0 |

MSRV means the package's declared minimum, not a local compatibility PASS; unspecified remains unknown. Counts are normal/build dependency declarations, including optional declarations, not a resolved transitive closure. Licenses are declared identifiers, not a complete legal approval. The envoy_http, chio-envoy-ext-authz, evoxy-abi and envoy-sdk archives omit a license text. A license was retrieved at evoxy-abi's exact VCS revision; the other three missing texts remain unapproved. Chio's packaged VCS revision was unavailable through GitHub 404; the historical dynamic SDK repository is archived. The envoy-sdk repository 404 is an access/availability observation. No missing metadata is inferred compatible.

The OSV query for the 14 exact releases returned no indexed advisory IDs on 2026-12-23. This covers those direct versions only; it proves neither their transitive graphs nor absence of undiscovered flaws. The product Cargo.lock and all 159 package identities remain unchanged by this assessment.

### Official native SDK: compiler proof, experimental scope

Prefer [Envoy's official Rust SDK at the selected commit](https://github.com/envoyproxy/envoy/tree/b2d89e0ae53916f28770771fbdd49c5c99c5c5a2/source/extensions/dynamic_modules/sdk/rust), package envoy-proxy-dynamic-modules-rust-sdk 0.1.0, Apache-2.0, edition 2021. It is a different package from envoy-dynamic-modules-rust-sdk 0.1.1. Official tag v1.40.2 resolves to b2d89e0ae53916f28770771fbdd49c5c99c5c5a2, exactly the source revision reported by the selected Envoy binary. All 37 SDK/source/license/symlink entries were checked against Git blobs; matching ABI headers were preserved.

Unchanged default-feature library checks 1318/1319 pass with actual Rust 1.100.1 and1.90.0, warnings denied, separate targets and one task-local lock:
9ddd21ed8d06d7554321dac5e237d9384d460d210afa3979bf56670e86d85a06.
The SDK declares smallvec 1 and build-time bindgen 0.73.2; this lock selects smallvec 1.16.7 and 37 packages. Rust 1.90 generated the lock with Cargo's established incompatible-rust-versions=fallback setting. Product manifests/lock are untouched. Full graph metadata and license identifiers are recorded, including unspecified MSRVs and legacy slash-form license declarations; this is not full-feature/test compilation or complete license approval. Fresh RustSec audit 1320 denies warnings and passes with no known vulnerabilities/warnings, no ignores; graph/source/lock review 1321 passes.

The [pinned SDK HTTP API](https://github.com/envoyproxy/envoy/blob/b2d89e0ae53916f28770771fbdd49c5c99c5c5a2/source/extensions/dynamic_modules/sdk/rust/src/http.rs) makes filter configuration Sync and each stream's hooks thread-local. Host buffers are callback borrows; re-entry, never-decoded local replies and non-panicking Drop must be respected. The [pinned ABI](https://github.com/envoyproxy/envoy/blob/b2d89e0ae53916f28770771fbdd49c5c99c5c5a2/source/extensions/dynamic_modules/abi/abi.h) provides no process security boundary; its version string is a diagnostic, not an ABI qualification gate. Neither unchecked Send/Sync nor a Tokio runtime inside Envoy callbacks is acceptable.

Further native WAF implementation, if pursued, needs original Core P1-P5 through modsecurity-rs, explicit owner/queue/deadline/cleanup, hard-hang/multicore and full configuration/protocol/legacy-case acceptance. The native example remains experimental for trusted controlled traffic; external gRPC production targets stay required.

### Native SDK investigation: actual official example, 2026-12-23

The requested additional native-module investigation now includes real ABI and callback evidence. The unchanged [versioned official Rust example](https://www.envoyproxy.io/docs/envoy/v1.40.2/_downloads/a120ce227dc59aacd6a2d511769ad66c/lib.rs), SHA256 001d0645be8f0099af5ec2cf10777238fc3bc267f7900bf64c4c5a0a1f3d82f4, was built against the exact selected SDK and loaded by the actual Envoy 1.40.2 binary. Its downloaded [manifest](https://www.envoyproxy.io/docs/envoy/v1.40.2/_downloads/dae0c0e6d6f47ad31c692cee5b1fc0da/Cargo.toml) names SDK 726d7acb73934085cbbccc83ea47fdd78b583d7e, so a separate explicit task-local build adapter selects the Git-blob verified b2d89e0ae53916f28770771fbdd49c5c99c5c5a2 SDK. Original Rust and SDK sources remain unchanged; this adapter is not represented as the upstream manifest or a product dependency change.

Both actual compilers build ELF64/x86_64 cdylibs with the required ABI exports (1330/1331). The adapter's private lock is 59a4e07aad3aff0365f7dbe86d919f60ced0602cb55a241de523bdbb56b6d52a; its separate 33-package graph passes fresh warnings-denied RustSec 1332 without ignores. Actual host 1333/1334 each passes eight HTTP cases across two configurations plus three real startup refusals. Plain binary response bytes, POST input bytes, chunked upstream bodies and HEAD are checked; each configured response header and final body suffix is observed. Missing module, unknown filter and invalid configuration refuse startup. Original inputs/outputs, host access, live module mappings, exact artifact/SDK/compiler identities and complete unforced process/origin cleanup pass independent 1335.

This is 16 HTTP cases/six startup refusals and zero native WAF transactions. The example overrides response-header/body hooks; independently observed request hooks, Core P1-P5, libModSecurity integration, hard-hang isolation, multicore, H2/H3/TLS and production behavior are not inferred. No libModSecurity is linked or mapped by this example. The additional SDK investigation is complete for the original request; a complete native WAF filter would be separate optional implementation requiring the ownership/lifecycle/worker acceptance above. Required external ext_proc/ext_authz completion and all-ten-profile migration acceptance remain open. The example stays experimental for trusted controlled traffic and does not replace the external gRPC production targets.

## Concurrency candidates reviewed, 2026-12-24

The nine requested candidates have checksum-verified release archives,
manifests, packaged license texts/README and public API inspection. Seven
corresponding GitHub repositories were available and not archived at review.
Exact-version OSV queries returned no indexed IDs for these nine releases;
this is not a resolved transitive audit, exhaustive source review or safety
certificate. Recorded release/MSRV/license facts are:

| Candidate | Reviewed release / declared MSRV / license | Current decision |
| --- | --- | --- |
| rayon | 1.12.0 / 1.80 / MIT OR Apache-2.0 | Parallel iterators need a concrete independent CPU stage. They cannot move the existing thread-affine native handles. No adoption or speed claim. |
| tokio | 1.55.0 / 1.85 / MIT | Retain selected Tokio 1.54.2 for existing async I/O and bounded child processes. io-std/process features apply to native-engine mode. A newer available release is recorded without silently upgrading the qualified graph. |
| tokio-util | 0.7.20 / 1.85 / MIT | Selected directly, optional with native-engine: TaskTracker/CancellationToken own, cancel and await bounded relay jobs before child shutdown. This does not interrupt native callbacks or prove P5 by itself. The rt feature adds one build-time futures-macro0.3.34 (MSRV1.71, MIT OR Apache-2.0); no original selected version is changed. |
| crossbeam | 0.8.5 / 1.61 / MIT OR Apache-2.0 | No identified need for an additional synchronous concurrency facade in the async process pilot. |
| crossbeam-channel | 0.5.17 / 1.60 / MIT OR Apache-2.0 | Bounded channels are useful for suitable thread boundaries; blocking async/native host event loops is not accepted. Existing Tokio channels serve this pilot. |
| parking_lot | 0.13.0 / 1.95 / MIT OR Apache-2.0 | Latest release exceeds workspace MSRV1.90; no replacement of the required RwLock or unmeasured lock-performance claim. |
| dashmap | 6.2.1 / 1.65 / MIT | Metadata-only maps do not establish native handle sharing or eliminate the single-claim/total-budget invariants. No required call site. |
| arc-swap | 1.9.5 / unspecified / MIT OR Apache-2.0 | Possible future immutable generation snapshots; retirement must still retain actual native owners through cleanup. Not adopted here. |
| loom | 0.7.3 / 1.73 / MIT | Candidate for model-checking pure admission metadata after the API stabilizes. Ordinary eight-thread tests are not a Loom/model-checking result. |

The process pilot reuses std Arc/Mutex and declares already-resolved
hyper-util0.1.22/Tower0.5.3 directly in the importing Envoy crate, optional with
native-engine. The original 159 package identities remain unchanged; tokio-util/rt adds the
single build-time futures-macro0.3.34, making 160 resolved packages. Its manifest,
license texts and dependency/API scope were reviewed; fresh complete lock audit
1377 denies warnings/uses no ignores and reports no known indexed advisory. Protocol conversion stays owned
and bounded; native handles and callbacks remain outside the metadata mutex.
Actual 1/2/4/CPU-count performance, lock contention, long-duration/native heap
measurement and broader ownership/model tests remain required by ADR-007.

## Alternatives

Automatic adoption adds dependencies without proving need. Blanket rejection by old MSRV, transitive presence or artifact type is also unsupported. Select against a concrete contract and verify it.

## Remaining evaluation

Do not treat the following as rejected or adopted without a concrete assessment:

- Runtime: bitflags, scopeguard, smallvec, memchr, nom, winnow and additional
  bytes/http use; security: secrecy, getrandom, tempfile, cap-std, ipnet.
- Transport: socket2, http-body, http-body-util, rustls and additional
  tokio-util/Tower/rustix/Hyper use beyond the bounded adapter above. TLS suitability depends on the
  actual listener/peer contract, not a blanket claim that hosts handle all TLS.
- FFI: bindgen, cbindgen, libloading, static_assertions, trybuild. Generated
  declarations are allowed; generated or handwritten FFI still needs an ABI,
  pointer, unwind and lifetime review. Other ModSecurity wrappers are comparison
  references only; engine access continues exclusively through modsecurity-rs.
- Configuration/framework: serde, serde_json, toml, schemars, jsonschema, clap,
  tracing, tracing-subscriber, metrics and metrics-exporter-prometheus. A manual
  writer/parser is not automatically safer, faster or byte-compatible.
- Parallelism: the reviewed candidates above still require the remaining
  ownership and measurement work in ADR-007 before any additional adoption.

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

## Traefik Wasm candidates, 2026-12-24

The current official host is Traefik 3.8.3, independently retained with its
published archive checksum and actual executable/version. Registry
`http-wasm-guest 1.2.0` (MIT, declared MSRV 1.85.1, default logging feature)
is selected for a standalone Framework API fixture. Its checksum is
`12b3699eceda2bc9a34ecf1682aee225032f3a3d53dea5db59bc6843c56a6e53`.
Both actual Rust 1.90 and Stable 1.100.1 compile the locked fixture with strict
Clippy and load its Wasm in the real selected host. The fixture has 15 registry
packages: 14 exact Parent identities plus this SDK. Parent Cargo.lock and its
160 selected package identities do not change.

`wasi 0.11.1+wasi-snapshot-preview1`, already selected in Parent, supplies the
Preview1 ABI. Its crate retains MIT/Apache-2.0/Apache-LLVM license material and
does not declare an MSRV. Latest `wasi 0.14.7+wasi-0.2.4` is Preview2 and cannot
replace it solely because the version is newer. Reviewed
`wasmedge_wasi_socket 0.5.5` (Apache-2.0, undeclared MSRV) adds bytes/dns-parser/
libc/rand and exposes IP sockets rather than the needed Unix-path API; it is
not adopted or claimed compiler-qualified. Fresh exact-version OSV queries
report no indexed advisory for these candidates; this is no transitive audit
or local-code certification.

The selected host uses `http-wasm-host-go 0.7.0` and `wasi-go 0.8.0`. Actual
compiled imports match its WasmEdgeV2 extension; narrow reviewed guest FFI
provides Unix/IP connect, nonblocking Preview1 I/O and polling with one absolute
deadline. Host socket receive/send timeout options are unsupported. The
maintained `wasi-go` repository moved to dispatchrun; its inspected source
revision is `43bb9af840990928135ff2d372d2af8648431680`. Package/source/API review
and real host results are recorded separately. This fixture-only selection
does not adopt a production middleware or complete
[response-stream/lifecycle requirements](ADR-005-native-host-bindings.md#traefik-host-api-observation-2026-12-24).
