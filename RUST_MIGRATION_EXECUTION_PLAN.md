# Rust migration execution roadmap

**Language:** English | [Deutsch](RUST_MIGRATION_EXECUTION_PLAN.de.md)

Updated 2026-12-29. **The complete migration remains unfinished.** This versioned
roadmap replaces the inherited 2026-12-21 checklist's unsupported completion and
dependency claims. The detailed living execution contract is local; current
run evidence is summarized in the [Change Record](reports/audits/change-records/CR-20261222-rust-runtime-native-backends.md).

## Goal and constraints

Replace all project-owned C/C++/Go implementations with equivalent Rust across
nine profiles, shared runtime, management tools and the separate Framework.
External libModSecurity and unchanged third-party hosts/libraries retain their
languages. Engine access goes exclusively through `modsecurity-rs`. Generated
ABI declarations are allowed. Keep reference implementations until their exact
Rust replacement passes full acceptance; do not retire them from a build alone.
The user explicitly retired HAProxy SPOP/SPOA on 2026-12-29; HAProxy HTX remains
the only HAProxy profile. Removing SPOP is a scope change, not a passed acceptance.

Preserve security controls, behavior, tests, CI and user changes. Use safe Rust
outside reviewed FFI boundaries, explicit ownership, ordered per-transaction
P1-P5 and bounded resources. Preserve private C findings only in the ignored
local file. Publish reviewable checkpoints only to Draft PRs targeting `rust`;
merge and master integration require separate authority.

## Evidence-scoped maturity

The table retains the earlier interim profile snapshot; its former rejected or
unimplemented boundaries are historical. Current source and bounded progress
are recorded in each crate guide and the Change Record. The HAProxy row reflects
the HTX-only scope amendment. No row is all-protocol or production certification.

| Profile | Interim state | Observed boundary and remaining work |
| --- | --- | --- |
| Apache native | PARTIALLY_IMPLEMENTED | Actual descriptor, APR pools/replay/filters and bounded Prefork H1 verified. Directory/Location and Worker/Event remain rejected; full acceptance open. |
| NGINX native | FUNCTIONALLY_INTEGRATED | Real DSO, configuration, async body, P1-P5/pools/workers and bounded H1 evidence. Complete version/protocol/error/limit/differential/load acceptance remains open. |
| HAProxy HTX | PARTIALLY_IMPLEMENTED | Native direct-engine HTX filter and bounded earlier HTTP/1 evidence exist. The HTX-only source change requires fresh build/host verification; complete operational/protocol/worker acceptance remains open. |
| Envoy ext_proc | COMPILED | Rust gRPC service/engine tests; full fresh Envoy acceptance remains open. |
| Envoy ext_authz | COMPILED | gRPC authorization/composite pieces; complete shared HTTP management and host parity remain open. |
| Traefik native UDS | PARTIALLY_IMPLEMENTED | Rust MSE1 engine service compiles; Go middleware replacement and host qualification remain open. |
| Traefik forwardAuth | PARTIALLY_IMPLEMENTED | Shared authorization/parser/transport pieces exist; full host middleware/response integration remains open. |
| lighttpd patched | PARTIALLY_IMPLEMENTED | Mapping compiles; actual native plugin remains open. |
| lighttpd stock | PARTIALLY_IMPLEMENTED | Shared Runtime/CLI, private request spool, progressive response/observed writes and receipts pass bounded executable/SDK checks; complete host parity remains open. |

## Implemented packages and next milestones

- Shared Runtime: owned configuration, native engine ownership, ordered phases,
  streaming/EOS, response commitment, engine/observed host outcomes, cancel/fail/
  timeout, logging, finalization and snapshots. Broad fault/differential and
  mutation qualification remains open.
- E2e/E3: live bounded companion registry, single-claim leases, expiry and cleanup
  reservations, MRC1 connection/listener and private IPC. All-service adoption,
  complete protocol differential/error acceptance and controller integration
  remain open.
- E4: authorization pipeline, byte-preserving HTTP parsing, deadline-bounded TCP
  processing and loopback admission. Controller/CLI, actual private-binding
  backend, bounded workers and full production service adoption remain open.
- NGINX: complete the remaining acceptance dimensions in its [crate guide](modsecurity-connectors/nginx/README.md).
  Keep each source/build ABI tuple separate. Apache retains remaining directory/MPM acceptance; HAProxy HTX and lighttpd native remain independent.
- Traefik: evaluate actual Rust WASM host communication/body support, replace
  project Go adapters, and retain the external native engine. Envoy native
  dynamic-module experiments remain separate from its required gRPC profiles.
- Parallelism: retain thread-affine native handles and the process-wide RwLock.
  NGINX uses host workers; external services still need configurable bounded
  engine workers, admission/queues, backpressure, overload, drain and reload.
- Framework: root workspace discovery and real inventory-bound test receipts
  are implemented. Native host evidence remains separate from default inventory.
  Port remaining owned C/Go helpers, management/package/deployment paths and CI.
  Deliver separately; update Parent gitlink only through its dedicated workflow.
- Dependencies: select concrete needs using ADR-005/006/007. Unused thiserror/
  num_enum declarations were removed; a listed candidate is not an implemented
  integration. Complete the remaining version/license/MSRV/advisory/API/resource
  evaluations and relevant QA tooling.

Apache: The [crate guide](modsecurity-connectors/apache/README.md) records the native Prefork package and remaining MPM/scope boundaries. The explicit current SDK is httpd 2.4.72 with APR 1.7.6, APR-util 1.6.6, PCRE2 10.50 and Expat 2.11.0. The availability audit covered20 host/SDK entries,217 Rust names,six Python names,15 Go names and33 CI entries. Availability is not qualified upgrade approval; MRTS metadata was unavailable and Sonar was waived.

## Validation and release criteria

Use repository-native `make test-rust` with an external `OUTPUT_ROOT`, the
selected existing SDK and strict Clippy. Verify both backend selections and
negative combinations, MSRV 1.90 and Stable, final ELF/loader paths, docs and
all required feature combinations. Compile only the necessary host FFI against
matching source/generated headers; verify actual loading and runtime behavior.

Completion requires all nine real-host profiles, applicable H1/H2/H3, ordered
phases, payload/limit/redirect behavior, faults, cancel/timeouts, audit, reload,
shutdown and cleanup. Complete retained C/Go differential comparisons, relevant
fuzz/property/mutation/sanitizer checks, reproducible load/worker/resource/latency
measurements and remaining CI/Framework migration. No active build may depend on
old project implementations. Documentation and successfully pushed checkpoints
must match the exact tested state. A compilation, interim PR or individual wave
is not the complete outcome.

The current SDK is the unmodified official GitHub libModSecurity v3.0.19 release;
its API minimum remains 3.0.18. Original source inventories still retain 133
Parent and 146 Framework C/C++/Go paths for classification and parity tracking.
No claim is made that this remaining work is complete.
